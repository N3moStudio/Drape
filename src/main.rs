#![windows_subsystem = "windows"]

mod app;
mod blur;
mod config;
mod controls;
mod draw;
mod landscape;
mod overlay;
mod platform;
#[cfg(test)]
mod previews;
mod typography;
mod ui;

use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

const NAME: &str = "N3moStudio.Drape.Settings";
const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_THICKFRAME;
thread_local! {static APP:RefCell<Option<app::App>>=const{RefCell::new(None)};}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe fn resize(hwnd: HWND, dpi: u32, at: Option<RECT>) -> f32 {
    let rect = at.unwrap_or_default();
    let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTOPRIMARY);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(monitor, &mut info);
    let b = info.rcWork;
    let (w, h) = (b.right - b.left, b.bottom - b.top);
    let scale = (dpi as f32 / 96.)
        .min((w - 48) as f32 / ui::MIN_WIDTH as f32)
        .min((h - 100) as f32 / ui::HEIGHT as f32)
        .max(0.50);
    let initial = ui::WIDTH.min(((w - 48) as f32 / scale) as i32);
    let mut r = RECT {
        right: (initial as f32 * scale).round() as i32,
        bottom: (ui::HEIGHT as f32 * scale).round() as i32,
        ..Default::default()
    };
    AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, dpi);
    let (a, d) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = if at.is_some() {
        (
            rect.left.clamp(b.left, (b.right - a).max(b.left)),
            rect.top.clamp(b.top, (b.bottom - d).max(b.top)),
        )
    } else {
        (b.left + (w - a) / 2, b.top + (h - d) / 2)
    };
    SetWindowPos(hwnd, null_mut(), x, y, a, d, SWP_NOACTIVATE | SWP_NOZORDER);
    scale
}

// The settings window can be narrowed without scaling text down. Keep the
// single-page vertical extent, so actions are always within keyboard reach.
unsafe fn limits(hwnd: HWND, scale: f32, info: &mut MINMAXINFO) {
    let measure = |width: i32| {
        let mut r = RECT {
            right: (width as f32 * scale).round() as i32,
            bottom: (ui::HEIGHT as f32 * scale).round() as i32,
            ..Default::default()
        };
        AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, GetDpiForWindow(hwnd));
        POINT {
            x: r.right - r.left,
            y: r.bottom - r.top,
        }
    };
    info.ptMinTrackSize = measure(ui::MIN_WIDTH);
    info.ptMaxTrackSize = measure(ui::WIDTH + 128);
}

unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_DRAWITEM || msg == WM_ERASEBKGND {
        return 1;
    }
    // Win32 can synchronously re-enter a window procedure (e.g. ShowWindow).
    // Leave nested non-client messages to the default implementation.
    let result = APP.with(|slot| slot.try_borrow_mut().ok()?.as_mut()?.message(msg, w, l));
    // A modal Win32 menu can run a nested message loop while App is borrowed.
    // Never let a nested close fall through to DefWindowProc's DestroyWindow.
    if msg == WM_CLOSE && result.is_none() {
        return 0;
    }
    result.unwrap_or_else(|| DefWindowProcW(hwnd, msg, w, l))
}

unsafe fn run() -> Result<(), &'static str> {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let lock = CreateMutexW(null(), 0, wide("Local\\N3moStudio.Drape").as_ptr());
    if !lock.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
        let existing = FindWindowW(wide(NAME).as_ptr(), null());
        if !existing.is_null() {
            PostMessageW(existing, platform::OPEN, 0, 0);
        }
        CloseHandle(lock);
        return Ok(());
    }
    let _graphics = draw::Graphics::start().ok_or("Windows graphics failed to start.")?;
    let instance = GetModuleHandleW(null());
    let class = wide(NAME);
    if RegisterClassW(&WNDCLASSW {
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        lpfnWndProc: Some(window),
        hIcon: platform::icon(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..Default::default()
    }) == 0
    {
        return Err("Could not register the settings window.");
    }
    let hwnd = CreateWindowExW(
        0,
        class.as_ptr(),
        wide("Drape").as_ptr(),
        STYLE,
        0,
        0,
        600,
        400,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() || !overlay::register(hwnd) {
        return Err("Could not create the Drape windows.");
    }
    let scale = resize(hwnd, GetDpiForWindow(hwnd), None);
    let app = app::App::new(hwnd, scale);
    APP.with(|a| {
        a.replace(Some(app));
    });
    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    drop(APP.with(|a| a.take()));
    DestroyWindow(hwnd);
    if !lock.is_null() {
        CloseHandle(lock);
    }
    Ok(())
}
fn main() {
    unsafe {
        if let Err(message) = run() {
            MessageBoxW(
                null_mut(),
                wide(message).as_ptr(),
                wide("Drape").as_ptr(),
                MB_ICONERROR,
            );
        }
    }
}
