//! Premultiplied RGBA compositing for the small isolated groups in a live SVG.
//! All layers use the same coordinate system and pitch. Only touch their painted bounds.
use tiny_skia::{Mask, Pixmap, Rect};

// Widen RGBA to four independent 16-bit lanes. The order is R,B,G,A so
// two shift/mask operations suffice to unpack a pixel. All products plus
// the rounding term fit in one lane, including at full opacity.
const LANES: u64 = 0x00ff00ff00ff00ff;
const HALF: u64 = 0x0080008000800080;

#[inline]
fn widen(pixel: u32) -> u64 {
    let p = u64::from(pixel);
    (p | (p << 24)) & LANES
}
#[inline]
fn narrow(p: u64) -> u32 {
    (p | (p >> 24)) as u32
}

#[inline]
fn times(color: u32, alpha: u32) -> u32 {
    let v = widen(color) * u64::from(alpha) + HALF;
    narrow(((v + ((v >> 8) & LANES)) >> 8) & LANES)
}

#[inline]
fn over(dst: &mut [u8; 4], src: u32) {
    let a = src >> 24;
    if a == 0 {
        return;
    }
    let value = if a == 255 {
        src
    } else {
        src + times(u32::from_le_bytes(*dst), 255 - a)
    };
    *dst = value.to_le_bytes();
}

fn bounds(area: Rect, pix: &Pixmap) -> (usize, usize, usize, usize) {
    let w = pix.width() as usize;
    let h = pix.height() as usize;
    (
        (area.left().floor() as usize).min(w),
        (area.top().floor() as usize).min(h),
        (area.right().ceil() as usize).min(w),
        (area.bottom().ceil() as usize).min(h),
    )
}

pub(super) fn layer(
    dst: &mut Pixmap,
    src: &Pixmap,
    area: Rect,
    opacity: f32,
    mask: Option<&Mask>,
    shade: Option<&Pixmap>,
) {
    let (x0, y0, x1, y1) = bounds(area, dst);
    let width = dst.width() as usize;
    let factor = (opacity * 255.).round() as u32;
    let to = dst.data_mut().as_chunks_mut::<4>().0;
    let from = src.data().as_chunks::<4>().0;
    let clip = mask.map(|m| m.data());
    let light = shade.map(|p| p.data().as_chunks::<4>().0);
    for y in y0..y1 {
        let start = y * width + x0;
        let end = y * width + x1;
        for (i, (out, p)) in to[start..end].iter_mut().zip(&from[start..end]).enumerate() {
            if p[3] == 0 {
                continue;
            }
            let mut alpha = factor;
            if let Some(c) = clip {
                alpha = (alpha * u32::from(c[start + i]) + 127) / 255;
            }
            if let Some(m) = light {
                // Luminance times alpha equals luminance of the premultiplied channels.
                let [r, g, b, _] = m[start + i].map(u32::from);
                let luma = (13933 * r + 46871 * g + 4732 * b + 32768) >> 16;
                alpha = (alpha * luma + 127) / 255;
            }
            let value = u32::from_le_bytes(*p);
            over(
                out,
                if alpha == 255 {
                    value
                } else {
                    times(value, alpha)
                },
            );
        }
    }
}

#[inline]
fn interpolate(x: u64, y: u64, t: u64) -> u64 {
    ((x * (256 - t) + y * t + HALF) >> 8) & LANES
}

/// Average the four supersamples in premultiplied space, with the same
/// rounding for every channel. Windows uses blue first even on soft edges.
pub(super) fn downsample(src: &Pixmap) -> Vec<u8> {
    let width = src.width() as usize;
    let mut pixels = vec![0u8; src.data().len() / 4];
    for (rows, line) in src
        .data()
        .as_chunks::<4>()
        .0
        .chunks_exact(2 * width)
        .zip(pixels.as_chunks_mut::<4>().0.chunks_exact_mut(width / 2))
    {
        let (top, bottom) = rows.split_at(width);
        for ((a, b), out) in top
            .as_chunks::<2>()
            .0
            .iter()
            .zip(bottom.as_chunks::<2>().0)
            .zip(line)
        {
            let pair = |r: &[[u8; 4]; 2]| {
                widen(u32::from_le_bytes(r[0])) + widen(u32::from_le_bytes(r[1]))
            };
            let sum = pair(a) + pair(b) + 0x0002000200020002;
            let [r, g, b, alpha] = narrow((sum >> 2) & LANES).to_le_bytes();
            *out = [b, g, r, alpha];
        }
    }
    pixels
}

// The watercolor is sampled in its original coordinate system. Trim the two
// empty ends of each scanline, keeping one transparent neighbour on either
// side so bilinear filtering still sees exactly the same four values.
struct Span {
    start: u32,
    len: u32,
    offset: usize,
}

pub(super) struct Brush {
    rows: Box<[Span]>,
    pixels: Box<[[u8; 4]]>,
    width: u32,
}

impl Brush {
    pub fn new(src: &Pixmap) -> Self {
        let width = src.width() as usize;
        let mut rows = Vec::with_capacity(src.height() as usize);
        let mut count = 0;
        let pixels = src.data().as_chunks::<4>().0;
        for row in pixels.chunks_exact(width) {
            let ink = |p: &[u8; 4]| *p != [0; 4];
            let (left, right) = if let Some(first) = row.iter().position(ink) {
                let last = row.iter().rposition(ink).unwrap();
                (first.saturating_sub(1), (last + 2).min(width))
            } else {
                (0, 0)
            };
            rows.push(Span {
                start: left as u32,
                len: (right - left) as u32,
                offset: count,
            });
            count += right - left;
        }
        let mut stored = Vec::with_capacity(count);
        for (row, span) in pixels.chunks_exact(width).zip(&rows) {
            stored.extend_from_slice(&row[span.start as usize..(span.start + span.len) as usize]);
        }
        Self {
            rows: rows.into_boxed_slice(),
            pixels: stored.into_boxed_slice(),
            width: src.width(),
        }
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.rows.len() as u32
    }

