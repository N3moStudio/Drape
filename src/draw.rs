pub use crate::typography::Text;
use crate::wide;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::{
    Gdi::{self as g, HDC},
    GdiPlus::*,
};

pub struct Graphics(usize);
impl Graphics {
    pub fn start() -> Option<Self> {
        unsafe {
            let mut token = 0;
            let start = GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            };
            (GdiplusStartup(&mut token, &start, null_mut()) == 0).then(|| Self(token))
        }
    }
}
impl Drop for Graphics {
    fn drop(&mut self) {
        unsafe {
            crate::typography::release();
            GdiplusShutdown(self.0);
        }
    }
}

#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
pub struct R(pub i32, pub i32, pub i32, pub i32);
impl R {
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.0 && y >= self.1 && x < self.0 + self.2 && y < self.1 + self.3
    }
    pub fn inset(self, n: i32) -> Self {
        Self(self.0 + n, self.1 + n, self.2 - 2 * n, self.3 - 2 * n)
    }
}

pub struct Buffer {
    pub dc: HDC,
    bitmap: g::HBITMAP,
    old: g::HGDIOBJ,
    pub w: i32,
    pub h: i32,
    bits: *mut u32,
}
pub fn bitmap_info(w: i32, h: i32) -> g::BITMAPINFO {
    g::BITMAPINFO {
        bmiHeader: g::BITMAPINFOHEADER {
            biSize: size_of::<g::BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: g::BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    }
}
impl Buffer {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            let dc = g::CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits = null_mut();
            let bitmap = g::CreateDIBSection(
                dc,
                &bitmap_info(w, h),
                g::DIB_RGB_COLORS,
                &mut bits,
                null_mut(),
                0,
            );
            if bitmap.is_null() {
                g::DeleteDC(dc);
                return None;
            }
            let old = g::SelectObject(dc, bitmap);
            Some(Self {
                dc,
                bitmap,
                old,
                w,
                h,
                bits: bits.cast(),
            })
        }
    }
    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            g::GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.w as usize * self.h as usize)
        }
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            g::SelectObject(self.dc, self.old);
            g::DeleteObject(self.bitmap);
            g::DeleteDC(self.dc);
        }
    }
}

pub const LEFT: i32 = 0;
pub const CENTER: i32 = 1;
pub const RIGHT: i32 = 2;
pub struct Canvas {
    graphics: *mut GpGraphics,
    format: *mut GpStringFormat,
}

