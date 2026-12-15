use crate::{
    blur,
    config::Options,
    draw::{Buffer, Canvas, Text, CENTER, R},
    wide,
};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub const PICKED: u32 = WM_APP + 1;
pub const RESTORE: u32 = WM_APP + 2;
pub const CANCEL: u32 = WM_APP + 3;
pub const TICK: usize = 41;
const INK: u32 = 0x18253a;
const PANEL: &str = "Drape.Surface";
const PICKER: &str = "Drape.Selection";
type Drag = ((i32, i32), (i32, i32));
thread_local! {
    static DRAG:Cell<Option<Drag>>=const{Cell::new(None)};
    static OWNER:Cell<HWND>=const{Cell::new(null_mut())};
}
pub unsafe fn register(owner: HWND) -> bool {
    OWNER.set(owner);
    for (name, proc, cursor) in [
        (
            PANEL,
            Some(paint as unsafe extern "system" fn(_, _, _, _) -> _),
            IDC_ARROW,
        ),
        (
            PICKER,
            Some(pick as unsafe extern "system" fn(_, _, _, _) -> _),
            IDC_CROSS,
        ),
    ] {
        if RegisterClassW(&WNDCLASSW {
            lpfnWndProc: proc,
            hInstance: GetModuleHandleW(null()),
            lpszClassName: wide(name).as_ptr(),
            hCursor: LoadCursorW(null_mut(), cursor),
            style: CS_DBLCLKS,
            ..Default::default()
        }) == 0
        {
            return false;
        }
    }
    true
}
fn desktop() -> R {
    unsafe {
        R(
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}
fn displays() -> Vec<R> {
    unsafe extern "system" fn visit(_: HMONITOR, _: HDC, rect: *mut RECT, data: LPARAM) -> i32 {
        let r = *rect;
        (*(data as *mut Vec<R>)).push(R(r.left, r.top, r.right - r.left, r.bottom - r.top));
        1
    }
    let mut items = vec![];
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(visit),
            &mut items as *mut Vec<R> as isize,
        );
    }
    if items.is_empty() {
        items.push(desktop());
    }
    items
}
unsafe fn popup(name: &str, R(x, y, w, h): R, extra: u32) -> HWND {
    CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | extra,
        wide(name).as_ptr(),
        wide("Drape").as_ptr(),
        WS_POPUP,
        x,
        y,
        w,
        h,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    )
}

