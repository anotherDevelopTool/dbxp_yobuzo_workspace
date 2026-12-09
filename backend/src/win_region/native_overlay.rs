use std::cell::Cell;
use std::ffi::c_void;
use std::mem;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AlphaBlend, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateSolidBrush,
    DeleteDC, DeleteObject, EndPaint, FrameRect, GetDC, ReleaseDC, SelectObject, AC_SRC_OVER,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HBRUSH, HDC,
    PAINTSTRUCT, RGBQUAD, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    KillTimer, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassW,
    SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW,
    ShowWindow, TranslateMessage, UnhookWindowsHookEx, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT,
    GWLP_USERDATA, HCURSOR, HHOOK, HWND_TOPMOST, IDC_CROSS, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN,
    LWA_ALPHA, MA_NOACTIVATE, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW,
    WH_KEYBOARD_LL, WM_APP, WM_CREATE, WM_DESTROY, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::util::log_stderr;

#[link(name = "user32")]
extern "system" {
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> i32;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: i32) -> i32;
}

const WM_APP_CANCEL: u32 = WM_APP + 1;
const WM_APP_SWITCH_START: u32 = WM_APP + 2;
const WM_APP_SWITCH_END: u32 = WM_APP + 3;
const TIMER_RECAPTURE: usize = 1;
const RECAPTURE_DELAY_MS: u32 = 180;

const VK_TAB: u32 = 0x09;
const VK_MENU: u32 = 0x12;
const VK_ESCAPE: u32 = 0x1B;
const VK_LMENU: u32 = 0xA4;
const VK_RMENU: u32 = 0xA5;

type Selection = Option<(f32, f32, f32, f32, bool)>;
type Rect = Option<(f32, f32, f32, f32)>;

const MASK_BLEND: BLENDFUNCTION = BLENDFUNCTION {
    BlendOp: AC_SRC_OVER as u8,
    BlendFlags: 0,
    SourceConstantAlpha: 110,
    AlphaFormat: 0,
};

struct OverlayState {
    screenshot_bgra: Vec<u8>,
    screen_w: u32,
    screen_h: u32,
    virtual_left: i32,
    virtual_top: i32,
    primary_w: u32,
    primary_h: u32,
    selection: Selection,
    drag_start: Option<(f32, f32)>,
    auto_rect: Rect,
    result: Option<super::CaptureOutcome>,
    hdc_cache: HDC,
    hbmp_cache: HBITMAP,
    hdc_mask: HDC,
    hbmp_mask: HBITMAP,
    border_brush: HBRUSH,
    cache_initialized: bool,
    hdc_double: HDC,
    hbmp_double: HBITMAP,
    switching_windows: bool,
}

thread_local! {
    static OVERLAY_STATE: Cell<*mut OverlayState> = const { Cell::new(std::ptr::null_mut()) };
    static OVERLAY_HWND: Cell<HWND> = const { Cell::new(HWND(0)) };
}

struct HookGuard(HHOOK);

impl Drop for HookGuard {
    fn drop(&mut self) {
        if self.0 .0 != 0 {
            unsafe {
                let _ = UnhookWindowsHookEx(self.0);
            }
        }
    }
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let hwnd = OVERLAY_HWND.with(Cell::get);
        if hwnd.0 != 0 {
            let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            let msg = wparam.0 as u32;
            let is_keydown = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_keyup = msg == WM_KEYUP || msg == WM_SYSKEYUP;

            if is_keydown && kb.vkCode == VK_ESCAPE {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_APP_CANCEL, WPARAM(0), LPARAM(0));
                }
            } else if is_keydown
                && kb.vkCode == VK_TAB
                && (kb.flags.0 & LLKHF_ALTDOWN.0) != 0
            {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_APP_SWITCH_START, WPARAM(0), LPARAM(0));
                }
            } else if is_keyup
                && (kb.vkCode == VK_MENU || kb.vkCode == VK_LMENU || kb.vkCode == VK_RMENU)
            {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_APP_SWITCH_END, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn create_overlay_window() -> Result<(HWND, HINSTANCE), String> {
    let class_name: Vec<u16> = "DbxScreenCaptureOverlay\0".encode_utf16().collect();

    let hinstance = unsafe { GetModuleHandleW(None) }
        .map_err(|e| format!("Failed to get module handle: {e}"))?;

    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(overlay_wnd_proc),
        hInstance: hinstance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_CROSS) }.unwrap_or(HCURSOR::default()),
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };

    let _ = unsafe { RegisterClassW(&wc) };

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(std::ptr::null()),
            WS_POPUP,
            0,
            0,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            hinstance,
            None,
        )
    };

    if hwnd.0 == 0 {
        return Err("Failed to create overlay window".into());
    }

    Ok((hwnd, hinstance.into()))
}

