use std::cell::RefCell;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongW, GetWindowRect, GetWindowTextW, IsWindowVisible,
    GWL_EXSTYLE, WS_EX_TOOLWINDOW,
};

const DWMWA_EXTENDED_FRAME_BOUNDS: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(9i32);
const DWMWA_CLOAKED: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(14i32);

#[derive(Clone, Debug)]
pub(crate) struct WindowInfo {
    pub rect: RECT,
}

thread_local! {
    static WINDOWS: RefCell<Vec<WindowInfo>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, _lparam: LPARAM) -> BOOL {
    if unsafe { IsWindowVisible(hwnd) }.as_bool() {
        let mut cloaked: BOOL = BOOL(0);
        let _ = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut BOOL as *mut std::ffi::c_void,
                std::mem::size_of::<BOOL>() as u32,
            )
        };
        if cloaked.0 != 0 {
            return BOOL(1);
        }

        let mut class_buf = [0u16; 256];
        let class_len = unsafe { GetClassNameW(hwnd, &mut class_buf) };
        let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);

        let is_taskbar = class_name == "Shell_TrayWnd" || class_name == "Shell_SecondaryTrayWnd";

        if !is_taskbar {
            let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
            if ex_style & WS_EX_TOOLWINDOW.0 as i32 != 0 {
                return BOOL(1);
            }
        }

        let mut title_buf = [0u16; 256];
        let len = unsafe { GetWindowTextW(hwnd, &mut title_buf) };
        let title = String::from_utf16_lossy(&title_buf[..len as usize]);

        if !is_taskbar && title.is_empty() {
            return BOOL(1);
        }

        let mut rect = RECT::default();
        let got_rect = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut rect as *mut RECT as *mut std::ffi::c_void,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok()
        };
        if !got_rect && unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return BOOL(1);
        }

        if rect.right - rect.left < 50 || rect.bottom - rect.top < 50 {
            return BOOL(1);
        }

        WINDOWS.with(|w| {
            w.borrow_mut().push(WindowInfo { rect });
        });
    }
    BOOL(1)
}

pub(crate) fn enumerate_windows() {
    WINDOWS.with(|w| w.borrow_mut().clear());
    unsafe {
        let _ = EnumWindows(Some(enum_windows_proc), LPARAM(0));
    }
}

pub(crate) fn find_window_at_point(x: i32, y: i32) -> Option<WindowInfo> {
    WINDOWS.with(|w| {
        w.borrow()
            .iter()
            .find(|win| x >= win.rect.left && x < win.rect.right && y >= win.rect.top && y < win.rect.bottom)
            .cloned()
    })
}
