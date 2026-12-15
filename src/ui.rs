use crate::{blur::blend, config::*, draw::*, landscape};
use std::collections::VecDeque;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

pub const WIDTH: i32 = 996;
pub const MIN_WIDTH: i32 = 810;
pub const HEIGHT: i32 = 606;
const X: i32 = 224;
const NAV: [(&str, &str); 9] = [
    ("Home", "\u{e80f}"),
    ("Privacy screens", "\u{e7f4}"),
    ("Cover areas", "\u{e7a8}"),
    ("Shortcuts", "\u{e765}"),
    ("AutoVeil", "\u{e823}"),
    ("Protection", "\u{ea18}"),
    ("Appearance", "\u{e790}"),
    ("Activity", "\u{e81c}"),
    ("General", "\u{e713}"),
];
pub const ALL: usize = 0;
pub const SELECT: usize = 1;
pub const UNDO: usize = 2;
pub const PANIC: usize = 3;
pub const SWITCH: usize = 4;
const KEYS: [usize; 5] = [SELECT, ALL, UNDO, PANIC, SWITCH];
const GLYPHS: [&str; 5] = ["\u{e7f4}", "\u{e7a8}", "\u{e7a7}", "\u{e72e}", "\u{e8ab}"];
const STRENGTHS: [&str; 3] = ["Soft", "Frosted", "Heavy"];

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Action {
    Page(usize),
    Run(usize),
    Clear,
    EditKeys,
    ScreenSettings,
    Scene(usize),
    Level(usize),
    Bind(usize),
    Auto,
    Delay(usize),
    Block,
    Guard,
    Verify,
    Theme(usize),
    Layout(usize),
    Instant,
    Tray,
    Hint,
    History,
    Forget,
    Quit,
    Solid,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub rect: R,
    pub action: Action,
    pub name: String,
    pub enabled: bool,
}

#[derive(Copy, Clone)]
struct Palette {
    paper: u32,
    rail: u32,
    ink: u32,
    muted: u32,
    line: u32,
    accent: u32,
    tint: u32,
    button: u32,
    on_button: u32,
    key: u32,
    key_text: u32,
}
pub fn high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            (&mut hc as *mut HIGHCONTRASTW).cast(),
            0,
        ) != 0
            && hc.dwFlags & HCF_HIGHCONTRASTON != 0
    }
}
fn palette(index: usize, hc: bool) -> Palette {
    if hc {
        let system = |id| unsafe { GetSysColor(id).swap_bytes() >> 8 };
        let (paper, ink) = (system(COLOR_WINDOW), system(COLOR_WINDOWTEXT));
        return Palette {
            paper,
            rail: paper,
            ink,
            muted: ink,
            line: ink,
            accent: ink,
            tint: paper,
            button: system(COLOR_HIGHLIGHT),
            on_button: system(COLOR_HIGHLIGHTTEXT),
            key: system(COLOR_BTNFACE),
            key_text: system(COLOR_BTNTEXT),
        };
    }
    if index == 5 {
        return Palette {
            paper: 0x16181c,
            rail: 0x121418,
            ink: 0xedf0f4,
            muted: 0xa0a8b7,
            line: 0x30343b,
            accent: 0xa5c7ff,
            tint: 0x252f40,
            button: 0xa5c7ff,
            on_button: 0x14253c,
            key: 0x26292f,
            key_text: 0xd3dcf0,
        };
    }
    let accent = [0x2058b0, 0x6943a6, 0x9c4063, 0x8a5620, 0x314455][index];
    let mix = |v| blend(0xffffff, accent, v);
    Palette {
        paper: 0xffffff,
        rail: mix(0.055),
        ink: 0x121a28,
        muted: 0x515d70,
        line: mix(0.18),
        accent,
        tint: mix(0.12),
        button: accent,
        on_button: 0xffffff,
        key: mix(0.06),
        key_text: 0x273850,
    }
}

#[derive(Default)]
pub struct Ui {
    pub page: usize,
    pub areas: usize,
    pub recording: Option<usize>,
    pub failed: [bool; 5],
    pub hover: Option<Action>,
    pub focus: Option<Action>,
    pub hits: Vec<Target>,
    pub events: VecDeque<(String, String)>,
    pub note: String,
    pub contrast: bool,
    sample: Option<(usize, usize, bool, Vec<u32>)>,
}

