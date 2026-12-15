use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT};

pub const SHORTCUTS: [&str; 5] = [
    "Toggle all screens",
    "Draw an area",
    "Remove last area",
    "Panic cover",
    "Switch screen style",
];
pub const MINUTES: [u32; 5] = [1, 3, 5, 10, 15];
pub const THEMES: [&str; 6] = ["Ocean", "Lilac", "Rose", "Sand", "Paper", "Night"];
pub const MODES: [&str; 3] = ["Blur", "Solid", "Wallpaper"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub mods: u32,
    pub key: u32,
}

impl Chord {
    pub fn valid(&self) -> bool {
        self.mods & (MOD_CONTROL | MOD_ALT) != 0
            && self.mods & !(MOD_CONTROL | MOD_ALT | MOD_SHIFT) == 0
            && matches!(self.key,48..=57|65..=90)
    }
    pub fn label(&self) -> String {
        let mut parts = vec![];
        for (flag, name) in [
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_SHIFT, "Shift"),
        ] {
            if self.mods & flag != 0 {
                parts.push(name);
            }
        }
        format!("{} + {}", parts.join(" + "), self.key as u8 as char)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Options {
    #[serde(default)]
    appearance_version: u8,
    pub keys: [Chord; 5],
    pub custom_keys: [bool; 5],
    pub scene: usize,
    pub strength: usize,
    pub theme: usize,
    pub layout: usize,
    pub auto: bool,
    pub delay: usize,
    pub instant: bool,
    pub solid_areas: bool,
    pub block_clicks: bool,
    pub guard_tabs: bool,
    pub verify_exit: bool,
    pub exit_configured: bool,
    pub to_tray: bool,
    pub hint: bool,
    pub history: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            keys: (*b"HBUPN").map(|k| Chord {
                mods: MOD_CONTROL | MOD_ALT,
                key: k as u32,
            }),
            custom_keys: [false; 5],
            appearance_version: 1,
            scene: 0,
            strength: 1,
            theme: 5,
            layout: 2,
            auto: false,
            delay: 2,
            instant: false,
            solid_areas: false,
            block_clicks: true,
            guard_tabs: false,
            verify_exit: false,
            exit_configured: false,
            to_tray: true,
            hint: true,
            history: true,
        }
    }
}
#[cfg(test)]
pub fn path() -> io::Result<PathBuf> {
    Ok(env::temp_dir().join(format!("drape-test-{}.json", std::process::id())))
}
#[cfg(not(test))]
fn path() -> io::Result<PathBuf> {
    let root = env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?;
    Ok(PathBuf::from(root)
        .join("N3moStudio")
        .join("Drape")
        .join("settings.json"))
}
impl Options {
    pub fn load() -> Self {
        path()
            .and_then(fs::read)
            .ok()
            .as_deref()
            .and_then(Self::parse)
            .unwrap_or_default()
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut o: Self = serde_json::from_slice(bytes).ok()?;
        // Move only the original default pair to the new Home. Explicit
        // choices (including switching back to Ocean / Panorama) survive.
        if o.appearance_version == 0 {
            if (o.theme, o.layout) == (0, 1) {
                o.theme = 5;
                o.layout = 2;
            }
            o.appearance_version = 1;
        }
        o.scene = o.scene.min(MODES.len() - 1);
        o.strength = o.strength.min(2);
        o.theme = o.theme.min(THEMES.len() - 1);
        o.layout = o.layout.min(2);
        o.delay = o.delay.min(MINUTES.len() - 1);
        if o.keys
            .iter()
            .enumerate()
            .any(|(i, c)| !c.valid() || o.keys[..i].contains(c))
        {
            o.keys = Self::default().keys;
            o.custom_keys = [false; 5];
        }
        Some(o)
    }
    /// 0.2 wrote "off" even without an explicit user choice.
    /// Keep protection once enabled, and remember explicit choices from 0.3 on.
    pub fn initialize_protection(&mut self, available: impl FnOnce() -> bool) -> bool {
        if self.exit_configured || self.verify_exit || !available() {
            return false;
        }
        self.verify_exit = true;
        self.exit_configured = true;
        true
    }
    /// Resolve defaults in two passes so an alternate cannot take a saved key.
    /// Keep successful fallbacks stable across restarts. Never change a user edit.
    pub fn register_keys(
        &mut self,
        failed: &mut [bool; 5],
        mut register: impl FnMut(usize, Chord) -> bool,
    ) -> bool {
        let defaults = Self::default().keys;
        for (i, chord) in self.keys.iter().enumerate() {
            failed[i] = !register(i, *chord);
        }
        let mut changed = false;
        for (i, busy) in failed.iter_mut().enumerate() {
            let base = defaults[i];
            let shifted = Chord {
                mods: base.mods | MOD_SHIFT,
                ..base
            };
            if !*busy || self.custom_keys[i] || ![base, shifted].contains(&self.keys[i]) {
                continue;
            }
            let other = if self.keys[i] == base { shifted } else { base };
            if !self.keys.contains(&other) && register(i, other) {
                self.keys[i] = other;
                *busy = false;
                changed = true;
            }
        }
        changed
    }
    pub fn save(&self) -> io::Result<()> {
        let file = path()?;
        fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, file)
    }
    pub fn idle_due(&self, now: u32, last: u32) -> bool {
        self.auto && now.wrapping_sub(last) >= MINUTES[self.delay] * 60_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrades_defaults_only() {
        let mut o = Options::parse(br#"{"theme":0,"layout":1,"delay":4}"#).unwrap();
        assert_eq!((o.theme, o.layout, o.delay), (5, 2, 4));
        o.theme = 0;
        o.layout = 1;
        assert_eq!(Options::parse(&serde_json::to_vec(&o).unwrap()), Some(o));
        let v = Options::parse(br#"{"theme":3,"layout":0}"#).unwrap();
        assert_eq!((v.theme, v.layout), (3, 0));
    }
    #[test]
    fn exit_protection_migration() {
        let mut o = Options::parse(br#"{"verify_exit":false,"to_tray":false}"#).unwrap();
        assert!(!o.initialize_protection(|| false));
        assert!(!o.verify_exit);
        assert!(o.initialize_protection(|| true));
        assert!(o.verify_exit && !o.to_tray);
        o.verify_exit = false;
        let mut saved = Options::parse(&serde_json::to_vec(&o).unwrap()).unwrap();
        assert!(!saved.initialize_protection(|| panic!("Don't re-enable an opt-out")));
        assert!(!saved.verify_exit);
        let mut previous = Options::parse(br#"{"verify_exit":true}"#).unwrap();
        assert!(!previous.initialize_protection(|| false));
        assert!(previous.verify_exit);
    }
    #[test]
    fn settings_roundtrip() {
        let mut o = Options {
            theme: 99,
            scene: 9,
            delay: 800,
            ..Default::default()
        };
        o.keys[1] = o.keys[2];
        let parsed = Options::parse(&serde_json::to_vec(&o).unwrap()).unwrap();
        assert_eq!(parsed.keys, Options::default().keys);
        assert_eq!((parsed.theme, parsed.scene, parsed.delay), (5, 2, 4));
        assert_eq!(Options::parse(b"{}"), Some(Options::default()));
        assert!(Options::parse(b"invalid").is_none());
    }
    #[test]
    fn idle_handles_tick_rollover() {
        let mut o = Options {
            delay: 0,
            ..Default::default()
        };
        assert!(!o.idle_due(100_000, 0));
        o.auto = true;
        assert!(o.idle_due(50_000, u32::MAX - 12_000));
        assert!(!o.idle_due(50_000, u32::MAX - 2_000));
    }
    #[test]
    fn resolves_busy_defaults_only() {
        let mut o = Options::default();
        let mut failed = [false; 5];
        let base = o.keys;
        o.custom_keys[0] = true;
        o.keys[2] = Chord {
            mods: base[4].mods | MOD_SHIFT,
            ..base[4]
        };
        assert!(o.register_keys(&mut failed, |i, key| i == 2 || key.mods & MOD_SHIFT != 0));
        assert_eq!(failed, [true, false, false, false, true]);
        assert_eq!(o.keys[0], base[0]);
        assert_eq!(o.keys[1].label(), "Ctrl + Alt + Shift + B");
        assert_eq!(o.keys[4], base[4]);
        assert!(!o.register_keys(&mut failed, |_, _| true));
        assert_eq!(failed, [false; 5]);
    }
    #[test]
    fn chords_are_explicit() {
        assert_eq!(Options::default().keys[1].label(), "Ctrl + Alt + B");
        assert!(!Chord {
            mods: MOD_SHIFT,
            key: 65
        }
        .valid());
        assert!(!Chord {
            mods: MOD_CONTROL,
            key: 9
        }
        .valid());
    }
}