fn release_gdi_cache(state: &mut OverlayState) {
    unsafe {
        if state.cache_initialized {
            let _ = DeleteDC(state.hdc_cache);
            let _ = DeleteObject(state.hbmp_cache);
            let _ = DeleteDC(state.hdc_double);
            let _ = DeleteObject(state.hbmp_double);
            state.hdc_cache = HDC::default();
            state.hbmp_cache = HBITMAP::default();
            state.hdc_double = HDC::default();
            state.hbmp_double = HBITMAP::default();
            state.cache_initialized = false;
        }
        if state.hbmp_mask.0 != 0 {
            let _ = DeleteDC(state.hdc_mask);
            let _ = DeleteObject(state.hbmp_mask);
            state.hdc_mask = HDC::default();
            state.hbmp_mask = HBITMAP::default();
        }
        if state.border_brush.0 != 0 {
            let _ = DeleteObject(state.border_brush);
            state.border_brush = HBRUSH::default();
        }
    }
}

fn init_screenshot_cache(state: &mut OverlayState, hdc: HDC) {
    let w = state.screen_w as i32;
    let h = state.screen_h as i32;

    let bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        bmiColors: [RGBQUAD::default(); 1],
    };

    let mut cache_bits: *mut c_void = std::ptr::null_mut();
    state.hdc_cache = unsafe { CreateCompatibleDC(hdc) };
    state.hbmp_cache = match unsafe {
        CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut cache_bits, HANDLE(0), 0)
    } {
        Ok(bmp) => bmp,
        Err(e) => {
            log_stderr(format!("Failed to create screenshot cache DIB: {e}"));
            return;
        }
    };
    unsafe { SelectObject(state.hdc_cache, state.hbmp_cache) };
    if !cache_bits.is_null() {
        let byte_len = ((w * h * 4) as usize).min(state.screenshot_bgra.len());
        unsafe {
            std::ptr::copy_nonoverlapping(
                state.screenshot_bgra.as_ptr(),
                cache_bits as *mut u8,
                byte_len,
            );
        }
    }

    let mut db_bits: *mut c_void = std::ptr::null_mut();
    state.hdc_double = unsafe { CreateCompatibleDC(hdc) };
    state.hbmp_double =
        match unsafe { CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut db_bits, HANDLE(0), 0) } {
            Ok(bmp) => bmp,
            Err(e) => {
                log_stderr(format!("Failed to create double-buffer DIB: {e}"));
                return;
            }
        };
    unsafe { SelectObject(state.hdc_double, state.hbmp_double) };

    state.cache_initialized = true;

    let (mask_dc, mask_bmp) = create_mask_bitmap(hdc, w, h);
    state.hdc_mask = mask_dc;
    state.hbmp_mask = mask_bmp;
    state.border_brush = unsafe { CreateSolidBrush(COLORREF(0x000000FF)) };
}

fn create_mask_bitmap(hdc: HDC, w: i32, h: i32) -> (HDC, HBITMAP) {
    let mask_dc = unsafe { CreateCompatibleDC(hdc) };
    let mask_bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        bmiColors: [RGBQUAD::default(); 1],
    };
    let mut bits = std::ptr::null_mut();
    let mask_bmp = match unsafe {
        CreateDIBSection(
            HDC::default(),
            &mask_bi,
            DIB_RGB_COLORS,
            &mut bits,
            HANDLE(0),
            0,
        )
    } {
        Ok(bmp) => bmp,
        Err(e) => {
            log_stderr(format!("Failed to create mask bitmap: {e}"));
            unsafe { DeleteDC(mask_dc) };
            return (mask_dc, HBITMAP::default());
        }
    };
    unsafe { SelectObject(mask_dc, mask_bmp) };
    if !bits.is_null() {
        let pixel_count = (w * h) as usize;
        let pixels = unsafe { std::slice::from_raw_parts_mut(bits as *mut u32, pixel_count) };
        for p in pixels.iter_mut() {
            *p = 0xFF00_0000;
        }
    }
    (mask_dc, mask_bmp)
}