fn normalized(a: (i32, i32), b: (i32, i32)) -> R {
    R(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}
fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p);
    }
    (p.x, p.y)
}
pub struct Picker(HWND);
impl Picker {
    pub fn start() -> Option<Self> {
        unsafe {
            DRAG.set(None);
            let hwnd = popup(PICKER, desktop(), 0);
            if hwnd.is_null() {
                return None;
            }
            if SetLayeredWindowAttributes(hwnd, 0, 113, LWA_ALPHA) == 0 {
                DestroyWindow(hwnd);
                return None;
            }
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            Some(Self(hwnd))
        }
    }
    pub fn finish(self) -> Option<R> {
        let (a, b) = DRAG.take()?;
        let r = normalized(a, b);
        drop(self);
        if r.2 < 8 || r.3 < 8 {
            return None;
        }
        // Let the compositor remove the selection shade before the one-time capture.
        unsafe {
            DwmFlush();
        }
        Some(r)
    }
}
impl Drop for Picker {
    fn drop(&mut self) {
        unsafe {
            if GetCapture() == self.0 {
                ReleaseCapture();
            }
            DestroyWindow(self.0);
        }
    }
}
unsafe extern "system" fn pick(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_LBUTTONDOWN => {
            let p = cursor();
            DRAG.set(Some((p, p)));
            InvalidateRect(hwnd, null(), 0);
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE => {
            if let Some((a, prev)) = DRAG.get() {
                let now = cursor();
                if now != prev {
                    DRAG.set(Some((a, now)));
                    // Only the two moving edges change. The two strips also
                    // cover the previous outline when the drag crosses the anchor.
                    let R(x, y, _, _) = desktop();
                    let left = a.0.min(prev.0).min(now.0) - x;
                    let top = a.1.min(prev.1).min(now.1) - y;
                    let right = a.0.max(prev.0).max(now.0) - x;
                    let bottom = a.1.max(prev.1).max(now.1) - y;
                    if prev.0 != now.0 {
                        InvalidateRect(
                            hwnd,
                            &RECT {
                                left: prev.0.min(now.0) - x - 1,
                                right: prev.0.max(now.0) - x + 1,
                                top,
                                bottom,
                            },
                            0,
                        );
                    }
                    if prev.1 != now.1 {
                        InvalidateRect(
                            hwnd,
                            &RECT {
                                top: prev.1.min(now.1) - y - 1,
                                bottom: prev.1.max(now.1) - y + 1,
                                left,
                                right,
                            },
                            0,
                        );
                    }
                }
            }
        }
        WM_LBUTTONUP => {
            if let Some((a, _)) = DRAG.get() {
                DRAG.set(Some((a, cursor())));
                ReleaseCapture();
                PostMessageW(OWNER.get(), PICKED, 0, 0);
            }
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize => {
            PostMessageW(OWNER.get(), CANCEL, 0, 0);
        }
        WM_RBUTTONDOWN | WM_CLOSE | WM_CANCELMODE => {
            PostMessageW(OWNER.get(), CANCEL, 0, 0);
        }
        WM_ACTIVATE if w & 0xffff == WA_INACTIVE as usize => {
            PostMessageW(OWNER.get(), CANCEL, 0, 0);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let R(x, y, _, _) = desktop();
            FillRect(dc, &ps.rcPaint, GetStockObject(BLACK_BRUSH));
            if let Some((a, b)) = DRAG.get() {
                let R(left, top, width, height) = normalized(a, b);
                let rect = RECT {
                    left: left - x,
                    top: top - y,
                    right: left - x + width,
                    bottom: top - y + height,
                };
                FillRect(dc, &rect, GetStockObject(LTGRAY_BRUSH));
                FrameRect(dc, &rect, GetStockObject(WHITE_BRUSH));
            } else {
                let dpi = GetDpiForWindow(hwnd) as f32 / 96.;
                let mut c = Canvas::new(dc, dpi);
                for R(mx, my, mw, _) in displays() {
                    let cx = ((mx - x + mw / 2) as f32 / dpi) as i32;
                    let cy = ((my - y) as f32 / dpi) as i32 + 40;
                    let r = R(cx - 200, cy, 400, 46);
                    c.round(r, 14, 0xffffff);
                    c.text(
                        r,
                        "Drag to cover an area    ·    Esc to cancel",
                        Text::Action,
                        INK,
                        CENTER,
                    );
                }
            }
            EndPaint(hwnd, &ps);
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}

// A downscaled DIB is the only copy of the desktop. Blur it in place and keep
// only the frosted pixels for repaints. Solid and wallpaper never read the screen.
fn capture(R(x, y, w, h): R, level: usize, include_layers: bool) -> Option<Buffer> {
    let (dw, dh) = ((w + 7) / 8, (h + 7) / 8);
    let mut image = Buffer::new(dw, dh)?;
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return None;
        }
        SetStretchBltMode(image.dc, HALFTONE);
        SetBrushOrgEx(image.dc, 0, 0, null_mut());
        let ok = StretchBlt(
            image.dc,
            0,
            0,
            dw,
            dh,
            screen,
            x,
            y,
            w,
            h,
            if include_layers {
                SRCCOPY | CAPTUREBLT
            } else {
                SRCCOPY
            },
        );
        ReleaseDC(null_mut(), screen);
        if ok == 0 {
            return None;
        }
    }
    unsafe {
        GdiFlush();
    }
    blur::frost(image.pixels(), dw as usize, [2, 5, 10][level]);
    Some(image)
}
struct Surface {
    image: Option<Buffer>,
    scene: usize,
    hint: Option<String>,
}
impl Surface {
    unsafe fn show(&self, hwnd: HWND, dc: HDC) {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let (w, h) = (r.right, r.bottom);
        SetDCBrushColor(dc, 0x3a2518);
        FillRect(dc, &r, GetStockObject(DC_BRUSH));
        if self.scene == 0 {
            if let Some(img) = &self.image {
                SetStretchBltMode(dc, HALFTONE);
                SetBrushOrgEx(dc, 0, 0, null_mut());
                StretchBlt(dc, 0, 0, w, h, img.dc, 0, 0, img.w, img.h, SRCCOPY);
            }
        } else if self.scene == 2 {
            let mut path = [0u16; 1024];
            if SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                path.len() as u32,
                path.as_mut_ptr().cast(),
                0,
            ) != 0
                && path[0] != 0
            {
                Canvas::new(dc, 1.).wallpaper(&path, w, h);
            }
        }
        if let Some(hint) = &self.hint {
            let scale = GetDpiForWindow(hwnd) as f32 / 96.;
            let mut c = Canvas::new(dc, scale);
            let rect = R(
                (w as f32 / scale) as i32 / 2 - 182,
                (h as f32 / scale) as i32 - 85,
                364,
                42,
            );
            c.round(rect, 20, INK);
            c.text(rect, hint, Text::Label, 0xffffff, CENTER);
        }
    }
}
unsafe extern "system" fn paint(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    let surface = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Surface;
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT if !surface.is_null() => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            (*surface).show(hwnd, dc);
            EndPaint(hwnd, &ps);
        }
        WM_KEYDOWN if w == VK_ESCAPE as usize => {
            PostMessageW(OWNER.get(), RESTORE, 0, 0);
        }
        WM_CLOSE => {
            PostMessageW(OWNER.get(), WM_CLOSE, 0, 0);
        }
        WM_LBUTTONDBLCLK => {
            if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE == 0 {
                PostMessageW(OWNER.get(), RESTORE, 0, 0);
            }
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}

