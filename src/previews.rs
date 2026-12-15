use crate::{
    config::Options,
    draw::{Buffer, Canvas, Graphics},
    ui::*,
};
use std::{fs, io::BufWriter};

#[test]
#[ignore = "Run explicitly to regenerate the interface previews"]
fn render() {
    let _graphics = Graphics::start().unwrap();
    let mut ui = Ui::default();
    let mut options = Options::default();
    for (i, name) in [
        "compact",
        "panorama",
        "split",
        "screens",
        "areas",
        "shortcuts",
        "auto",
        "protection",
        "appearance",
        "activity",
        "general",
        "narrow",
        "busy",
        "active",
        "record",
        "focus",
        "settings",
        "shift",
        "wallpaper",
    ]
    .iter()
    .enumerate()
    {
        let publish = i < 3;
        let dir = if publish { "docs" } else { "target/previews" };
        fs::create_dir_all(dir).unwrap();
        ui.page = i.saturating_sub(2);
        options.layout = if publish { i } else { 2 };
        if i > 10 {
            ui.page = 0;
        }
        if i == 12 {
            ui.failed[SWITCH] = true;
            options.keys[SWITCH].mods |= 4;
        }
        if i == 13 {
            ui.failed = [false; 5];
            ui.areas = 3;
            options.auto = true;
            ui.hover = Some(Action::Run(UNDO));
        }
        if i == 14 {
            ui.page = 3;
            ui.recording = Some(SELECT);
        }
        if i == 15 {
            ui.focus = Some(Action::Run(ALL));
            ui.recording = None;
            ui.hover = None;
        }
        if i == 16 {
            ui = Ui::default();
            ui.page = SETTINGS;
        }
        if i >= 17 {
            ui = Ui::default();
            options = Options::default();
            for id in [SELECT, ALL, PANIC, SWITCH] {
                options.keys[id].mods |= 4;
            }
        }
        if i == 18 {
            options.scene = 2;
            options.solid_areas = true;
            ui.failed = [true; 5];
        }
        let width = if i == 11 || i == 18 {
            MIN_WIDTH
        } else if i == 12 {
            608
        } else {
            WIDTH
        };
        options.theme = if i >= 2 {
            5
        } else if i == 0 {
            1
        } else {
            0
        };
        options.verify_exit = true;
        let scale = if i == 17 { 1.25 } else { 1.0 };
        let mut buf = Buffer::new(
            (width as f32 * scale).round() as i32,
            (HEIGHT as f32 * scale).round() as i32,
        )
        .unwrap();
        ui.paint(&mut Canvas::new(buf.dc, scale), &options, width);
        let rgb: Vec<u8> = buf
            .pixels()
            .iter()
            .flat_map(|c| {
                let [b, g, r, _] = c.to_le_bytes();
                [r, g, b]
            })
            .collect();
        let file = fs::File::create(format!("{dir}/{name}.png")).unwrap();
        let mut enc = png::Encoder::new(BufWriter::new(file), buf.w as u32, buf.h as u32);
        enc.set_compression(png::Compression::Best);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgb).unwrap();
    }
}
#[test]
fn layouts_and_keyboard_navigation() {
    use crate::draw::R;
    let _graphics = Graphics::start().unwrap();
    let mut o = Options::default();
    for key in &mut o.keys {
        key.mods |= 4;
    }
    for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
        for (i, width) in [MIN_WIDTH, 608, 640, WIDTH, WIDTH + 128]
            .into_iter()
            .enumerate()
        {
            o.scene = i % 3;
            o.layout = 2 - i % 3;
            o.solid_areas = i % 2 == 0;
            let mut ui = Ui::default();
            ui.failed[UNDO] = true;
            ui.areas = usize::from(width > 608);
            ui.contrast = width == 608;
            let w = (width as f32 * scale).round() as i32;
            let h = (HEIGHT as f32 * scale).round() as i32;
            let buf = Buffer::new(w, h).unwrap();
            for page in 0..=SETTINGS {
                ui.page = page;
                ui.focus = None;
                ui.paint(&mut Canvas::new(buf.dc, scale), &o, width);
                for (i, t) in ui.hits.iter().enumerate() {
                    let R(x, y, a, b) = crate::controls::pixels(t.rect, scale);
                    assert!(!t.name.is_empty());
                    assert!(
                        x >= 0 && y >= 0 && a > 0 && b > 0 && x + a <= w && y + b <= h,
                        "{t:?}"
                    );
                    for u in &ui.hits[..i] {
                        let R(xx, yy, aa, bb) = crate::controls::pixels(u.rect, scale);
                        assert_ne!(u.action, t.action);
                        assert!(
                            xx + aa <= x || x + a <= xx || yy + bb <= y || y + b <= yy,
                            "{t:?} intersects {u:?}"
                        );
                    }
                }
                if page == 0 {
                    for (i, chord) in o.keys.iter().enumerate() {
                        let target = ui.hits.iter().find(|t| t.action == Action::Run(i)).unwrap();
                        assert!(target.name.contains(&chord.label()));
                        assert_eq!(target.name.contains("Busy"), i == UNDO);
                        assert_eq!(target.enabled, i != UNDO || ui.areas > 0);
                    }
                }
                let actions: Vec<_> = ui
                    .hits
                    .iter()
                    .filter(|t| t.enabled)
                    .map(|t| t.action)
                    .collect();
                for a in &actions {
                    ui.step(false);
                    assert_eq!(ui.focus, Some(*a));
                }
                ui.step(false);
                assert_eq!(ui.focus, actions.first().copied());
                for a in actions.iter().rev() {
                    ui.step(true);
                    assert_eq!(ui.focus, Some(*a));
                }
            }
        }
    }
}
