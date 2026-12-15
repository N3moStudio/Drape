// Original procedural artwork. Only this generated scene is used for previews.
use crate::blur::{blend, frost};

pub fn width(tall: bool) -> usize {
    if tall {
        400
    } else {
        840
    }
}
pub fn frame(w: i32, h: i32, tall: bool) -> [i32; 4] {
    if tall {
        [w * 39 / 100, w * 90 / 100, h * 16 / 100, h * 71 / 100]
    } else {
        [w * 54 / 100, w * 84 / 100, h * 14 / 100, h * 83 / 100]
    }
}
fn noise(mut n: u32) -> f32 {
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
fn ridge(x: f32, seed: u32) -> f32 {
    let mut height = 0.;
    for j in 0..8 {
        let scale = (1 << j) as f32;
        let u = x * scale * 7.;
        let i = seed + 27 * j + u as u32;
        height += ((1. - u.fract()) * noise(i) + u.fract() * noise(i + 1) - 0.5) / scale.powf(0.84);
    }
    height
}
pub fn render(level: usize, mode: usize, tall: bool) -> Vec<u32> {
    let w = width(tall);
    let h = if tall { 400 } else { 256 };
    let mut pixels = vec![0; w * h];
    let mut blur = vec![];
    let [x0, x1, y0, y1] = frame(w as i32, h as i32, tall).map(|n| n as usize);
    for i in 0..w {
        let x = i as f32 / w as f32;
        let dist = (x - 0.67).abs();
        let mut layers = [0.; 5];
        for (j, v) in layers.iter_mut().enumerate() {
            let k = j as f32;
            *v = 0.54 + 0.071 * k - (x - 0.56).abs() * (0.48 - 0.034 * k)
                + 0.21 * ridge(x, 19 + j as u32 * 203);
        }
        let tree = noise(i as u32 / 4) * 0.053 * (1. - (i % 4) as f32 / 6.);
        layers[4] -= tree;
        let bank_height = layers[2] + (x * 19.).sin() * 0.23;
        for j in 0..h {
            let y = j as f32 / h as f32;
            let grain = noise((j * w + i) as u32);
            let r = (dist * w as f32 / h as f32).hypot(y - 0.32);
            let sky = blend(0x466fa4, 0xecdcc4, y * 1.95);
            let mut c = blend(sky, 0xffcb8c, 0.65 - r * 1.65);
            if r < 0.114 {
                c = 0xfff6d3;
            }
            let water = y > 0.665;
            let t = if water {
                1.33 - y + (grain - 0.5) * 0.032
            } else {
                y
            };
            for (k, color) in [0x9caec1, 0x638ca9, 0x386f92, 0x225978, 0x103751]
                .iter()
                .enumerate()
            {
                if t >= layers[k] {
                    c = blend(*color, 0xc4e1de, (t - layers[k]) * 0.95);
                }
            }
            if water {
                let wave = noise((i / 16 + 100 * j) as u32);
                c = blend(c, 0x629cc3, (y - 0.45) * 0.92 + 0.08 * wave);
                c = blend(c, 0xffdfad, (1. - dist * 7.).max(0.) * (0.2 + wave * 0.53));
            }
            let bank = (x - 0.5).abs();
            if y > 1.24 - 1.12 * bank + 0.14 * bank_height - tree {
                c = blend(0x092843, 0x204966, grain * 0.24);
            }
            pixels[j * w + i] = blend(
                c,
                if grain > 0.5 { 0xffffff } else { 0 },
                (grain - 0.5).abs() * 0.043,
            );
        }
    }
    for j in y0..y1 {
        blur.extend_from_slice(&pixels[j * w + x0..j * w + x1]);
    }
    if mode == 2 {
        return pixels;
    }
    if mode == 1 {
        blur.fill(0x18253a);
    } else {
        frost(&mut blur, x1 - x0, [7, 16, 32][level]);
    }
    for j in y0..y1 {
        let offset = (j - y0) * (x1 - x0);
        pixels[j * w + x0..j * w + x1].copy_from_slice(&blur[offset..offset + x1 - x0]);
    }
    pixels
}
// The action illustration is generated once, with no desktop or file access.
// Each sweep has a bright folded edge and a softer shadow on its inside.
pub const BANNER: usize = 896;
pub fn drape(solid: bool) -> Vec<u32> {
    const H: usize = 222;
    let mut img = vec![0u32; BANNER * H];
    let ease = |v: f32| {
        let p = v.clamp(0., 1.);
        p * p * (3. - 2. * p)
    };
    for (y, row) in img.as_chunks_mut::<BANNER>().0.iter_mut().enumerate() {
        let v = y as f32 / H as f32;
        for (x, c) in row.iter_mut().enumerate() {
            let u = x as f32 / BANNER as f32;
            let mut col = blend(0x282c50, 0x161b36, v);
            let glow = 1. - ((u - 0.84) * 1.6).powi(2) - ((v - 0.05) * 0.8).powi(2);
            col = blend(col, 0x9e9aff, glow);
            for (center, tilt, k, bend, edge, body, base) in [
                (0.54, 0.26, 0.13, -0.14, 0x99d5ff, 0x4885ed, 0x1b3ca2),
                (0.63, 0.30, 0.10, -0.17, 0xa9e5ff, 0x426deb, 0x112581),
                (0.69, 0.38, 0.01, -0.11, 0x9ac4ff, 0x4457dc, 0x141451),
                (0.77, 0.44, -0.12, 0.10, 0xd2ceff, 0x7767e4, 0x2c217c),
                (0.85, 0.60, -0.18, 0.25, 0xd9ceff, 0x9285f2, 0x33218c),
                (0.96, 0.65, -0.30, 0.33, 0xf3d5ff, 0xbc93f9, 0x5546ba),
                (1.08, 0.72, -0.40, 0.45, 0xbddfff, 0x7b82e7, 0x5848c9),
            ] {
                let t = v - 0.5;
                let d = u - center + tilt * t + k * t * t + bend * t * t * t;
                if d > 0. {
                    let ribbon = blend(blend(edge, body, ease(d / 0.045)), base, ease(d / 0.16));
                    col = blend(col, ribbon, ease(d / 0.003));
                }
            }
            *c = blend(blend(0x191d35, 0x141831, v), col, ease((u - 0.27) / 0.36));
        }
    }
    let mut fog = img.clone();
    if !solid {
        frost(&mut fog, BANNER, 13);
    }
    for y in 46..176 {
        for x in 537..789 {
            let i = y * BANNER + x;
            img[i] = if solid {
                0x19213b
            } else {
                blend(fog[i], 0xddd8ff, 0.19)
            };
        }
    }
    img
}