struct Layer {
    hwnd: HWND,
    // Address is stable for the window's lifetime. DestroyWindow runs before this box drops.
    surface: Box<Surface>,
    start: Instant,
    from: u8,
    alpha: u8,
    out: bool,
}
impl Layer {
    fn new(
        rect: R,
        scene: usize,
        o: &Options,
        full: bool,
        instant: bool,
        hint: Option<String>,
    ) -> Option<Self> {
        let mut surface = Box::new(Surface {
            image: if scene == 0 {
                capture(rect, o.strength, true)
            } else {
                None
            },
            scene,
            hint,
        });
        unsafe {
            let extra = if full {
                0
            } else {
                WS_EX_NOACTIVATE | if o.block_clicks { 0 } else { WS_EX_TRANSPARENT }
            };
            let hwnd = popup(PANEL, rect, extra);
            if hwnd.is_null() {
                return None;
            }
            SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                (&mut *surface as *mut Surface) as isize,
            );
            let alpha = if instant { 255 } else { 48 };
            if SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA) == 0 {
                DestroyWindow(hwnd);
                return None;
            }
            if !cfg!(test) {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            UpdateWindow(hwnd);
            Some(Self {
                hwnd,
                surface,
                start: Instant::now(),
                from: alpha,
                alpha,
                out: false,
            })
        }
    }
    fn direct(&mut self, out: bool) {
        if self.out != out {
            self.out = out;
            self.from = self.alpha;
            self.start = Instant::now();
        }
    }
    fn animate(&mut self, instant: bool) -> bool {
        let end = if self.out { 0 } else { 255 };
        let distance = self.from.abs_diff(end) as f32;
        let duration = 0.09 + distance * (0.05 / 255.);
        let t = if instant {
            1.
        } else {
            blur::fade(self.start.elapsed().as_secs_f32() / duration)
        };
        let alpha = (self.from as f32 * (1. - t) + end as f32 * t).round() as u8;
        if self.alpha != alpha {
            self.alpha = alpha;
            unsafe {
                SetLayeredWindowAttributes(self.hwnd, 0, alpha, LWA_ALPHA);
            }
        }
        alpha != end
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            DestroyWindow(self.hwnd);
        }
    }
}
#[derive(Default)]
pub struct Covers {
    areas: Vec<Layer>,
    screens: Vec<Layer>,
    timer: bool,
}
impl Covers {
    pub fn active_window(&self) -> Option<HWND> {
        self.screens.iter().find(|l| !l.out).map(|l| l.hwnd)
    }
    pub fn full(&self) -> bool {
        self.screens.iter().any(|l| !l.out)
    }
    pub fn count(&self) -> usize {
        self.areas.iter().filter(|l| !l.out).count()
    }
    pub fn add(&mut self, r: R, o: &Options) -> bool {
        if let Some(layer) = Layer::new(r, usize::from(o.solid_areas), o, false, no_motion(o), None)
        {
            self.areas.push(layer);
            self.schedule(o);
            return true;
        }
        false
    }
    pub fn undo(&mut self, all: bool, o: &Options) {
        for l in self.areas.iter_mut().rev().filter(|l| !l.out) {
            l.direct(true);
            if !all {
                break;
            }
        }
        self.schedule(o);
    }
    pub fn restore(&mut self, o: &Options) {
        for l in &mut self.screens {
            l.direct(true);
        }
        self.schedule(o);
    }
    pub fn cover(&mut self, o: &Options, panic: bool, busy: bool) -> bool {
        self.cover_on(o, panic, busy, displays())
    }
    fn cover_on(&mut self, o: &Options, panic: bool, busy: bool, displays: Vec<R>) -> bool {
        let scene = if panic { 1 } else { o.scene };
        let instant = panic || no_motion(o);
        let hint = if busy {
            Some("Press Esc or double-click to restore".into())
        } else {
            o.hint
                .then(|| format!("{}   to restore", o.keys[0].label()))
        };
        // Reverse an in-flight restore without taking a picture of the
        // fading cover itself. Reuse the original frosted pixels and HWND.
        if !panic
            && !self.screens.is_empty()
            && self.screens.len() == displays.len()
            && self
                .screens
                .iter()
                .all(|l| l.out && l.surface.scene == scene && l.surface.hint == hint)
        {
            for l in &mut self.screens {
                l.direct(false);
            }
            let hwnd = self.screens[0].hwnd;
            if !cfg!(test) {
                unsafe {
                    SetForegroundWindow(hwnd);
                    SetFocus(hwnd);
                }
            }
            self.schedule(o);
            return true;
        }
        let mut next = vec![];
        let mut ok = true;
        for rect in displays {
            if let Some(l) = Layer::new(rect, scene, o, true, instant, hint.clone()) {
                next.push(l);
            } else {
                ok = false;
            }
        }
        if let Some(first) = next.first() {
            if !cfg!(test) {
                unsafe {
                    SetForegroundWindow(first.hwnd);
                    SetFocus(first.hwnd);
                }
            }
            self.screens = next;
        }
        self.schedule(o);
        ok
    }
    pub fn switch(&mut self, o: &Options) {
        let scene = o.scene;
        for l in self.screens.iter_mut().filter(|l| !l.out) {
            if scene == 0 && l.surface.image.is_none() {
                let mut r = RECT::default();
                if unsafe { GetWindowRect(l.hwnd, &mut r) } != 0 {
                    l.surface.image = capture(
                        R(r.left, r.top, r.right - r.left, r.bottom - r.top),
                        o.strength,
                        false,
                    );
                }
            }
            l.surface.scene = scene;
            unsafe {
                InvalidateRect(l.hwnd, null(), 0);
            }
        }
    }
    fn schedule(&mut self, o: &Options) {
        if no_motion(o)
            || !self
                .areas
                .iter()
                .chain(&self.screens)
                .any(|l| l.alpha != 255 || l.out)
        {
            self.tick(true);
            return;
        }
        if !self.timer {
            self.timer = unsafe { SetTimer(OWNER.get(), TICK, 10, None) != 0 };
            if !self.timer {
                self.tick(true);
            }
        }
    }
    pub fn tick(&mut self, instant: bool) {
        let mut active = false;
        for layers in [&mut self.screens, &mut self.areas] {
            layers.retain_mut(|layer| {
                if layer.alpha == 255 && !layer.out {
                    return true;
                }
                active |= layer.animate(instant);
                layer.alpha > 0
            });
        }
        if !active && self.timer {
            unsafe {
                KillTimer(OWNER.get(), TICK);
            }
            self.timer = false;
        }
    }
}
fn no_motion(o: &Options) -> bool {
    if o.instant {
        return true;
    }
    let mut enabled = 1i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    enabled == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reverse_multi_monitor_drag() {
        let R(x, y, w, h) = normalized((30, 40), (-1930, -150));
        assert_eq!((x, y, w, h), (-1930, -150, 1960, 190));
    }

    #[test]
    #[ignore = "Uses hidden layered windows and a small in-memory desktop sample"]
    fn windows_overlay_lifecycle() {
        let _graphics = crate::draw::Graphics::start().unwrap();
        unsafe {
            let owner = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!owner.is_null() && register(owner));
            let mut o = Options::default();
            let r = R(0, 0, 256, 144);
            for (end, expected) in [((250, 142), None), ((0, 0), Some(r))] {
                let handle = popup(PICKER, r, 0);
                assert!(!handle.is_null());
                DRAG.set(Some(((256, 144), end)));
                assert_eq!(Picker(handle).finish(), expected);
                assert_eq!(IsWindow(handle), 0);
            }
            let mut c = Covers::default();
            assert!(c.add(r, &o));
            let image = c.areas[0].surface.image.as_ref().unwrap();
            assert_eq!((image.w, image.h), (32, 18));
            assert!(c.add(R(25, 20, 88, 60), &o));
            c.undo(false, &o);
            assert_eq!(c.count(), 1);
            c.tick(true);
            assert_eq!(c.areas.len(), 1);
            assert!(!c.timer);
            c.undo(true, &o);
            c.tick(true);
            assert!(c.areas.is_empty());
            let screens = vec![r, R(256, 20, 120, 120)];
            assert!(c.cover_on(&o, false, false, screens.clone()));
            assert_eq!(c.screens.len(), 2);
            if !no_motion(&o) {
                assert!(c.timer);
                c.screens[0].start -= std::time::Duration::from_millis(50);
                c.tick(false);
                let alpha = c.screens[0].alpha;
                assert!((49..255).contains(&alpha));
                let hwnd = c.screens[0].hwnd;
                for _ in 0..20 {
                    c.restore(&o);
                    assert!(!c.full());
                    assert!(c.cover_on(&o, false, false, screens.clone()));
                    assert_eq!(c.screens[0].hwnd, hwnd);
                    assert_eq!(c.screens[0].from, alpha);
                }
            }
            for layer in &mut c.screens {
                layer.start -= std::time::Duration::from_millis(160);
            }
            c.tick(false);
            assert!(c.screens.iter().all(|l| l.alpha == 255));
            assert!(!c.timer);
            assert!(c.cover_on(&o, true, true, screens));
            assert!(c
                .screens
                .iter()
                .all(|l| l.alpha == 255 && l.surface.image.is_none() && l.surface.scene == 1));
            assert!(!c.timer);
            c.switch(&o);
            assert!(c.screens.iter().all(|l| l.surface.image.is_some()));
            o.instant = true;
            c.restore(&o);
            assert!(c.screens.is_empty() && !c.timer);
            DestroyWindow(owner);
        }
    }
}