impl Canvas {
    pub fn new(dc: HDC, scale: f32) -> Self {
        unsafe {
            let mut graphics = null_mut();
            GdipCreateFromHDC(dc, &mut graphics);
            GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(graphics, TextRenderingHintAntiAlias);
            GdipScaleWorldTransform(graphics, scale, scale, MatrixOrderPrepend);
            let mut format = null_mut();
            GdipCreateStringFormat(StringFormatFlagsNoWrap, 0, &mut format);
            GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
            GdipSetStringFormatTrimming(format, StringTrimmingEllipsisCharacter);
            Self { graphics, format }
        }
    }
    pub fn offset(&mut self, x: i32, y: i32) {
        unsafe {
            GdipTranslateWorldTransform(self.graphics, x as f32, y as f32, MatrixOrderAppend);
        }
    }
    fn brush(color: u32) -> *mut GpBrush {
        let mut b = null_mut();
        unsafe {
            GdipCreateSolidFill(0xff000000 | color, &mut b);
        }
        b.cast()
    }
    pub fn text(&mut self, r: R, s: &str, role: Text, color: u32, align: i32) {
        unsafe {
            let font = crate::typography::font(role);
            if font.is_null() {
                return;
            }
            let text = wide(s);
            let rect = RectF {
                X: r.0 as f32,
                Y: r.1 as f32,
                Width: r.2 as f32,
                Height: r.3 as f32,
            };
            #[cfg(test)]
            if !role.is_icon() {
                let layout = RectF {
                    X: 0.,
                    Y: 0.,
                    Width: 4096.,
                    Height: 512.,
                };
                let mut ink = RectF::default();
                GdipSetStringFormatAlign(self.format, LEFT);
                assert_eq!(
                    GdipMeasureString(
                        self.graphics,
                        text.as_ptr(),
                        -1,
                        font,
                        &layout,
                        self.format,
                        &mut ink,
                        null_mut(),
                        null_mut()
                    ),
                    0
                );
                assert!(
                    ink.Width <= rect.Width + 0.5 && ink.Height <= rect.Height + 0.5,
                    "{role:?} {s:?} needs {:.1} x {:.1}, available {} x {}",
                    ink.Width,
                    ink.Height,
                    r.2,
                    r.3
                );
            }
            let brush = Self::brush(color);
            GdipSetStringFormatAlign(self.format, align);
            GdipDrawString(
                self.graphics,
                text.as_ptr(),
                -1,
                font,
                &rect,
                self.format,
                brush,
            );
            GdipDeleteBrush(brush);
        }
    }
    pub fn fill(&self, r: R, color: u32) {
        unsafe {
            let b = Self::brush(color);
            GdipFillRectangleI(self.graphics, b, r.0, r.1, r.2, r.3);
            GdipDeleteBrush(b);
        }
    }
    fn path(R(x, y, w, h): R, radius: i32) -> *mut GpPath {
        unsafe {
            let mut path = null_mut();
            GdipCreatePath(FillModeWinding, &mut path);
            let d = (radius * 2).min(w).min(h);
            for (a, b, start) in [
                (x, y, 180.),
                (x + w - d, y, 270.),
                (x + w - d, y + h - d, 0.),
                (x, y + h - d, 90.),
            ] {
                GdipAddPathArcI(path, a, b, d, d, start, 90.);
            }
            GdipClosePathFigure(path);
            path
        }
    }
    pub fn round(&self, r: R, radius: i32, color: u32) {
        unsafe {
            let path = Self::path(r, radius);
            let brush = Self::brush(color);
            GdipFillPath(self.graphics, brush, path);
            GdipDeleteBrush(brush);
            GdipDeletePath(path);
        }
    }
    pub fn outline(&self, r: R, radius: i32, color: u32, width: f32) {
        unsafe {
            let path = Self::path(r, radius);
            let mut pen = null_mut();
            GdipCreatePen1(0xff000000 | color, width, UnitPixel, &mut pen);
            GdipDrawPath(self.graphics, pen, path);
            GdipDeletePath(path);
            GdipDeletePen(pen);
        }
    }
    pub fn polygon(&self, x: i32, y: i32, points: &[(i32, i32)], color: u32) {
        let points = points
            .iter()
            .map(|&(a, b)| Point { X: x + a, Y: y + b })
            .collect::<Vec<_>>();
        unsafe {
            let brush = Self::brush(color);
            GdipFillPolygonI(
                self.graphics,
                brush,
                points.as_ptr(),
                points.len() as i32,
                FillModeWinding,
            );
            GdipDeleteBrush(brush);
        }
    }
    pub fn image(&self, r: R, pixels: &[u32], width: i32) {
        unsafe {
            let path = Self::path(r, 8);
            GdipSetClipPath(self.graphics, path, CombineModeReplace);
            let mut bitmap = null_mut();
            // PixelFormat32bppRGB. The caller owns the DIB until disposal.
            if GdipCreateBitmapFromScan0(
                width,
                pixels.len() as i32 / width,
                4 * width,
                0x22009,
                pixels.as_ptr().cast(),
                &mut bitmap,
            ) == 0
            {
                GdipDrawImageRectI(self.graphics, bitmap.cast(), r.0, r.1, r.2, r.3);
                GdipDisposeImage(bitmap.cast());
            }
            GdipResetClip(self.graphics);
            GdipDeletePath(path);
        }
    }
    pub fn wallpaper(&self, filename: &[u16], w: i32, h: i32) -> bool {
        unsafe {
            let mut image = null_mut();
            if GdipLoadImageFromFile(filename.as_ptr(), &mut image) != 0 {
                return false;
            }
            let (mut x, mut y) = (0, 0);
            GdipGetImageWidth(image, &mut x);
            GdipGetImageHeight(image, &mut y);
            let ratio = (w as f32 / x.max(1) as f32).max(h as f32 / y.max(1) as f32);
            let (a, b) = (
                (x as f32 * ratio).ceil() as i32,
                (y as f32 * ratio).ceil() as i32,
            );
            let result =
                GdipDrawImageRectI(self.graphics, image, (w - a) / 2, (h - b) / 2, a, b) == 0;
            GdipDisposeImage(image);
            result
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteStringFormat(self.format);
            GdipDeleteGraphics(self.graphics);
        }
    }
}
