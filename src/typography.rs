//! All UI text uses device-independent sizes. The GDI+ world transform applies DPI.
//! Keep the fonts private to Drape and cache them across repaints.
use crate::wide;
use std::{cell::RefCell, collections::HashMap, ptr::null_mut};
use windows_sys::Win32::Graphics::GdiPlus::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Text {
    Hero,
    Title,
    Action,
    Label,
    Body,
    Control,
    Key,
    Icon,
    Chevron,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Regular,
    Medium,
    Semibold,
    Mono,
    Symbol,
}

impl Text {
    fn spec(self) -> (Face, f32) {
        match self {
            Self::Hero => (Face::Semibold, 28.),
            Self::Title => (Face::Semibold, 24.),
            Self::Action => (Face::Medium, 16.),
            Self::Label => (Face::Semibold, 16.),
            Self::Body => (Face::Regular, 14.),
            Self::Control => (Face::Medium, 14.),
            Self::Key => (Face::Mono, 13.),
            Self::Icon => (Face::Symbol, 18.),
            Self::Chevron => (Face::Symbol, 13.),
        }
    }
    pub fn is_icon(self) -> bool {
        self.spec().0 == Face::Symbol
    }
}

// Keep TrueType data aligned for the native font loader on both architectures.
#[repr(align(4))]
struct TrueType<const N: usize>([u8; N]);
macro_rules! face {
    ($name:literal) => {{
        static BYTES: TrueType<{ include_bytes!($name).len() }> = TrueType(*include_bytes!($name));
        &BYTES.0
    }};
}
const DATA: [&[u8]; 4] = [
    face!("../assets/fonts/Geist-Regular.ttf"),
    face!("../assets/fonts/Geist-Medium.ttf"),
    face!("../assets/fonts/Geist-SemiBold.ttf"),
    face!("../assets/fonts/GeistMono-Medium.ttf"),
];

struct FontBook {
    collection: *mut GpFontCollection,
    fonts: HashMap<Text, *mut GpFont>,
}

impl FontBook {
    unsafe fn load() -> Self {
        let mut collection = null_mut();
        if GdipNewPrivateFontCollection(&mut collection) == 0 {
            for data in DATA {
                // include_bytes! keeps each buffer alive until process exit.
                GdipPrivateAddMemoryFont(collection, data.as_ptr().cast(), data.len() as i32);
            }
        }
        Self {
            collection,
            fonts: HashMap::new(),
        }
    }

    unsafe fn create(collection: *mut GpFontCollection, name: &str, size: f32) -> *mut GpFont {
        let mut family = null_mut();
        let mut font = null_mut();
        if GdipCreateFontFamilyFromName(wide(name).as_ptr(), collection, &mut family) == 0 {
            GdipCreateFont(family, size, FontStyleRegular, UnitPixel, &mut font);
            GdipDeleteFontFamily(family);
        }
        font
    }

    unsafe fn get(&mut self, role: Text) -> *mut GpFont {
        *self.fonts.entry(role).or_insert_with(|| {
            let (face, size) = role.spec();
            let (name, fallback) = match face {
                Face::Regular => ("Geist", "Segoe UI"),
                Face::Medium => ("Geist Medium", "Segoe UI"),
                Face::Semibold => ("Geist SemiBold", "Segoe UI Semibold"),
                Face::Mono => ("Geist Mono Medium", "Consolas"),
                Face::Symbol => ("Segoe Fluent Icons", "Segoe MDL2 Assets"),
            };
            let book = if role.is_icon() {
                null_mut()
            } else {
                self.collection
            };
            let mut font = Self::create(book, name, size);
            #[cfg(test)]
            if !role.is_icon() {
                assert!(
                    !book.is_null() && !font.is_null(),
                    "missing embedded {name}"
                );
            }
            if font.is_null() {
                font = Self::create(null_mut(), fallback, size);
            }
            if font.is_null() {
                font = Self::create(null_mut(), "Segoe UI", size);
            }
            font
        })
    }
}

impl Drop for FontBook {
    fn drop(&mut self) {
        unsafe {
            for &font in self.fonts.values() {
                if !font.is_null() {
                    GdipDeleteFont(font);
                }
            }
            if !self.collection.is_null() {
                GdipDeletePrivateFontCollection(&mut self.collection);
            }
        }
    }
}

// The settings window, overlays and their GDI+ callbacks share a UI thread.
// Each test rendering on its own thread gets an independent collection.
thread_local! {
    static BOOK: RefCell<Option<FontBook>> = const { RefCell::new(None) };
}
pub unsafe fn font(role: Text) -> *mut GpFont {
    BOOK.with_borrow_mut(|entry| entry.get_or_insert_with(|| FontBook::load()).get(role))
}
pub fn release() {
    BOOK.with_borrow_mut(|entry| {
        entry.take();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_faces_load_and_are_reused() {
        let _session = crate::draw::Graphics::start().unwrap();
        unsafe {
            for role in [Text::Body, Text::Action, Text::Title, Text::Key] {
                let font = super::font(role);
                assert!(!font.is_null());
                assert_eq!(font, super::font(role));
            }
        }
    }
}
