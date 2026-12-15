// Split the input into rows and write transposed output. A pair of passes
// restores orientation. The sliding sum makes cost independent of radius.
fn pass(src: &[u32], dst: &mut [u32], width: usize, radius: usize) {
    let height = src.len() / width;
    for (y, row) in src.chunks_exact(width).enumerate() {
        let mut sum = [0i32; 3];
        let mut left = 0;
        let mut right = 0;
        for x in 0..width {
            let end = (x + radius + 1).min(width);
            while right < end {
                add(&mut sum, row[right], 1);
                right += 1;
            }
            while left + radius < x {
                add(&mut sum, row[left], -1);
                left += 1;
            }
            let count = (right - left) as i32;
            let [r, g, b] = sum.map(|v| ((v + count / 2) / count) as u32);
            dst[x * height + y] = (r << 16) | (g << 8) | b;
        }
    }
}
#[inline]
fn add(s: &mut [i32; 3], pixel: u32, m: i32) {
    s[0] += m * ((pixel >> 16) & 255) as i32;
    s[1] += m * ((pixel >> 8) & 255) as i32;
    s[2] += m * (pixel & 255) as i32;
}

pub fn frost(pixels: &mut [u32], width: usize, radius: usize) {
    let mut tmp = vec![0; pixels.len()];
    let height = pixels.len() / width;
    for _ in 0..3 {
        pass(pixels, &mut tmp, width, radius);
        pass(&tmp, pixels, height, radius);
    }
    for p in pixels {
        *p = blend(*p, 0x182f4b, 0.18);
    }
}

pub fn blend(a: u32, b: u32, t: f32) -> u32 {
    let k = (t.clamp(0., 1.) * 256.) as u32;
    let pair = |mask| (((a & mask) * (256 - k) + (b & mask) * k) >> 8) & mask;
    pair(0xff00ff) | pair(0x00ff00)
}
pub fn fade(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thin_areas_and_flat_colors() {
        for w in [1, 3, 21] {
            let mut pixels = vec![0x4ab5cc; 21];
            frost(&mut pixels, w, 16);
            assert!(pixels.iter().all(|&p| p == blend(0x4ab5cc, 0x182f4b, 0.18)));
        }
    }
    #[test]
    fn sharp_detail_is_removed() {
        let mut p: Vec<_> = (0..127 * 35)
            .map(|i| if i % 2 == 0 { 0xffffff } else { 0 })
            .collect();
        frost(&mut p, 127, 4);
        assert!(p.iter().all(|n| (90..130).contains(&(n & 255))));
    }
    #[test]
    fn easing() {
        assert_eq!((fade(-1.), fade(0.5), fade(2.)), (0., 0.5, 1.));
        assert!((0..100).all(|i| fade(i as f32 * 0.01) <= fade((i + 1) as f32 * 0.01)));
    }
}