impl Ui {
    pub fn hit(&self, x: i32, y: i32) -> Option<Action> {
        self.hits
            .iter()
            .find(|t| t.enabled && t.rect.contains(x, y))
            .map(|t| t.action)
    }
    pub fn step(&mut self, reverse: bool) {
        let mut choices = self
            .hits
            .iter()
            .filter(|t| t.enabled)
            .map(|t| t.action)
            .collect::<Vec<_>>();
        if reverse {
            choices.reverse();
        }
        self.focus = choices
            .iter()
            .position(|k| Some(*k) == self.focus)
            .and_then(|i| choices.get(i + 1))
            .or(choices.first())
            .copied();
    }
    pub fn release_preview(&mut self) {
        self.sample = None;
    }
    pub fn paint(&mut self, c: &mut Canvas, options: &Options, width: i32) {
        self.hits.clear();
        let mut view = View {
            p: palette(options.theme, self.contrast),
            ui: self,
            c,
            o: options,
            w: width - X - 28,
        };
        view.show();
    }
}
struct View<'a> {
    ui: &'a mut Ui,
    c: &'a mut Canvas,
    p: Palette,
    o: &'a Options,
    w: i32,
}
impl View<'_> {
    fn label(&mut self, r: R, text: &str) {
        self.c.text(r, text, 15, BOLD, self.p.ink, LEFT);
    }
    fn sub(&mut self, r: R, text: &str) {
        self.c.text(r, text, 14, NORMAL, self.p.muted, LEFT);
    }
    fn glyph(&mut self, r: R, text: &str, col: u32) {
        self.c.text(r, text, 17, ICON, col, CENTER);
    }
    fn line(&self, y: i32) {
        self.c.fill(R(X, y, self.w, 1), self.p.line);
    }
    fn target(&mut self, r: R, act: Action, name: String, enabled: bool) -> bool {
        self.ui.hits.push(Target {
            rect: r,
            action: act,
            name,
            enabled,
        });
        if enabled && self.ui.focus == Some(act) {
            self.c.outline(r.inset(-2), 7, self.p.accent, 1.5);
        }
        enabled && self.ui.hover == Some(act)
    }
    fn button(&mut self, r: R, title: &str, act: Action, primary: bool) {
        let enabled = match act {
            Action::Clear => self.ui.areas > 0,
            Action::Forget => !self.ui.events.is_empty(),
            _ => true,
        };
        let name = match act {
            Action::Bind(i) => format!("Change {} shortcut, {title}", SHORTCUTS[i]),
            Action::Scene(_)
            | Action::Level(_)
            | Action::Theme(_)
            | Action::Layout(_)
            | Action::Delay(_)
                if primary =>
            {
                format!("{title}, selected")
            }
            _ => title.to_string(),
        };
        let hover = self.target(r, act, name, enabled);
        let bg = if primary {
            if hover {
                blend(self.p.button, self.p.on_button, 0.08)
            } else {
                self.p.button
            }
        } else if hover {
            self.p.tint
        } else {
            self.p.key
        };
        let fg = if primary {
            self.p.on_button
        } else if !enabled {
            self.p.muted
        } else {
            self.p.key_text
        };
        self.c.round(r, 6, bg);
        if self.ui.contrast {
            self.c.outline(r, 6, self.p.line, 1.);
        }
        self.c.text(r, title, 14, BOLD, fg, CENTER);
    }
    fn row(&mut self, y: i32, title: &str, desc: &str) {
        self.label(R(X, y, self.w - 164, 25), title);
        self.sub(R(X, y + 27, self.w - 154, 22), desc);
    }
    fn toggle(&mut self, y: i32, title: &str, desc: &str, on: bool, act: Action) {
        let state = if on { "On" } else { "Off" };
        let hover = self.target(
            R(X, y - 7, self.w, 64),
            act,
            format!("{title}, {state}. {desc}"),
            true,
        );
        if hover {
            self.c.round(
                R(X, y - 7, self.w, 64),
                6,
                blend(self.p.paper, self.p.tint, 0.6),
            );
        }
        self.row(y, title, desc);
        self.toggle_icon(X + self.w - 46, y + 13, on);
    }
    fn toggle_icon(&mut self, x: i32, y: i32, on: bool) {
        let p = self.p;
        self.c.text(
            R(x - 45, y - 1, 36, 24),
            if on { "On" } else { "Off" },
            13,
            NORMAL,
            p.muted,
            RIGHT,
        );
        self.c
            .round(R(x, y, 42, 22), 11, if on { p.button } else { p.key });
        self.c
            .outline(R(x, y, 42, 22), 11, if on { p.button } else { p.muted }, 1.);
        self.c.round(
            R(x + 4 + 20 * i32::from(on), y + 4, 14, 14),
            7,
            if on { p.on_button } else { p.key_text },
        );
    }
    fn choices(&mut self, y: i32, items: &[&str], index: usize, act: fn(usize) -> Action) {
        let w = (self.w + 8) / items.len() as i32;
        for (i, text) in items.iter().enumerate() {
            self.button(R(X + i as i32 * w, y, w - 8, 40), text, act(i), i == index);
        }
    }
    fn shortcut(&self, i: usize) -> String {
        let s = self.o.keys[i].label();
        if self.ui.failed[i] {
            format!("Busy · {s}")
        } else {
            s
        }
    }
    fn preview(&mut self, r: R, mode: usize) {
        let level = self.o.strength;
        let tall = r.2 < r.3 * 2;
        if !matches!(&self.ui.sample,Some((l,m,t,_)) if *l==level && *m==mode && *t==tall) {
            self.ui.sample = Some((level, mode, tall, landscape::render(level, mode, tall)));
        }
        let pixels = &self.ui.sample.as_ref().unwrap().3;
        self.c.image(r, pixels, landscape::width(tall) as i32);
        if mode == 2 {
            return;
        }
        let R(x, y, w, h) = r;
        let [l, a, t, b] = landscape::frame(w, h, tall);
        for (cx, cy, sx, sy) in [(l, t, 1, 1), (a, t, -1, 1), (l, b, 1, -1), (a, b, -1, -1)] {
            self.c
                .fill(R(x + cx + (12 * sx).min(0), y + cy, 14, 2), 0xffffff);
            self.c
                .fill(R(x + cx, y + cy + (12 * sy).min(0), 2, 14), 0xffffff);
        }
    }
    fn quick(&mut self, r: R, id: usize, title: &str) {
        let p = self.p;
        let text = self.shortcut(id);
        let enabled = id != UNDO || self.ui.areas > 0;
        let hover = self.target(r, Action::Run(id), format!("{title}, {text}"), enabled);
        if hover {
            self.c.round(r, 6, blend(p.paper, p.tint, 0.74));
        }
        let R(x, y, w, h) = r;
        let kw = if self.ui.failed[id] {
            180
        } else if self.o.keys[id].mods.count_ones() > 2 {
            143
        } else {
            108
        };
        let key = R(x + w - kw - 6, y + (h - 26) / 2, kw, 26);
        let fg = if enabled { p.ink } else { p.muted };
        self.glyph(
            R(x + 2, y, 30, h),
            GLYPHS[id],
            if id == SELECT { p.accent } else { p.muted },
        );
        self.c.text(
            R(x + 38, y, key.0 - x - 41, h),
            title,
            14,
            if id == SELECT { BOLD } else { NORMAL },
            fg,
            LEFT,
        );
        self.c.round(key, 5, if enabled { p.key } else { p.paper });
        self.c.outline(
            key,
            5,
            if self.ui.contrast {
                p.line
            } else {
                blend(p.key, p.muted, 0.24)
            },
            1.,
        );
        self.c.text(
            key,
            &text,
            13,
            BOLD,
            if enabled { p.key_text } else { p.muted },
            CENTER,
        );
    }
    fn home(&mut self) {
        let w = self.w;
        let p = self.p;
        let split = self.o.layout == 2 && w >= 670;
        let panel = if split { (w * 57 / 100).max(393) } else { w };
        let preview = if split {
            Some(R(X + panel + 32, 106, w - panel - 32, 281))
        } else if self.o.layout != 0 {
            Some(R(X, 342, w, 96))
        } else {
            None
        };
        let h = if split || preview.is_none() { 56 } else { 46 };
        self.c.text(
            R(X - 2, 71, panel, 34),
            "Quick actions",
            20,
            BOLD,
            p.ink,
            LEFT,
        );
        let names = [
            match self.o.scene {
                1 => "Hide all screens",
                2 => "Show wallpaper",
                _ => "Blur all screens",
            },
            if self.o.solid_areas {
                "Cover an area"
            } else {
                "Blur an area"
            },
            "Remove last area",
            "Panic cover",
            "Switch screen style",
        ];
        for (j, id) in KEYS.iter().enumerate() {
            let y = 108 + j as i32 * h;
            self.quick(R(X, y, panel, h - 4), *id, names[*id]);
            if j < 4 {
                self.c.fill(R(X + 5, y + h - 2, panel - 12, 1), p.line);
            }
        }
        if let Some(r) = preview {
            self.preview(r, usize::from(self.o.solid_areas));
            if split {
                self.c
                    .text(R(r.0, 74, r.2, 28), "Area preview", 14, BOLD, p.muted, LEFT);
                self.c.text(
                    R(r.0, 74, r.2, 28),
                    if self.o.solid_areas {
                        "Solid"
                    } else {
                        STRENGTHS[self.o.strength]
                    },
                    13,
                    NORMAL,
                    p.muted,
                    RIGHT,
                );
            } else {
                self.c.round(R(r.0 + 12, r.1 + 12, 110, 25), 5, 0x1b2535);
                self.c.text(
                    R(r.0 + 12, r.1 + 12, 110, 25),
                    "Area preview",
                    13,
                    BOLD,
                    0xffffff,
                    CENTER,
                );
            }
        }
        if split || preview.is_none() {
            let tip = if self.ui.areas == 0 {
                "Drag a rectangle to cover it. Esc cancels the selection."
            } else {
                "Areas stay in place until you remove them."
            };
            self.sub(R(X, 402, w, 26), tip);
        }
        self.line(454);
        let delay = MINUTES[self.o.delay];
        self.toggle(
            474,
            "AutoVeil",
            &format!("Cover all screens after {delay} min of inactivity."),
            self.o.auto,
            Action::Auto,
        );
        self.line(544);
        if self.ui.note.is_empty() && !self.ui.failed.contains(&true) {
            self.c.text(
                R(X, 554, w, 34),
                &format!("Screen style   ·   {}", MODES[self.o.scene]),
                13,
                NORMAL,
                p.muted,
                LEFT,
            );
        }
        self.button(
            R(X + w - 152, 554, 152, 34),
            "Edit shortcuts",
            Action::EditKeys,
            false,
        );
    }
    fn show(&mut self) {
        let w = self.w;
        let p = self.p;
        self.c.fill(R(0, 0, X + w + 29, HEIGHT + 1), p.paper);
        self.c.fill(R(0, 0, 196, HEIGHT + 1), p.rail);
        self.c.fill(R(195, 0, 1, HEIGHT + 1), p.line);
        for j in 0..3 {
            self.c.round(
                R(24 + j * 8, 19 + j * 2, 6, 24 - j * 4),
                3,
                blend(p.accent, p.rail, j as f32 * 0.16),
            );
        }
        self.c
            .text(R(54, 10, 125, 40), "Drape", 21, BOLD, p.ink, LEFT);
        for (i, (name, glyph)) in NAV.iter().enumerate() {
            let y = 73 + i as i32 * 45 + if i >= 4 { 18 } else { 0 };
            let r = R(12, y, 171, 40);
            let current = i == self.ui.page;
            let hover = self.target(
                r,
                Action::Page(i),
                if current {
                    format!("{name}, current page")
                } else {
                    name.to_string()
                },
                true,
            );
            if current || hover {
                self.c.round(
                    r,
                    6,
                    if current {
                        p.tint
                    } else {
                        blend(p.rail, p.tint, 0.55)
                    },
                );
                if current {
                    self.c.round(R(12, y + 11, 3, 18), 2, p.accent);
                }
            }
            self.glyph(
                R(19, y, 30, 40),
                glyph,
                if current { p.accent } else { p.muted },
            );
            self.c.text(
                R(55, y, 127, 40),
                name,
                14,
                if current { BOLD } else { NORMAL },
                if current { p.accent } else { p.ink },
                LEFT,
            );
        }
        self.c.fill(R(23, 259, 148, 1), p.line);
        self.c
            .text(R(21, 548, 156, 21), "N3moStudio", 13, BOLD, p.muted, LEFT);
        self.c.text(
            R(21, 569, 156, 20),
            concat!("Drape  ", env!("CARGO_PKG_VERSION")),
            12,
            NORMAL,
            p.muted,
            LEFT,
        );
        self.c.text(
            R(X - 2, 9, 340, 42),
            NAV[self.ui.page].0,
            21,
            BOLD,
            p.ink,
            LEFT,
        );
        let status = match self.ui.areas {
            0 => "Screen visible".to_string(),
            1 => "1 area covered".to_string(),
            n => format!("{n} areas covered"),
        };
        self.c.text(
            R(X + w - 243, 13, 244, 34),
            &status,
            13,
            NORMAL,
            p.muted,
            RIGHT,
        );
        self.c.fill(R(196, 59, w + 56, 1), p.line);
        let o = self.o;
        match self.ui.page {
            0 => self.home(),
            1 => {
                self.sub(
                    R(X, 72, w, 28),
                    "Choose what appears on every display when you use the screen shortcut.",
                );
                self.choices(122, &MODES, o.scene, Action::Scene);
                self.preview(R(X, 181, w, 169), o.scene);
                self.label(R(X, 370, w, 28), "Blur strength");
                self.choices(
                    408,
                    &["Soft", "Frosted", "Heavy"],
                    o.strength,
                    Action::Level,
                );
                self.sub(
                    R(X, 464, w, 28),
                    "New covers use this strength. Solid hides every detail.",
                );
                self.quick(R(X, 509, w, 48), ALL, "Cover all screens");
            }
            2 => {
                self.sub(
                    R(X, 72, w, 28),
                    "Press the area shortcut, then drag over anything you want to hide.",
                );
                self.quick(R(X, 110, w, 52), SELECT, "Draw an area");
                self.quick(R(X, 166, w, 52), UNDO, "Remove last area");
                self.row(
                    240,
                    "Active areas",
                    &format!(
                        "{} in place. Each stays put until you remove it.",
                        self.ui.areas
                    ),
                );
                self.button(
                    R(X + w - 146, 243, 146, 42),
                    "Clear all",
                    Action::Clear,
                    false,
                );
                self.line(312);
                self.toggle(
                    338,
                    "Solid areas",
                    "Use a solid color for new selections.",
                    o.solid_areas,
                    Action::Solid,
                );
                self.toggle(
                    420,
                    "Block clicks",
                    "Keep clicks from passing through new covers.",
                    o.block_clicks,
                    Action::Block,
                );
                self.sub(
                    R(X, 510, w, 28),
                    "Esc or right-click cancels a selection. Existing areas stay in place.",
                );
            }
            3 => {
                self.sub(
                    R(X, 72, w, 28),
                    "Select a shortcut and press Ctrl or Alt with a letter or number. Esc cancels.",
                );
                for (i, name) in SHORTCUTS.iter().enumerate() {
                    let y = 121 + i as i32 * 80;
                    self.label(R(X, y, 320, 46), name);
                    let active = self.ui.recording == Some(i);
                    let text = self.shortcut(i);
                    self.button(
                        R(X + w - 222, y, 222, 46),
                        if active { "Press new keys…" } else { &text },
                        Action::Bind(i),
                        active,
                    );
                    self.line(y + 62);
                }
                self.sub(
                    R(X, 522, w, 30),
                    "If a shortcut is busy, choose a different combination.",
                );
            }
            4 => {
                self.toggle(
                    107,
                    "AutoVeil",
                    "Cover all displays when you step away.",
                    o.auto,
                    Action::Auto,
                );
                self.line(177);
                self.label(R(X, 206, w, 27), "Idle time");
                self.choices(
                    249,
                    &["1 min", "3 min", "5 min", "10 min", "15 min"],
                    o.delay,
                    Action::Delay,
                );
                let restore = if self.ui.failed[ALL] {
                    "Press Esc or double-click a cover to restore your screens.".into()
                } else {
                    format!("Press {} to restore your screens.", self.shortcut(ALL))
                };
                self.sub(R(X, 312, w, 27), &restore);
                self.button(
                    R(X, 380, 200, 43),
                    "Privacy screens",
                    Action::ScreenSettings,
                    false,
                );
            }
            5 => {
                self.toggle(
                    97,
                    "Block clicks in areas",
                    "Applies to new areas. Full screens always block clicks.",
                    o.block_clicks,
                    Action::Block,
                );
                self.toggle(
                    183,
                    "Limit task switching",
                    "Filter Alt + Tab and Win + Tab while covered.",
                    o.guard_tabs,
                    Action::Guard,
                );
                self.toggle(
                    269,
                    "Verify before quitting",
                    "Ask Windows Hello before quitting or turning this off.",
                    o.verify_exit,
                    Action::Verify,
                );
                self.toggle(
                    355,
                    "Show restore shortcut",
                    "Display a small reminder on full-screen covers.",
                    o.hint,
                    Action::Hint,
                );
                self.line(438);
                self.label(R(X, 454, w, 30), "For visual privacy only");
                self.sub(
                    R(X, 490, w, 28),
                    "Apps, recordings and system previews may still show content.",
                );
                self.sub(
                    R(X, 520, w, 28),
                    "Press Win + L to lock your Windows session when you step away.",
                );
            }
            6 => {
                self.label(R(X, 90, w, 28), "Theme");
                self.choices(130, &THEMES, o.theme, Action::Theme);
                self.label(R(X, 211, w, 28), "Home layout");
                self.choices(
                    254,
                    &["Compact", "Panorama", "Minimal"],
                    o.layout,
                    Action::Layout,
                );
                self.toggle(
                    342,
                    "Reduce motion",
                    "Show and remove covers without a fade.",
                    o.instant,
                    Action::Instant,
                );
                self.line(423);
                self.row(
                    453,
                    "Blur strength",
                    "Change how much detail shows through frosted areas.",
                );
                self.button(
                    R(X + w - 151, 457, 151, 41),
                    "Adjust blur",
                    Action::ScreenSettings,
                    false,
                );
            }
            7 => {
                self.toggle(
                    94,
                    "Session activity",
                    "Keep the last eight actions in memory until you quit.",
                    o.history,
                    Action::History,
                );
                self.line(163);
                if self.ui.events.is_empty() {
                    self.sub(R(X, 186, w, 30), "No recent actions.");
                }
                for (i, (time, event)) in self.ui.events.iter().enumerate() {
                    let y = 175 + i as i32 * 40;
                    self.c
                        .text(R(X, y, 115, 33), time, 14, NORMAL, self.p.muted, LEFT);
                    self.c.text(
                        R(X + 119, y, w - 120, 33),
                        event,
                        15,
                        NORMAL,
                        self.p.ink,
                        LEFT,
                    );
                }
                self.button(R(X, 511, 170, 42), "Clear activity", Action::Forget, false);
            }
            _ => {
                self.toggle(
                    99,
                    "Close to tray",
                    "Keep shortcuts active after closing this window.",
                    o.to_tray,
                    Action::Tray,
                );
                self.line(180);
                self.label(R(X, 212, w, 31), "Drape by N3moStudio");
                self.sub(
                    R(X, 253, w, 27),
                    "Built in Rust for Windows. Settings stay on this device.",
                );
                self.sub(
                    R(X, 287, w, 27),
                    "Original ScreenVeil concept and application © 2026 SalmaGz.",
                );
                self.sub(R(X, 321, w, 27), "Drape is an independent implementation.");
                self.line(392);
                self.row(
                    425,
                    "Quit Drape",
                    "Remove all covers and unregister shortcuts.",
                );
                self.button(R(X + w - 139, 430, 139, 40), "Quit", Action::Quit, false);
            }
        }
        if !self.ui.note.is_empty() || self.ui.failed.contains(&true) {
            let note = if self.ui.note.is_empty() {
                "A shortcut is busy. Open Shortcuts to replace it."
            } else {
                &self.ui.note
            };
            let (w, y) = if self.ui.page == 0 {
                (w - 164, 554)
            } else {
                (w, 559)
            };
            self.c.round(R(X, y, w, 34), 7, self.p.tint);
            self.c.text(
                R(X + 6, y, w - 12, 34),
                note,
                13,
                BOLD,
                self.p.accent,
                CENTER,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(rgb: u32) -> f32 {
        let channel = |n: u32| {
            let c = (n & 255) as f32 / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(rgb >> 16) + 0.7152 * channel(rgb >> 8) + 0.0722 * channel(rgb)
    }
    #[test]
    fn night_text_contrast() {
        let p = palette(5, false);
        for (fg, bg) in [
            (p.ink, p.paper),
            (p.muted, p.paper),
            (p.key_text, p.key),
            (p.muted, p.rail),
            (p.accent, p.tint),
            (p.on_button, p.button),
            (p.ink, p.tint),
        ] {
            let (a, b) = (luminance(fg), luminance(bg));
            assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
        }
    }
}