fn blend_mask(hdc: HDC, mask_dc: HDC, x: i32, y: i32, w: i32, h: i32, blend: BLENDFUNCTION) {
    if w > 0 && h > 0 {
        unsafe { AlphaBlend(hdc, x, y, w, h, mask_dc, x, y, w, h, blend) };
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_mask(
    hdc: HDC,
    sx: i32,
    sy: i32,
    sw: i32,
    sh: i32,
    w: i32,
    h: i32,
    mask_dc: HDC,
    blend: BLENDFUNCTION,
) {
    blend_mask(hdc, mask_dc, 0, 0, w, sy, blend);
    blend_mask(hdc, mask_dc, 0, sy + sh, w, h - (sy + sh), blend);
    blend_mask(hdc, mask_dc, 0, sy, sx, sh, blend);
    blend_mask(hdc, mask_dc, sx + sw, sy, w - (sx + sw), sh, blend);
}

fn draw_border(hdc: HDC, sx: i32, sy: i32, sw: i32, sh: i32, brush: HBRUSH) {
    for dx in 0..3 {
        let rect = RECT {
            left: sx - dx,
            top: sy - dx,
            right: sx + sw + dx,
            bottom: sy + sh + dx,
        };
        unsafe {
            FrameRect(hdc, &rect, brush);
        }
    }
}

fn draw_selection(hdc: HDC, state: &OverlayState) {
    let w = state.screen_w as i32;
    let h = state.screen_h as i32;

    if state.cache_initialized {
        unsafe {
            let _ = BitBlt(hdc, 0, 0, w, h, state.hdc_cache, 0, 0, SRCCOPY);
        };
    }

    if state.hbmp_mask.0 == 0 {
        return;
    }

    if let Some(&(sel_x, sel_y, sel_w, sel_h, _)) = state.selection.as_ref() {
        let sx = sel_x as i32;
        let sy = sel_y as i32;
        let sw = sel_w as i32;
        let sh = sel_h as i32;
        draw_mask(hdc, sx, sy, sw, sh, w, h, state.hdc_mask, MASK_BLEND);
        draw_border(hdc, sx, sy, sw, sh, state.border_brush);
    } else {
        blend_mask(hdc, state.hdc_mask, 0, 0, w, h, MASK_BLEND);
    }
}

fn handle_drag(state: &mut OverlayState, x: f32, y: f32) {
    if let Some((sx, sy)) = state.drag_start {
        let rx = sx.min(x);
        let ry = sy.min(y);
        let rw = (x - sx).abs();
        let rh = (y - sy).abs();
        state.selection = Some((rx, ry, rw, rh, false));
    }
}

fn handle_auto_detect(state: &mut OverlayState, x: f32, y: f32) {
    let screen_x = x as i32 + state.virtual_left;
    let screen_y = y as i32 + state.virtual_top;

    if let Some(win) = super::find_window_at_point(screen_x, screen_y) {
        let rx = (win.rect.left - state.virtual_left) as f32;
        let ry = (win.rect.top - state.virtual_top) as f32;
        let rw = (win.rect.right - win.rect.left) as f32;
        let rh = (win.rect.bottom - win.rect.top) as f32;
        let sf = state.screen_w as f32;
        let shf = state.screen_h as f32;
        let cx = rx.max(0.0).min(sf);
        let cy = ry.max(0.0).min(shf);
        let cw = (rx + rw).min(sf) - cx;
        let ch = (ry + rh).min(shf) - cy;
        state.auto_rect = Some((cx, cy, cw, ch));
        state.selection = Some((cx, cy, cw, ch, true));
    } else {
        let sf = state.screen_w as f32;
        let shf = state.screen_h as f32;
        let is_on_primary = screen_x >= 0
            && screen_x < state.primary_w as i32
            && screen_y >= 0
            && screen_y < state.primary_h as i32;
        if is_on_primary {
            let px = ((-state.virtual_left as f32).max(0.0)).min(sf);
            let py = ((-state.virtual_top as f32).max(0.0)).min(shf);
            let pw = (state.primary_w as f32).min(sf - px);
            let ph = (state.primary_h as f32).min(shf - py);
            let primary = (px, py, pw, ph);
            state.auto_rect = Some(primary);
            state.selection = Some((primary.0, primary.1, primary.2, primary.3, true));
        } else {
            let full = (0.0, 0.0, sf, shf);
            state.auto_rect = Some(full);
            state.selection = Some((full.0, full.1, full.2, full.3, true));
        }
    }
}

fn double_buffer_redraw(hwnd: HWND, state: &OverlayState) {
    let hdc = unsafe { GetDC(hwnd) };
    let sw = state.screen_w as i32;
    let sh = state.screen_h as i32;
    draw_selection(state.hdc_double, state);
    unsafe {
        let _ = BitBlt(hdc, 0, 0, sw, sh, state.hdc_double, 0, 0, SRCCOPY);
        let _ = ReleaseDC(hwnd, hdc);
    }
}

fn lparam_xy(lparam: LPARAM) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as i32 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32 as f32;
    (x, y)
}

fn refresh_overlay_after_switch(hwnd: HWND, state: &mut OverlayState) {
    match super::capture_virtual_desktop() {
        Ok(cap) => {
            super::enumerate_windows();
            release_gdi_cache(state);
            state.screenshot_bgra = cap.bgra;
            state.screen_w = cap.width;
            state.screen_h = cap.height;
            state.virtual_left = cap.virtual_left;
            state.virtual_top = cap.virtual_top;
            state.primary_w = cap.primary_w;
            state.primary_h = cap.primary_h;
            state.selection = None;
            state.drag_start = None;
            state.auto_rect = None;

            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    cap.virtual_left,
                    cap.virtual_top,
                    cap.width as i32,
                    cap.height as i32,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        Err(err) => {
            log_stderr(format!("Failed to re-capture desktop after Alt+Tab: {err}"));
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
    }
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let state_ptr = OVERLAY_STATE.with(Cell::get);

        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_CREATE => LRESULT(0),
            WM_PAINT => {
                if let Some(state) = state_ptr.as_mut() {
                    let mut ps = PAINTSTRUCT::default();
                    let hdc = BeginPaint(hwnd, &mut ps);
                    if !state.cache_initialized {
                        init_screenshot_cache(state, hdc);
                    }
                    draw_selection(hdc, state);
                    EndPaint(hwnd, &ps);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                if let Some(state) = state_ptr.as_mut() {
                    if !state.switching_windows {
                        let (x, y) = lparam_xy(lparam);
                        state.drag_start = Some((x, y));
                        if let Some((rx, ry, rw, rh)) = state.auto_rect {
                            state.selection = Some((rx, ry, rw, rh, true));
                        }
                        SetCapture(hwnd);
                    }
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if let Some(state) = state_ptr.as_mut() {
                    if !state.switching_windows {
                        let (x, y) = lparam_xy(lparam);
                        if state.drag_start.is_some() {
                            handle_drag(state, x, y);
                        } else {
                            handle_auto_detect(state, x, y);
                        }
                        double_buffer_redraw(hwnd, state);
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                if let Some(state) = state_ptr.as_mut() {
                    state.drag_start = None;
                    ReleaseCapture();

                    let final_sel = state.selection.or_else(|| {
                        state
                            .auto_rect
                            .map(|(rx, ry, rw, rh)| (rx, ry, rw, rh, true))
                    });

                    match final_sel {
                        Some((sx, sy, sw, sh, _)) if sw > 0.0 && sh > 0.0 => {
                            let screen_w_f = state.screen_w as f32;
                            let screen_h_f = state.screen_h as f32;
                            let cx = sx.max(0.0).min(screen_w_f);
                            let cy = sy.max(0.0).min(screen_h_f);
                            let cw = (sx + sw).min(screen_w_f) - cx;
                            let ch = (sy + sh).min(screen_h_f) - cy;
                            if cw > 0.0 && ch > 0.0 {
                                let px = cx as u32;
                                let py = cy as u32;
                                let pw = cw as u32;
                                let ph = ch as u32;
                                let cropped_bgra = super::crop_bgra(
                                    &state.screenshot_bgra,
                                    state.screen_w,
                                    px,
                                    py,
                                    pw,
                                    ph,
                                );
                                let mut rgba = Vec::with_capacity(cropped_bgra.len());
                                for chunk in cropped_bgra.chunks_exact(4) {
                                    rgba.extend_from_slice(&[
                                        chunk[2], chunk[1], chunk[0], chunk[3],
                                    ]);
                                }
                                state.result = Some(super::CaptureOutcome::Captured {
                                    rgba,
                                    width: pw,
                                    height: ph,
                                });
                            } else {
                                state.result = Some(super::CaptureOutcome::Cancelled);
                            }
                        }
                        _ => {
                            state.result = Some(super::CaptureOutcome::Cancelled);
                        }
                    }

                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                if let Some(state) = state_ptr.as_mut() {
                    state.result = Some(super::CaptureOutcome::Cancelled);
                    SetCapture(hwnd);
                }
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                ReleaseCapture();
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if wparam.0 == VK_ESCAPE as usize {
                    if let Some(state) = state_ptr.as_mut() {
                        state.result = Some(super::CaptureOutcome::Cancelled);
                        let _ = DestroyWindow(hwnd);
                    }
                }
                LRESULT(0)
            }
            WM_APP_CANCEL => {
                let _ = KillTimer(hwnd, TIMER_RECAPTURE);
                if let Some(state) = state_ptr.as_mut() {
                    state.result = Some(super::CaptureOutcome::Cancelled);
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_APP_SWITCH_START => {
                let _ = KillTimer(hwnd, TIMER_RECAPTURE);
                if let Some(state) = state_ptr.as_mut() {
                    if !state.switching_windows {
                        state.switching_windows = true;
                        state.drag_start = None;
                        state.selection = None;
                        state.auto_rect = None;
                        ReleaseCapture();
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                }
                LRESULT(0)
            }
            WM_APP_SWITCH_END => {
                if let Some(state) = state_ptr.as_mut() {
                    if state.switching_windows {
                        let _ = SetTimer(hwnd, TIMER_RECAPTURE, RECAPTURE_DELAY_MS, None);
                    }
                }
                LRESULT(0)
            }
            WM_TIMER => {
                if wparam.0 == TIMER_RECAPTURE {
                    let _ = KillTimer(hwnd, TIMER_RECAPTURE);
                    if let Some(state) = state_ptr.as_mut() {
                        if state.switching_windows {
                            state.switching_windows = false;
                            refresh_overlay_after_switch(hwnd, state);
                        }
                    }
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = KillTimer(hwnd, TIMER_RECAPTURE);
                if let Some(state) = state_ptr.as_mut() {
                    release_gdi_cache(state);
                }
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

pub(crate) fn capture_interactive(
    cap: super::VirtualDesktopCapture,
) -> Result<super::CaptureOutcome, String> {
    super::enumerate_windows();

    let (hwnd, hinstance) = create_overlay_window()?;

    let state = Box::new(OverlayState {
        screenshot_bgra: cap.bgra,
        screen_w: cap.width,
        screen_h: cap.height,
        virtual_left: cap.virtual_left,
        virtual_top: cap.virtual_top,
        primary_w: cap.primary_w,
        primary_h: cap.primary_h,
        selection: None,
        drag_start: None,
        auto_rect: None,
        result: None,
        hdc_cache: HDC::default(),
        hbmp_cache: HBITMAP::default(),
        hdc_mask: HDC::default(),
        hbmp_mask: HBITMAP::default(),
        border_brush: HBRUSH::default(),
        cache_initialized: false,
        hdc_double: HDC::default(),
        hbmp_double: HBITMAP::default(),
        switching_windows: false,
    });

    let state_ptr = Box::into_raw(state);
    OVERLAY_STATE.with(|s| s.set(state_ptr));
    OVERLAY_HWND.with(|h| h.set(hwnd));
    let _ = unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize) };

    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hinstance, 0) }
        .unwrap_or(HHOOK(0));
    let _hook_guard = HookGuard(hook);

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            cap.virtual_left,
            cap.virtual_top,
            cap.width as i32,
            cap.height as i32,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
    }

    let mut msg = MSG::default();
    unsafe {
        loop {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 == 0 || ret.0 == -1 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    OVERLAY_HWND.with(|h| h.set(HWND(0)));
    unsafe {
        let _ = DestroyWindow(hwnd);
    }

    let state = unsafe { Box::from_raw(state_ptr) };
    OVERLAY_STATE.with(|s| s.set(std::ptr::null_mut()));

    Ok(state.result.unwrap_or(super::CaptureOutcome::Cancelled))
}
