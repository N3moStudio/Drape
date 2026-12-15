//! Visible, named Win32 buttons back the custom-painted action rows. Windows
//! exposes their labels, focus, unavailable state and Invoke action to UIA.
//! The parent paints all rows in a single buffered pass, including the text.
use crate::{
    draw::R,
    ui::{Action, Target},
    wide,
};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

pub const HOVER: u32 = WM_APP + 7;
#[derive(Default)]
pub struct Controls(Vec<Button>);
struct Button {
    hwnd: HWND,
    target: Target,
    bounds: R,
}

pub fn pixels(r: R, scale: f32) -> R {
    let px = |d: i32| (d as f32 * scale).round() as i32;
    R(
        px(r.0),
        px(r.1),
        px(r.0 + r.2) - px(r.0),
        px(r.1 + r.3) - px(r.1),
    )
}
impl Controls {
    pub unsafe fn sync(&mut self, parent: HWND, targets: &[Target], scale: f32) {
        // Only move, relabel or replace controls that actually changed.
        for (i, t) in targets.iter().enumerate() {
            let bounds = pixels(t.rect, scale);
            let R(x, y, w, h) = bounds;
            if let Some(b) = self.0.get_mut(i) {
                if b.target.name != t.name {
                    SetWindowTextW(b.hwnd, wide(&t.name).as_ptr());
                }
                if b.target.enabled != t.enabled {
                    EnableWindow(b.hwnd, i32::from(t.enabled));
                }
                if b.bounds != bounds {
                    SetWindowPos(
                        b.hwnd,
                        null_mut(),
                        x,
                        y,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW,
                    );
                    b.bounds = bounds;
                }
                if b.target != *t {
                    b.target.clone_from(t);
                }
            } else {
                let style = WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | (BS_OWNERDRAW | BS_NOTIFY) as u32
                    | if t.enabled { 0 } else { WS_DISABLED };
                let hwnd = CreateWindowExW(
                    WS_EX_TRANSPARENT,
                    wide("BUTTON").as_ptr(),
                    wide(&t.name).as_ptr(),
                    style,
                    x,
                    y,
                    w,
                    h,
                    parent,
                    (i + 1) as HMENU,
                    GetModuleHandleW(null()),
                    null(),
                );
                if hwnd.is_null() {
                    break;
                }
                SetWindowSubclass(hwnd, Some(button), 1, 0);
                self.0.push(Button {
                    hwnd,
                    target: t.clone(),
                    bounds,
                });
            }
        }
        self.0.truncate(targets.len());
    }
    pub fn action_for(&self, child: HWND) -> Option<Action> {
        self.0
            .iter()
            .find(|b| b.hwnd == child && b.target.enabled)
            .map(|b| b.target.action)
    }
    pub fn focus(&self, action: Action) {
        if let Some(b) = self
            .0
            .iter()
            .find(|b| b.target.action == action && b.target.enabled)
        {
            unsafe {
                SetFocus(b.hwnd);
            }
        }
    }
}
impl Drop for Button {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn button(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    _: usize,
) -> isize {
    let parent = GetParent(hwnd);
    match msg {
        WM_ERASEBKGND => return 1,
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            return 1;
        }
        WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut track);
            SendMessageW(parent, HOVER, 0, hwnd as isize);
        }
        WM_MOUSELEAVE => {
            SendMessageW(parent, HOVER, 0, 0);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if w != VK_F4 as usize => {
            return SendMessageW(parent, msg, w, l)
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(button), id);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, w, l)
}
