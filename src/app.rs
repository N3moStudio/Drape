use crate::{
    config::{Chord, Options, MODES},
    draw::{Buffer, Canvas},
    overlay::{self, Covers, Picker},
    platform::*,
    ui::*,
};
use std::{
    ptr::{null, null_mut},
    sync::mpsc::Receiver,
};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

use crate::controls::{pixels, Controls, HOVER};
use windows_sys::Win32::Graphics::Dwm::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    CloseToTray,
    Quit,
    SetProtection(bool),
}
impl Request {
    fn reason(self) -> &'static str {
        match self {
            Self::CloseToTray => "Confirm it's you to close Drape.",
            Self::Quit => "Confirm it's you to quit Drape.",
            Self::SetProtection(true) => "Confirm it's you to enable Drape exit protection.",
            Self::SetProtection(false) => "Confirm it's you to turn off Drape exit protection.",
        }
    }
}
type Prompt = fn(HWND, HWND, &'static str) -> std::io::Result<Receiver<Verification>>;
pub struct App {
    controls: Controls,
    pub hwnd: HWND,
    pub scale: f32,
    o: Options,
    ui: Ui,
    covers: Covers,
    picker: Option<Picker>,
    filter: TaskFilter,
    pending: Option<(Request, Receiver<Verification>)>,
    prompt: Prompt,
    prev: HWND,
    tray_ok: bool,
    reopen: bool,
    restart: u32,
    pressed: Option<Action>,
}
impl App {
    pub fn new(hwnd: HWND, scale: f32) -> Self {
        let mut o = Options::load();
        let protected = !cfg!(test) && o.initialize_protection(hello_available);
        let mut ui = Ui::default();
        let changed = o.register_keys(&mut ui.failed, |i, chord| register(hwnd, i, chord));
        let restart = unsafe { RegisterWindowMessageW(crate::wide("TaskbarCreated").as_ptr()) };
        let mut a = Self {
            controls: Controls::default(),
            hwnd,
            scale,
            o,
            ui,
            covers: Covers::default(),
            picker: None,
            filter: TaskFilter::default(),
            pending: None,
            prompt: verify,
            prev: null_mut(),
            tray_ok: !cfg!(test) && tray(hwnd, true),
            reopen: false,
            restart,
            pressed: None,
        };
        a.appearance();
        a.idle_timer();
        if changed {
            a.note("Some shortcuts changed. See the keys above.");
        }
        if protected || changed {
            a.persist();
        }
        a
    }
    fn appearance(&mut self) {
        self.ui.contrast = high_contrast();
        let dark = i32::from(!self.ui.contrast && self.o.theme == 5);
        unsafe {
            DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&dark as *const i32).cast(),
                4,
            );
        }
        self.repaint();
    }
    fn hover(&mut self, next: Option<Action>) {
        if self.ui.hover == next {
            return;
        }
        for t in &self.ui.hits {
            if [self.ui.hover, next].contains(&Some(t.action)) {
                let crate::draw::R(x, y, w, h) = pixels(t.rect.inset(-3), self.scale);
                unsafe {
                    InvalidateRect(
                        self.hwnd,
                        &RECT {
                            left: x,
                            top: y,
                            right: x + w,
                            bottom: y + h,
                        },
                        0,
                    );
                }
            }
        }
        self.ui.hover = next;
    }
    fn idle_timer(&mut self) {
        unsafe {
            KillTimer(self.hwnd, IDLE);
            if self.o.auto && SetTimer(self.hwnd, IDLE, 1000, None) == 0 {
                self.o.auto = false;
                self.note("AutoVeil could not start.");
            }
        }
    }
    fn repaint(&self) {
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
    pub fn open(&mut self) {
        if self.covers.full() {
            return;
        }
        unsafe {
            ShowWindow(self.hwnd, SW_RESTORE);
            SetForegroundWindow(self.hwnd);
            self.repaint();
        }
    }
    fn hide(&mut self) {
        self.ui.release_preview();
        self.ui.recording = None;
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }
    fn note(&mut self, text: &str) {
        self.ui.note = text.to_owned();
        unsafe {
            SetTimer(self.hwnd, NOTE, 4000, None);
        }
        self.repaint();
    }
    fn log(&mut self, text: &str) {
        if !self.o.history {
            return;
        }
        self.ui.events.push_front((time(), text.into()));
        self.ui.events.truncate(8);
    }
    fn persist(&mut self) {
        if self.o.save().is_err() {
            self.note("Could not save. Changes last until you quit.");
        }
    }
    fn refresh(&mut self) {
        self.ui.areas = self.covers.count();
        if !self
            .filter
            .enable(self.o.guard_tabs && (self.covers.full() || self.ui.areas > 0))
        {
            self.note("Task switching could not be filtered.");
        }
        self.repaint();
    }
    fn all(&mut self, panic: bool) {
        self.picker.take();
        self.ui.recording = None;
        if !self.covers.full() {
            self.prev = unsafe { GetForegroundWindow() };
        }
        if !self.covers.cover(&self.o, panic, self.ui.failed[ALL]) {
            self.note("Check your monitors. Some screens are visible.");
        }
        self.log(if panic {
            "Panic cover activated"
        } else {
            "Full-screen cover activated"
        });
        self.refresh();
    }
    fn restore(&mut self) {
        if !self.covers.full() {
            return;
        }
        self.covers.restore(&self.o);
        if !self.prev.is_null() {
            unsafe {
                SetForegroundWindow(self.prev);
            }
        }
        self.prev = null_mut();
        self.log("Screens restored");
        self.refresh();
    }
    fn start_picker(&mut self) {
        if self.picker.is_some() {
            self.cancel();
            return;
        }
        self.reopen = unsafe { IsWindowVisible(self.hwnd) != 0 && IsIconic(self.hwnd) == 0 };
        if self.reopen {
            self.hide();
        }
        self.picker = Picker::start();
        if self.picker.is_none() {
            self.open();
            self.note("Could not start selection. Please try again.");
        }
    }
    fn cancel(&mut self) {
        if self.picker.take().is_some() && self.reopen {
            self.open();
        }
    }
    fn picked(&mut self) {
        if let Some(picker) = self.picker.take() {
            if let Some(rect) = picker.finish() {
                if self.covers.add(rect, &self.o) {
                    self.log("Area covered");
                } else {
                    self.open();
                    self.note("Could not create a cover.");
                }
            } else if self.reopen {
                self.open();
            }
            self.refresh();
        }
    }
    fn remove(&mut self, all: bool) {
        if self.covers.count() == 0 {
            self.note("There are no areas to remove.");
            return;
        }
        self.covers.undo(all, &self.o);
        self.log(if all {
            "All areas removed"
        } else {
            "Last area removed"
        });
        self.refresh();
    }
    fn shortcut(&mut self, id: usize) {
        self.ui.recording = None;
        match id {
            ALL if self.covers.full() => self.restore(),
            ALL | PANIC => self.all(id == PANIC),
            SWITCH => {
                self.o.scene = (self.o.scene + 1) % MODES.len();
                self.covers.switch(&self.o);
                self.persist();
                self.log(&format!("Screen style set to {}", MODES[self.o.scene]));
                self.note(&format!("Screen style set to {}", MODES[self.o.scene]));
            }
            SELECT if !self.covers.full() => self.start_picker(),
            UNDO if self.picker.is_some() => self.cancel(),
            UNDO if !self.covers.full() => self.remove(false),
            _ => {}
        }
    }
    fn protect(&mut self, request: Request) {
        if self.pending.is_some() {
            return;
        }
        if !self.o.verify_exit && !matches!(request, Request::SetProtection(_)) {
            self.complete(request);
            return;
        }
        self.ui.recording = None;
        let owner = if let Some(cover) = self.covers.active_window() {
            cover
        } else {
            if !cfg!(test) {
                self.open();
            }
            self.hwnd
        };
        match (self.prompt)(self.hwnd, owner, request.reason()) {
            Ok(rx) => self.pending = Some((request, rx)),
            Err(_) => self.note("Windows Hello could not start. Drape is open."),
        }
    }
    fn complete(&mut self, request: Request) {
        match request {
            Request::CloseToTray if self.tray_ok => self.hide(),
            Request::CloseToTray => self.note("Tray unavailable. Drape stayed open."),
            Request::Quit => unsafe {
                PostQuitMessage(0);
            },
            Request::SetProtection(on) => {
                self.o.verify_exit = on;
                self.o.exit_configured = true;
                self.persist();
                self.refresh();
            }
        }
    }
    fn verified(&mut self) {
        let Some((request, rx)) = self.pending.as_ref() else {
            return;
        };
        let request = *request;
        let result = match rx.try_recv() {
            Ok(answer) => answer,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Verification::Unavailable,
        };
        self.pending = None;
        match result {
            Verification::Approved => self.complete(request),
            Verification::Cancelled => self.note("Cancelled. Drape stayed open."),
            Verification::Unavailable => self.note("Windows Hello unavailable. Nothing changed."),
        }
    }
    fn act(&mut self, action: Action) {
        if self.pending.is_some() {
            return;
        }
        let old = self.o.clone();
        self.ui.recording = None;
        match action {
            Action::Run(i) => self.shortcut(i),
            Action::EditKeys => return self.act(Action::Page(3)),
            Action::ScreenSettings => return self.act(Action::Page(1)),
            Action::Page(n) => {
                self.ui.page = n;
                self.ui.hover = None;
                self.ui.focus = None;
                self.ui.release_preview();
                unsafe {
                    SetFocus(self.hwnd);
                }
            }
            Action::Scene(n) => self.o.scene = n,
            Action::Level(n) => self.o.strength = n,
            Action::Bind(i) => self.ui.recording = Some(i),
            Action::Auto => {
                self.o.auto = !self.o.auto;
                self.idle_timer();
            }
            Action::Delay(n) => self.o.delay = n,
            Action::Solid => self.o.solid_areas = !self.o.solid_areas,
            Action::Guard => self.o.guard_tabs = !self.o.guard_tabs,
            Action::Block => self.o.block_clicks = !self.o.block_clicks,
            Action::Hint => self.o.hint = !self.o.hint,
            Action::Verify => self.protect(Request::SetProtection(!self.o.verify_exit)),
            Action::Theme(n) => {
                self.o.theme = n;
                self.appearance();
            }
            Action::Layout(n) => self.o.layout = n,
            Action::Instant => self.o.instant = !self.o.instant,
            Action::Tray => self.o.to_tray = !self.o.to_tray,
            Action::History => {
                self.o.history = !self.o.history;
                if !self.o.history {
                    self.ui.events.clear();
                }
            }
            Action::Forget => self.ui.events.clear(),
            Action::Clear => self.remove(true),
            Action::Quit => self.protect(Request::Quit),
        }
        if self.o != old && action != Action::Run(SWITCH) {
            self.persist();
        }
        self.refresh();
    }
    fn assign(&mut self, i: usize, chord: Chord) {
        if !chord.valid() {
            self.note("Use Ctrl or Alt plus a letter or number. Shift is optional.");
            return;
        }
        let old = self.o.keys[i];
        if self
            .o
            .keys
            .iter()
            .enumerate()
            .any(|(k, v)| k != i && *v == chord)
        {
            self.note("That combination belongs to another action.");
            return;
        }
        unbind(self.hwnd, i);
        if register(self.hwnd, i, chord) {
            self.o.keys[i] = chord;
            self.o.custom_keys[i] = true;
            self.ui.failed[i] = false;
            self.ui.recording = None;
            self.ui.note.clear();
            self.persist();
        } else {
            self.ui.failed[i] = !register(self.hwnd, i, old);
            self.note("Shortcut unavailable. Choose another combination.");
        }
        self.repaint();
    }
    fn key(&mut self, key: u16) {
        if let Some(i) = self.ui.recording {
            match key {
                VK_ESCAPE => {
                    self.ui.recording = None;
                    self.repaint();
                }
                VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN => {}
                _ => self.assign(
                    i,
                    Chord {
                        mods: modifiers(),
                        key: key as u32,
                    },
                ),
            }
        } else {
            match key {
                VK_TAB => {
                    self.ui.step(down(VK_SHIFT));
                    if let Some(a) = self.ui.focus {
                        self.controls.focus(a);
                    }
                    self.repaint();
                }
                VK_SPACE | VK_RETURN => {
                    if let Some(a) = self
                        .ui
                        .focus
                        .filter(|a| self.ui.hits.iter().any(|t| t.enabled && t.action == *a))
                    {
                        self.act(a);
                    }
                }
                VK_ESCAPE if self.ui.page == SETTINGS => self.act(Action::Page(0)),
                VK_ESCAPE if self.ui.page != 0 => self.act(Action::Page(SETTINGS)),
                VK_ESCAPE => {
                    self.ui.focus = None;
                    self.repaint();
                }
                _ => {}
            }
        }
    }
    fn hit(&self, l: isize) -> Option<Action> {
        let dip = |n: i16| (n as f32 / self.scale) as i32;
        self.ui.hit(dip(l as i16), dip((l >> 16) as i16))
    }
    unsafe fn paint(&mut self) {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(self.hwnd, &mut ps);
        let mut r = RECT::default();
        GetClientRect(self.hwnd, &mut r);
        let dirty = ps.rcPaint;
        let (x, y) = (dirty.left, dirty.top);
        let (w, h) = (dirty.right - x, dirty.bottom - y);
        if w > 0 && h > 0 {
            if let Some(buf) = Buffer::new(w, h) {
                let width = ((r.right as f32 / self.scale).round() as i32).max(MIN_WIDTH);
                let mut c = Canvas::new(buf.dc, self.scale);
                c.offset(-x, -y);
                self.ui.paint(&mut c, &self.o, width);
                drop(c);
                self.controls.sync(self.hwnd, &self.ui.hits, self.scale);
                BitBlt(dc, x, y, w, h, buf.dc, 0, 0, SRCCOPY);
            }
        }
        EndPaint(self.hwnd, &ps);
    }
    pub unsafe fn message(&mut self, msg: u32, w: usize, l: isize) -> Option<isize> {
        match msg {
            WM_GETMINMAXINFO => crate::limits(self.hwnd, self.scale, &mut *(l as *mut MINMAXINFO)),
            WM_SIZE if w == SIZE_MINIMIZED as usize => self.ui.release_preview(),
            WM_SIZE => self.repaint(),
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => self.appearance(),
            HOVER => self.hover(self.controls.action_for(l as HWND)),
            WM_COMMAND if l != 0 => {
                if let Some(a) = self.controls.action_for(l as HWND) {
                    match (w >> 16) as u32 {
                        BN_CLICKED => self.act(a),
                        BN_SETFOCUS => {
                            self.ui.focus = Some(a);
                            self.repaint();
                        }
                        _ => {}
                    }
                }
            }
            WM_PAINT => self.paint(),
            WM_MOUSEMOVE => {
                let hover = self.hit(l);
                if hover != self.ui.hover {
                    self.hover(hover);
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut track);
                }
                SetCursor(LoadCursorW(
                    null_mut(),
                    if hover.is_some() { IDC_HAND } else { IDC_ARROW },
                ));
            }
            WM_MOUSELEAVE => self.hover(None),
            WM_LBUTTONDOWN => {
                self.pressed = self.hit(l);
                self.ui.focus = None;
                SetCapture(self.hwnd);
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                if let Some(a) = self.pressed.take().filter(|a| Some(*a) == self.hit(l)) {
                    self.act(a);
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if self.ui.recording.is_some() || msg == WM_KEYDOWN => {
                if l & (1 << 30) == 0 {
                    self.key(w as u16);
                }
            }
            WM_ACTIVATE if (w & 0xffff) == WA_INACTIVE as usize => {
                self.ui.recording = None;
                self.pressed = None;
                self.repaint();
            }
            WM_HOTKEY if (100..105).contains(&w) => {
                if let Some(i) = self.ui.recording {
                    self.assign(i, self.o.keys[w - 100]);
                } else {
                    self.shortcut(w - 100);
                }
            }
            WM_TIMER if w == overlay::TICK => self.covers.tick(false),
            WM_TIMER if w == NOTE => {
                self.ui.note.clear();
                KillTimer(self.hwnd, NOTE);
                self.repaint();
            }
            WM_TIMER if w == IDLE => {
                if self.picker.is_none()
                    && !self.covers.full()
                    && self.pending.is_none()
                    && idle_time().is_some_and(|(now, last)| self.o.idle_due(now, last))
                {
                    self.all(false);
                }
            }
            WM_DISPLAYCHANGE => {
                self.cancel();
                if self.covers.full() {
                    self.all(true);
                }
                if self.covers.count() != 0 {
                    self.note("Displays changed. Check your covered areas.");
                }
            }
            WM_DPICHANGED => {
                let suggested = *(l as *const RECT);
                self.scale = crate::resize(self.hwnd, (w & 0xffff) as u32, Some(suggested));
                self.repaint();
            }
            overlay::PICKED => self.picked(),
            overlay::RESTORE => self.restore(),
            overlay::CANCEL => self.cancel(),
            OPEN if self.pending.is_none() => self.open(),
            AUTH => self.verified(),
            TRAY | OPEN if self.pending.is_some() => {}
            TRAY if l as u32 == WM_LBUTTONUP => self.open(),
            TRAY if l as u32 == WM_RBUTTONUP => {
                match menu(self.hwnd, &self.o.keys, &self.ui.failed) {
                    1 => self.open(),
                    2 => self.shortcut(SELECT),
                    3 => self.shortcut(UNDO),
                    4 => self.remove(true),
                    5 => self.shortcut(ALL),
                    6 => self.shortcut(PANIC),
                    7 => self.protect(Request::Quit),
                    8 => self.shortcut(SWITCH),
                    _ => {}
                }
            }
            WM_CLOSE if self.o.to_tray && self.tray_ok => self.protect(Request::CloseToTray),
            WM_CLOSE => self.protect(Request::Quit),
            _ if msg == self.restart && msg != 0 => {
                self.tray_ok = tray(self.hwnd, true);
                if !self.tray_ok {
                    self.open();
                }
            }
            _ => return None,
        }
        Some(0)
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if self.tray_ok {
            tray(self.hwnd, false);
        }
        for i in 0..self.o.keys.len() {
            unbind(self.hwnd, i);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{draw::Graphics, wide};
    #[test]
    #[ignore = "Uses a hidden native window and briefly registers test shortcuts"]
    fn native_controls_and_shortcut_conflicts() {
        let _graphics = Graphics::start().unwrap();
        unsafe {
            let class = wide("STATIC");
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                WIDTH,
                HEIGHT,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!hwnd.is_null());
            let mut a = App::new(hwnd, 1.);
            let buf = Buffer::new(WIDTH, HEIGHT).unwrap();
            let render = |a: &mut App| {
                a.ui.paint(&mut Canvas::new(buf.dc, 1.), &a.o, WIDTH);
                a.controls.sync(hwnd, &a.ui.hits, 1.);
                for (i, t) in a.ui.hits.iter().enumerate() {
                    let child = GetDlgItem(hwnd, 1 + i as i32);
                    assert!(!child.is_null());
                    let mut s = [0; 256];
                    let len = GetWindowTextW(child, s.as_mut_ptr(), s.len() as i32);
                    assert_eq!(String::from_utf16_lossy(&s[..len as usize]), t.name);
                    assert_eq!(IsWindowEnabled(child) != 0, t.enabled);
                }
            };
            render(&mut a);
            let id = 1 + a
                .ui
                .hits
                .iter()
                .position(|t| t.action == Action::EditKeys)
                .unwrap() as i32;
            let button = GetDlgItem(hwnd, id);
            a.message(WM_COMMAND, id as usize, button as isize);
            assert_eq!(a.ui.page, 3);
            render(&mut a);
            a.act(Action::Bind(SELECT));
            a.assign(SELECT, a.o.keys[ALL]);
            assert!(a.ui.note.contains("another action"));
            a.key(VK_ESCAPE);
            assert_eq!(a.ui.recording, None);
            let mut spare = (65..=90)
                .map(|key| Chord {
                    mods: MOD_CONTROL | MOD_ALT | MOD_SHIFT,
                    key,
                })
                .filter(|c| register(hwnd, 99, *c));
            let first = spare.next().unwrap();
            unbind(hwnd, 99);
            a.assign(SELECT, first);
            assert_eq!(a.o.keys[SELECT], first);
            let busy = spare.next().unwrap();
            a.assign(SELECT, busy);
            assert_eq!(a.o.keys[SELECT], first);
            assert!(a.ui.note.contains("unavailable"));
            assert!(!a.ui.failed[SELECT]);
            assert!(!register(hwnd, 98, first));
            assert_eq!(Options::load().keys[SELECT], first);
            unbind(hwnd, 99);
            for page in 0..=SETTINGS {
                a.act(Action::Page(page));
                render(&mut a);
            }
            // Simulate the OS result, never a user's PIN or biometric input.
            // A second close request and an empty wakeup cannot change the pending action.
            a.o.verify_exit = true;
            a.o.to_tray = true;
            a.tray_ok = true;
            a.prompt = |_, _, reason| {
                assert_eq!(reason, "Confirm it's you to close Drape.");
                let (tx, rx) = std::sync::mpsc::channel();
                tx.send(Verification::Cancelled).unwrap();
                Ok(rx)
            };
            a.message(WM_CLOSE, 0, 0);
            a.protect(Request::Quit);
            assert_eq!(a.pending.as_ref().unwrap().0, Request::CloseToTray);
            a.message(AUTH, 0, 0);
            assert!(a.pending.is_none() && a.ui.note.contains("Cancelled"));
            a.prompt = |_, _, _| Err(std::io::Error::other("Unavailable"));
            a.message(WM_CLOSE, 0, 0);
            assert!(a.pending.is_none() && a.ui.note.contains("could not start"));
            a.prompt = |_, _, _| Ok(std::sync::mpsc::channel().1);
            a.act(Action::Verify);
            a.verified();
            assert!(a.pending.is_none() && a.o.verify_exit);
            a.tray_ok = false;
            a.message(WM_CLOSE, 0, 0);
            assert_eq!(a.pending.as_ref().unwrap().0, Request::Quit);
            a.verified();
            a.tray_ok = true;
            a.o.to_tray = false;
            a.message(WM_CLOSE, 0, 0);
            assert_eq!(a.pending.as_ref().unwrap().0, Request::Quit);
            a.verified();
            a.o.to_tray = true;
            let (tx, rx) = std::sync::mpsc::channel();
            a.pending = Some((Request::CloseToTray, rx));
            a.verified();
            assert!(a.pending.is_some());
            a.ui.recording = Some(SELECT);
            tx.send(Verification::Approved).unwrap();
            a.verified();
            assert!(a.pending.is_none() && a.ui.recording.is_none());
            let mut event = MSG::default();
            assert_eq!(
                PeekMessageW(&mut event, null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE),
                0
            );
            a.prompt = |_, _, reason| {
                assert_eq!(reason, "Confirm it's you to quit Drape.");
                let (tx, rx) = std::sync::mpsc::channel();
                tx.send(Verification::Approved).unwrap();
                Ok(rx)
            };
            a.act(Action::Quit);
            assert_eq!(
                PeekMessageW(&mut event, null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE),
                0
            );
            a.verified();
            assert_ne!(
                PeekMessageW(&mut event, null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE),
                0
            );
            a.tray_ok = false;
            drop(a);
            DestroyWindow(hwnd);
            std::fs::remove_file(crate::config::path().unwrap()).unwrap();
        }
    }
}
