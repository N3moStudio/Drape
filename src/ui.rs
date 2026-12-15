use crate::{blur::blend, config::*, draw::*, landscape};
use std::collections::VecDeque;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

pub const WIDTH: i32 = 652;
pub const MIN_WIDTH: i32 = 592;
pub const HEIGHT: i32 = 606;
const X: i32 = 24;
pub const SETTINGS: usize = 9;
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
            paper: 0x111216,
            rail: 0x1b1d23,
            ink: 0xedf0f4,
            muted: 0xabb2c1,
            line: 0x292c34,
            accent: 0xaebeff,
            tint: 0x232939,
            button: 0xaebeff,
            on_button: 0x14253c,
            key: 0x212329,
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
    banner: Option<(bool, Vec<u32>)>,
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
        self.banner = None;
    }
    pub fn paint(&mut self, c: &mut Canvas, options: &Options, width: i32) {
        self.hits.clear();
        let mut view = View {
            p: palette(options.theme, self.contrast),
            ui: self,
            c,
            o: options,
            w: width - X - X,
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
        self.c.text(r, text, Text::Label, self.p.ink, LEFT);
    }
    fn sub(&mut self, r: R, text: &str) {
        self.c.text(r, text, Text::Body, self.p.muted, LEFT);
    }
    fn glyph(&mut self, r: R, text: &str, col: u32) {
        self.c.text(r, text, Text::Icon, col, CENTER);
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
        self.c.text(r, title, Text::Control, fg, CENTER);
    }
    fn row(&mut self, y: i32, title: &str, desc: &str) {
        self.label(R(X, y, self.w - 164, 25), title);
        self.sub(R(X, y + 27, self.w - 154, 24), desc);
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
            Text::Body,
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
    fn cap_width(key: &str) -> i32 {
        match key {
            "Shift" => 53,
            "Ctrl" => 45,
            "Alt" => 37,
            _ => 28,
        }
    }
    fn keycaps(&mut self, end: i32, cy: i32, id: usize, banner: bool, enabled: bool) {
        let p = self.p;
        let (bg, ink, edge) = if banner && !self.ui.contrast {
            (0x323752, 0xf2f4ff, 0x515875)
        } else {
            (
                p.key,
                if enabled { p.key_text } else { p.muted },
                if self.ui.contrast {
                    p.line
                } else {
                    blend(p.key, p.muted, 0.16)
                },
            )
        };
        let label = self.o.keys[id].label();
        let mut right = end;
        for part in label.split(" + ").collect::<Vec<_>>().into_iter().rev() {
            let w = Self::cap_width(part);
            let cap = R(right - w, cy - 13, w, 26);
            self.c.round(cap, 5, bg);
            self.c.outline(cap, 5, edge, 1.);
            self.c.text(cap, part, Text::Key, ink, CENTER);
            right -= w + 5;
        }
        if self.ui.failed[id] {
            self.c.text(
                R(right - 50, cy - 13, 48, 26),
                "Busy",
                Text::Control,
                ink,
                RIGHT,
            );
        }
    }
    fn quick(&mut self, r: R, id: usize, title: &str) {
        let p = self.p;
        let enabled = id != UNDO || self.ui.areas > 0;
        let hover = self.target(
            r,
            Action::Run(id),
            format!("{title}, {}", self.shortcut(id)),
            enabled,
        );
        if hover {
            self.c.round(r, 8, p.tint);
        }
        let R(x, y, w, h) = r;
        self.glyph(
            R(x + 7, y, 31, h),
            GLYPHS[id],
            if enabled { p.key_text } else { p.muted },
        );
        self.c.text(
            R(x + 48, y, w - 298, h),
            title,
            Text::Action,
            if enabled { p.ink } else { p.muted },
            LEFT,
        );
        self.keycaps(x + w - 11, y + h / 2, id, false, enabled);
    }
    fn top_action(&mut self, r: R, glyph: &str, title: &str, a: Action) {
        let p = self.p;
        let hover = self.target(r, a, title.into(), true);
        if hover {
            self.c.round(r, 7, p.tint);
        }
        let R(x, y, w, h) = r;
        self.glyph(R(x + 3, y, 27, h), glyph, p.key_text);
        self.c.text(
            R(x + 33, y, w - 33, h),
            title,
            Text::Control,
            p.key_text,
            LEFT,
        );
    }
    fn banner(&mut self, title: &str) {
        let p = self.p;
        let w = self.w;
        let r = R(X, 78, w, 149);
        let hover = self.target(
            r,
            Action::Run(SELECT),
            format!("{title}, {}", self.shortcut(SELECT)),
            true,
        );
        let (ink, sub) = if self.ui.contrast {
            self.c.round(r, 8, p.paper);
            self.c.outline(r, 8, p.ink, 1.);
            (p.ink, p.muted)
        } else {
            if self.o.layout == 1 {
                // A panorama is an alternative to the illustrated fabric.
                self.preview(r, usize::from(self.o.solid_areas));
                self.c.round(R(X + 8, 86, 270, 133), 7, 0x191d35);
            } else {
                if self
                    .ui
                    .banner
                    .as_ref()
                    .is_none_or(|(solid, _)| *solid != self.o.solid_areas)
                {
                    self.ui.banner =
                        Some((self.o.solid_areas, landscape::drape(self.o.solid_areas)));
                }
                let img = &self.ui.banner.as_ref().unwrap().1;
                self.c.image(r, img, landscape::BANNER as i32);
                let (l, t, right, b) = (X + 537 * w / 896, 109, X + 789 * w / 896, 196);
                self.c.outline(R(l, t, right - l, b - t), 1, 0xced9ff, 1.);
                for (x, y) in [(l, t), (right, t), (l, b), (right, b)] {
                    self.c.round(R(x - 3, y - 3, 6, 6), 2, 0xffffff);
                }
                self.c.polygon(
                    right - 6,
                    b - 8,
                    &[(-2, -3), (19, 11), (9, 12), (4, 22)],
                    0x292c47,
                );
                self.c.polygon(
                    right - 6,
                    b - 8,
                    &[(0, 0), (15, 10), (8, 11), (5, 18)],
                    0xffffff,
                );
            }
            (0xffffff, 0xd2daf2)
        };
        if hover {
            self.c.outline(r.inset(1), 8, ink, 1.);
        }
        self.c
            .text(R(X + 21, 91, 267, 42), title, Text::Hero, ink, LEFT);
        self.c.text(
            R(X + 23, 132, 264, 24),
            "Drag to hide part of your screen.",
            Text::Body,
            sub,
            LEFT,
        );
        let width = self.o.keys[SELECT]
            .label()
            .split(" + ")
            .map(|s| Self::cap_width(s) + 5)
            .sum::<i32>()
            - 5;
        self.keycaps(
            X + 25 + width + if self.ui.failed[SELECT] { 54 } else { 0 },
            186,
            SELECT,
            true,
            true,
        );
    }
    fn home(&mut self) {
        let p = self.p;
        let w = self.w;
        for (i, color) in [
            p.accent,
            blend(p.accent, p.paper, 0.22),
            blend(p.accent, p.paper, 0.44),
        ]
        .into_iter()
        .enumerate()
        {
            self.c.polygon(
                X + 2 + i as i32 * 8,
                27,
                &[(0, 4), (7, 0), (7, 21), (0, 25)],
                color,
            );
        }
        self.c
            .text(R(X + 35, 17, 93, 43), "Drape", Text::Title, p.ink, LEFT);
        let status = match self.ui.areas {
            0 => "Screen visible".into(),
            1 => "1 area covered".into(),
            n => format!("{n} areas covered"),
        };
        self.c.fill(R(X + 126, 30, 1, 19), p.line);
        self.c.text(
            R(X + 140, 22, w - 261, 35),
            &status,
            Text::Body,
            p.muted,
            LEFT,
        );
        self.top_action(
            R(X + w - 108, 21, 108, 37),
            "\u{e713}",
            "Settings",
            Action::Page(SETTINGS),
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
        if self.o.layout == 0 {
            self.line(76);
            for (i, id) in KEYS.into_iter().enumerate() {
                let y = 85 + i as i32 * 77;
                self.quick(R(X, y, w, 71), id, names[id]);
                if i < 4 {
                    self.c.fill(R(X + 48, y + 74, w - 60, 1), p.line);
                }
            }
        } else {
            self.banner(names[SELECT]);
            for (i, id) in [ALL, UNDO, PANIC, SWITCH].into_iter().enumerate() {
                let y = 239 + i as i32 * 57;
                self.quick(R(X, y, w, 55), id, names[id]);
                if i < 3 {
                    self.c.fill(R(X + 48, y + 56, w - 59, 1), p.line);
                }
            }
        }
        let r = R(X, 477, w, 62);
        let delay = MINUTES[self.o.delay];
        let active = if self.o.auto { "on" } else { "off" };
        let hover = self.target(
            r,
            Action::Auto,
            format!("AutoVeil {active} after {delay} minutes of inactivity"),
            true,
        );
        self.c.round(r, 9, if hover { p.tint } else { p.rail });
        self.glyph(R(X + 7, 477, 31, 62), NAV[4].1, p.accent);
        self.c.text(
            R(X + 48, 484, w - 175, 23),
            "AutoVeil",
            Text::Label,
            p.ink,
            LEFT,
        );
        self.c.text(
            R(X + 48, 505, w - 170, 23),
            &format!("Cover all screens after {delay} min of inactivity"),
            Text::Body,
            p.muted,
            LEFT,
        );
        self.toggle_icon(X + w - 56, 495, self.o.auto);
        self.top_action(
            R(X + w - 154, 552, 154, 37),
            NAV[3].1,
            "Edit shortcuts",
            Action::EditKeys,
        );
        if self.ui.note.is_empty() && !self.ui.failed.contains(&true) {
            let value_width = [39, 47, 85][self.o.scene];
            let r = R(X, 552, 126 + value_width, 37);
            let style = format!("Screen style  ·  {}", MODES[self.o.scene]);
            let hover = self.target(r, Action::ScreenSettings, style.clone(), true);
            if hover {
                self.c.round(r, 7, p.tint);
            }
            self.c.text(
                R(X + 8, 552, 93, 37),
                "Screen style",
                Text::Body,
                p.muted,
                LEFT,
            );
            self.c.text(
                R(X + 102, 552, value_width, 37),
                MODES[self.o.scene],
                Text::Control,
                p.key_text,
                LEFT,
            );
            self.c.text(
                R(X + 102 + value_width, 552, 20, 37),
                "\u{e76c}",
                Text::Chevron,
                p.muted,
                CENTER,
            );
        }
    }
    fn settings(&mut self) {
        let w = self.w;
        let p = self.p;
        let hints = [
            "",
            "Style and blur strength",
            "Solid areas, click blocking and removal",
            "Change the five global shortcuts",
            "Choose when to cover idle screens",
            "Windows Hello and task switching",
            "Theme, layout and motion",
            "Recent actions on this device",
            "Tray behavior, credits and Quit",
        ];
        for (i, &(name, icon)) in NAV.iter().enumerate().skip(1) {
            let y = 72 + (i as i32 - 1) * 60;
            let r = R(X, y, w, 57);
            let hover = self.target(r, Action::Page(i), format!("{name}. {}", hints[i]), true);
            self.c.round(r, 8, if hover { p.tint } else { p.rail });
            self.glyph(R(X + 8, y, 36, 57), icon, p.accent);
            self.c.text(
                R(X + 52, y + 6, w - 104, 23),
                name,
                Text::Label,
                p.ink,
                LEFT,
            );
            self.c.text(
                R(X + 52, y + 27, w - 104, 22),
                hints[i],
                Text::Body,
                p.muted,
                LEFT,
            );
            self.c.text(
                R(X + w - 40, y, 30, 57),
                "\u{e76c}",
                Text::Chevron,
                p.muted,
                CENTER,
            );
        }
    }
    fn show(&mut self) {
        let p = self.p;
        let w = self.w;
        self.c.fill(R(0, 0, X + w + X + 1, HEIGHT + 1), p.paper);
        if self.ui.page != 0 {
            let index = self.ui.page == SETTINGS;
            let (back, title) = if index {
                (0, "Settings")
            } else {
                (SETTINGS, NAV[self.ui.page].0)
            };
            let label = if index {
                "Back to Home"
            } else {
                "Back to Settings"
            };
            let r = R(X, 15, 38, 38);
            if self.target(r, Action::Page(back), label.into(), true) {
                self.c.round(r, 7, p.tint);
            }
            self.glyph(r, "\u{e72b}", p.ink);
            self.c
                .text(R(X + 50, 10, w - 162, 46), title, Text::Title, p.ink, LEFT);
            if !index {
                self.top_action(R(X + w - 92, 15, 92, 38), NAV[0].1, "Home", Action::Page(0));
            }
            self.line(64);
        }
        let o = self.o;
        match self.ui.page {
            0 => self.home(),
            SETTINGS => self.settings(),
            1 => {
                self.sub(
                    R(X, 72, w, 28),
                    "Choose what to show when you cover all your screens.",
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
                    "Drag a rectangle over anything you want to hide.",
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
                    "Select a row, then press Ctrl or Alt with a letter or number.",
                );
                for (i, name) in SHORTCUTS.iter().enumerate() {
                    let y = 121 + i as i32 * 80;
                    let active = self.ui.recording == Some(i);
                    let r = R(X, y - 4, w, 54);
                    let chord = self.shortcut(i);
                    let label = if active { "Press new keys…" } else { &chord };
                    let hover = self.target(
                        r,
                        Action::Bind(i),
                        format!("Change {name} shortcut, {label}"),
                        true,
                    );
                    if hover || active {
                        self.c.round(r, 8, self.p.tint);
                    }
                    self.label(R(X + 9, y, w - 260, 46), name);
                    if active {
                        self.c.text(
                            R(X + w - 232, y, 220, 46),
                            label,
                            Text::Control,
                            self.p.accent,
                            RIGHT,
                        );
                    } else {
                        self.keycaps(X + w - 11, y + 23, i, false, true);
                    }
                    self.line(y + 62);
                }
                self.sub(
                    R(X, 522, w, 30),
                    "Esc cancels. If a shortcut is busy, choose another combination.",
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
                    "Verify before closing",
                    "Use Windows Hello to close, quit or turn this off.",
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
                    &["List", "Panorama", "Drape"],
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
                    "Set how much detail a blurred area shows.",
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
                        .text(R(X, y, 115, 33), time, Text::Key, self.p.muted, LEFT);
                    self.c.text(
                        R(X + 119, y, w - 120, 33),
                        event,
                        Text::Body,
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
                self.label(
                    R(X, 212, w, 31),
                    concat!("Drape ", env!("CARGO_PKG_VERSION"), " by N3moStudio"),
                );
                self.sub(
                    R(X, 253, w, 27),
                    "Built in Rust for Windows. Settings stay on this device.",
                );
                self.sub(
                    R(X, 287, w, 27),
                    "Original ScreenVeil concept and application © 2026 SalmaGz.",
                );
                self.sub(R(X, 321, w, 27), "Drape is an independent implementation.");
                self.sub(
                    R(X, 355, w, 27),
                    "Geist Sans and Mono by the Geist Project Authors.",
                );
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
                Text::Control,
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
