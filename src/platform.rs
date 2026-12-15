use crate::{config::Chord, wide};
use std::{
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows::{
    core::{factory, HSTRING},
    Security::Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier},
    Win32::System::WinRT::{
        IUserConsentVerifierInterop, RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
    },
};
use windows_future::IAsyncOperation;
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, SystemInformation::*},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

pub const TRAY: u32 = WM_APP + 4;
pub const AUTH: u32 = WM_APP + 5;
pub const OPEN: u32 = WM_APP + 6;
pub const IDLE: usize = 55;
pub const NOTE: usize = 56;

pub fn register(hwnd: HWND, id: usize, chord: Chord) -> bool {
    unsafe { RegisterHotKey(hwnd, 100 + id as i32, chord.mods | MOD_NOREPEAT, chord.key) != 0 }
}
pub fn unbind(hwnd: HWND, id: usize) {
    unsafe {
        UnregisterHotKey(hwnd, 100 + id as i32);
    }
}
pub fn down(key: u16) -> bool {
    unsafe { GetKeyState(key as i32) < 0 }
}
pub fn modifiers() -> u32 {
    [
        (VK_CONTROL, MOD_CONTROL),
        (VK_MENU, MOD_ALT),
        (VK_SHIFT, MOD_SHIFT),
    ]
    .into_iter()
    .filter_map(|(key, modifier)| down(key).then_some(modifier))
    .sum()
}

pub fn idle_time() -> Option<(u32, u32)> {
    let mut input = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe { (GetLastInputInfo(&mut input) != 0).then(|| (GetTickCount(), input.dwTime)) }
}
pub fn time() -> String {
    let mut t = SYSTEMTIME::default();
    unsafe {
        GetLocalTime(&mut t);
    }
    format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
}

pub fn icon() -> HICON {
    unsafe { LoadIconW(GetModuleHandleW(null()), std::ptr::without_provenance(1)) }
}
pub fn tray(hwnd: HWND, add: bool) -> bool {
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            hIcon: icon(),
            uCallbackMessage: TRAY,
            ..Default::default()
        };
        let tip = wide("Drape  ·  Click to open");
        data.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &data) != 0
    }
}
pub fn menu(hwnd: HWND, keys: &[Chord; 5], failed: &[bool; 5]) -> i32 {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        for (id, text, key) in [
            (1, "Open Drape", None),
            (2, "Draw an area", Some(1)),
            (3, "Undo last area", Some(2)),
            (4, "Clear all areas", None),
            (5, "Toggle all screens", Some(0)),
            (6, "Panic cover", Some(3)),
            (8, "Switch screen style", Some(4)),
            (7, "Quit Drape", None),
        ] {
            if [2, 5, 7].contains(&id) {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            let label = match key {
                Some(i) => format!(
                    "{}\t{}{}",
                    text,
                    if failed[i] { "Busy · " } else { "" },
                    keys[i].label()
                ),
                None => text.into(),
            };
            AppendMenuW(menu, MF_STRING, id, wide(&label).as_ptr());
        }
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD,
            p.x,
            p.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        id
    }
}

// This filter exists only during opted-in covers. Pass everything except
// task-switch Tab presses straight through, without copying or storing input.
#[derive(Default)]
pub struct TaskFilter(HHOOK);
unsafe extern "system" fn filter(code: i32, w: usize, l: isize) -> isize {
    if code == HC_ACTION as i32 && matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
        let event = &*(l as *const KBDLLHOOKSTRUCT);
        if event.vkCode == VK_TAB as u32
            && (event.flags & LLKHF_ALTDOWN != 0
                || GetAsyncKeyState(VK_LWIN as i32) < 0
                || GetAsyncKeyState(VK_RWIN as i32) < 0)
        {
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}
impl TaskFilter {
    pub fn enable(&mut self, on: bool) -> bool {
        unsafe {
            if on && self.0.is_null() {
                self.0 =
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(filter), GetModuleHandleW(null()), 0);
            } else if !on && !self.0.is_null() {
                UnhookWindowsHookEx(self.0);
                self.0 = null_mut();
            }
        }
        !on || !self.0.is_null()
    }
}
impl Drop for TaskFilter {
    fn drop(&mut self) {
        self.enable(false);
    }
}

// The Windows prompt owns authentication. No PIN or biometric data enters Drape.
pub fn verify(hwnd: HWND, quit: bool) -> mpsc::Receiver<bool> {
    let (tx, rx) = mpsc::channel();
    let address = hwnd as usize;
    std::thread::spawn(move || unsafe {
        let ok = if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
            let result = prompt(address, quit);
            RoUninitialize();
            matches!(result, Ok(UserConsentVerificationResult::Verified))
        } else {
            false
        };
        let _ = tx.send(ok);
        PostMessageW(address as HWND, AUTH, 0, 0);
    });
    rx
}
unsafe fn prompt(
    address: usize,
    quit: bool,
) -> windows::core::Result<UserConsentVerificationResult> {
    let verifier: IUserConsentVerifierInterop = factory::<UserConsentVerifier, _>()?;
    let reason = if quit {
        "Quit Drape"
    } else {
        "Change Drape exit protection"
    };
    let task: IAsyncOperation<UserConsentVerificationResult> = verifier
        .RequestVerificationForWindowAsync(
            windows::Win32::Foundation::HWND(address as *mut _),
            &HSTRING::from(reason),
        )?;
    task.get()
}
