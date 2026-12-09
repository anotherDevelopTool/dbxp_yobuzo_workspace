mod native_overlay;
mod windows;

use std::ffi::c_void;
use std::mem;

use ::windows::Win32::Foundation::{HANDLE, HWND};
use ::windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, RGBQUAD, SRCCOPY,
};
use ::windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SYSTEM_METRICS_INDEX};

pub(crate) use windows::{enumerate_windows, find_window_at_point};

const SM_XVIRTUALSCREEN: SYSTEM_METRICS_INDEX = SYSTEM_METRICS_INDEX(76);
const SM_YVIRTUALSCREEN: SYSTEM_METRICS_INDEX = SYSTEM_METRICS_INDEX(77);
const SM_CXVIRTUALSCREEN: SYSTEM_METRICS_INDEX = SYSTEM_METRICS_INDEX(78);
const SM_CYVIRTUALSCREEN: SYSTEM_METRICS_INDEX = SYSTEM_METRICS_INDEX(79);
const SM_CXSCREEN: SYSTEM_METRICS_INDEX = SYSTEM_METRICS_INDEX(0);
const SM_CYSCREEN: SYSTEM_METRICS_INDEX = SYSTEM_METRICS_INDEX(1);

pub enum CaptureOutcome {
    Captured {
        rgba: Vec<u8>,
        width: u32,
        height: u32,
    },
    Cancelled,
}

pub(crate) struct VirtualDesktopCapture {
    pub bgra: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub virtual_left: i32,
    pub virtual_top: i32,
    pub primary_w: u32,
    pub primary_h: u32,
}

pub(crate) fn capture_virtual_desktop() -> Result<VirtualDesktopCapture, String> {
    unsafe {
        let hdc_screen = GetDC(HWND::default());
        if hdc_screen.0 == 0 {
            return Err("Failed to get screen device context".into());
        }

        let virtual_left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let virtual_top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let primary_w = GetSystemMetrics(SM_CXSCREEN);
        let primary_h = GetSystemMetrics(SM_CYSCREEN);

        if width <= 0 || height <= 0 {
            ReleaseDC(HWND::default(), hdc_screen);
            return Err("Virtual desktop dimensions are empty".into());
        }

        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.0 == 0 {
            ReleaseDC(HWND::default(), hdc_screen);
            return Err("Failed to create compatible memory DC".into());
        }

        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            bmiColors: [RGBQUAD::default(); 1],
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let hbmp = match CreateDIBSection(hdc_mem, &bi, DIB_RGB_COLORS, &mut bits, HANDLE(0), 0) {
            Ok(bmp) => bmp,
            Err(err) => {
                DeleteDC(hdc_mem);
                ReleaseDC(HWND::default(), hdc_screen);
                return Err(format!("Failed to create DIB section: {err}"));
            }
        };

        SelectObject(hdc_mem, hbmp);
        let _ = BitBlt(
            hdc_mem,
            0,
            0,
            width,
            height,
            hdc_screen,
            virtual_left,
            virtual_top,
            SRCCOPY,
        );

        let pixel_count = (width * height) as usize;
        let bgra_slice = std::slice::from_raw_parts(bits as *const u8, pixel_count * 4);
        let bgra = bgra_slice.to_vec();

        DeleteDC(hdc_mem);
        DeleteObject(hbmp);
        ReleaseDC(HWND::default(), hdc_screen);

        Ok(VirtualDesktopCapture {
            bgra,
            width: width as u32,
            height: height as u32,
            virtual_left,
            virtual_top,
            primary_w: primary_w.max(0) as u32,
            primary_h: primary_h.max(0) as u32,
        })
    }
}

pub(crate) fn crop_bgra(bgra: &[u8], screen_w: u32, x: u32, y: u32, w: u32, h: u32) -> Vec<u8> {
    let mut cropped = Vec::with_capacity((w * h * 4) as usize);
    for row in y..y + h {
        for col in x..x + w {
            let idx = ((row * screen_w + col) * 4) as usize;
            if idx + 4 <= bgra.len() {
                cropped.extend_from_slice(&bgra[idx..idx + 4]);
            }
        }
    }
    cropped
}

pub fn start_capture() -> Result<CaptureOutcome, String> {
    let cap = capture_virtual_desktop()?;
    native_overlay::capture_interactive(cap)
}