    // Use full dimensions for LRU decisions. The same view must keep its sampling
    // scale for the same number of frames regardless of how much ink it contains.
    pub fn weight(&self) -> usize {
        self.width as usize * self.rows.len() * 4
    }

    #[cfg(test)]
    pub fn bytes(&self) -> usize {
        size_of_val(&*self.pixels) + size_of_val(&*self.rows)
    }

    #[inline]
    fn pair(&self, x: usize, y: usize) -> (u32, u32) {
        let row = &self.rows[y];
        let dx = x.wrapping_sub(row.start as usize);
        if dx >= row.len.saturating_sub(1) as usize {
            return (0, 0);
        }
        let i = row.offset + dx;
        (
            u32::from_le_bytes(self.pixels[i]),
            u32::from_le_bytes(self.pixels[i + 1]),
        )
    }
}

/// Each cached brush has a transparent margin. Walk its inverse transform once per scanline,
/// sampling at pixel centers. Do not build a rectangular path or resample a whole window.
pub(super) fn brush(
    dst: &mut Pixmap,
    src: &Brush,
    area: Rect,
    ts: tiny_skia::Transform,
    opacity: f32,
) {
    let Some(inv) = ts.invert() else { return };
    let (l, t, r, b) = bounds(area, dst);
    let width = dst.width() as usize;
    let w = src.width() as usize;
    let h = src.height() as usize;
    let factor = (opacity * 255.).round() as u32;
    let to = dst.data_mut().as_chunks_mut::<4>().0;
    let fixed = |v: f32| (v * 65536.).round() as i64;
    let du = fixed(inv.sx);
    let dv = fixed(inv.ky);
    let origin = l as f32 + 0.5;
    for y in t..b {
        let py = y as f32 + 0.5;
        let mut u = fixed(inv.sx * origin + inv.kx * py + inv.tx - 0.5);
        let mut v = fixed(inv.ky * origin + inv.sy * py + inv.ty - 0.5);
        for out in &mut to[y * width + l..y * width + r] {
            let x0 = (u >> 16) as usize;
            let y0 = (v >> 16) as usize;
            if x0 < w - 1 && y0 < h - 1 {
                let (a, c) = src.pair(x0, y0);
                let (d, e) = src.pair(x0, y0 + 1);
                if (a | c | d | e) != 0 {
                    let fx = (u >> 8) as u64 & 255;
                    let fy = (v >> 8) as u64 & 255;
                    let top = interpolate(widen(a), widen(c), fx);
                    let bottom = interpolate(widen(d), widen(e), fx);
                    let pixel = narrow(interpolate(top, bottom, fy));
                    over(
                        out,
                        if factor == 255 {
                            pixel
                        } else {
                            times(pixel, factor)
                        },
                    );
                }
            }
            u += du;
            v += dv;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_colors_round_each_channel_independently() {
        for color in [0, 0x1e127409, 0xff0047fc, 0x019200ff, u32::MAX] {
            let b = !color;
            for t in 0..=256u32 {
                let pixel = narrow(interpolate(widen(color), widen(b), u64::from(t)));
                let expected: [u8; 4] = std::array::from_fn(|i| {
                    let a = u32::from(color.to_le_bytes()[i]);
                    let b = u32::from(b.to_le_bytes()[i]);
                    ((a * (256 - t) + b * t + 128) / 256) as u8
                });
                assert_eq!(pixel.to_le_bytes(), expected);
                if t <= 255 {
                    assert_eq!(
                        times(color, t).to_le_bytes(),
                        color
                            .to_le_bytes()
                            .map(|v| ((u32::from(v) * t + 127) / 255) as u8)
                    );
                }
            }
        }
    }

    #[test]
    fn desktop_pixels_average_premultiplied_rgba_and_swap_red_blue() {
        let mut pix = Pixmap::new(4, 2).unwrap();
        for (i, p) in pix.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *p = [i as u8, 11 * i as u8, 24 * i as u8, 180 + i as u8];
        }
        assert_eq!(downsample(&pix), [60, 28, 3, 183, 108, 50, 5, 185]);
    }

    #[test]
    fn compact_rows_preserve_both_pixels_at_every_sample() {
        let mut pix = Pixmap::new(97, 9).unwrap();
        // Empty rows, single dots on the edges, holes and translucent strokes.
        for (y, span) in [
            (0, 0..1),
            (1, 96..97),
            (3, 20..22),
            (3, 35..45),
            (6, 0..97),
            (8, 56..57),
        ] {
            for x in span {
                let start = (y * 97 + x) * 4;
                pix.data_mut()[start..start + 4].copy_from_slice(&[1, y as u8, x as u8, 105]);
            }
        }
        let brush = Brush::new(&pix);
        assert!(brush.bytes() < brush.weight() / 2);
        assert_eq!(brush.weight(), pix.data().len());
        let rows = pix.data().as_chunks::<4>().0.as_chunks::<97>().0;
        for (y, row) in rows.iter().enumerate() {
            for x in 0..96 {
                let (a, b) = brush.pair(x, y);
                assert_eq!(
                    (a.to_le_bytes(), b.to_le_bytes()),
                    (row[x], row[x + 1]),
                    "at {x},{y}"
                );
            }
        }
    }
}
