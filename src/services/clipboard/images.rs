//! 剪贴板图片的本地存储和按需读取。缩略图随历史快照共享，原图只在保存前或写回时驻留。
use super::{image_size_ok, Thumb, MAX_IMAGE_FILE_BYTES, THUMB_MAX_HEIGHT, THUMB_MAX_WIDTH};
use std::{
    borrow::Cow,
    fs::File,
    hash::{DefaultHasher, Hasher},
    io::{self, Read},
    path::{Path, PathBuf},
};

#[derive(Clone)]
enum Source {
    Pending(Vec<u8>),
    Saved(PathBuf),
}

#[derive(Clone)]
pub struct Png {
    source: Source,
    len: usize,
    fingerprint: u64,
}

fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hash = DefaultHasher::new();
    hash.write(bytes);
    hash.finish()
}

fn read_file(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    if len == 0 || len > limit as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; len as usize];
    file.read_exact(&mut data)?;
    Ok(data)
}

impl From<Vec<u8>> for Png {
    fn from(bytes: Vec<u8>) -> Self {
        Self {
            len: bytes.len(),
            fingerprint: fingerprint(&bytes),
            source: Source::Pending(bytes),
        }
    }
}

impl Png {
    pub(super) fn restore(path: PathBuf, width: u32, height: u32) -> Option<(Self, Thumb)> {
        let bytes = read_file(&path, MAX_IMAGE_FILE_BYTES).ok()?;
        let thumb = preview(
            &bytes,
            width,
            height,
            [THUMB_MAX_WIDTH, THUMB_MAX_HEIGHT],
            || false,
        )
        .ok()?;
        let image = Self {
            len: bytes.len(),
            fingerprint: fingerprint(&bytes),
            source: Source::Saved(path),
        };
        Some((image, thumb))
    }
    pub(super) fn len(&self) -> usize {
        self.len
    }
    pub(super) fn pending(&self) -> Option<&[u8]> {
        match &self.source {
            Source::Pending(data) => Some(data),
            Source::Saved(_) => None,
        }
    }
    pub(super) fn saved(&mut self, path: PathBuf) {
        self.source = Source::Saved(path);
    }
    pub(super) fn filename(&self, id: u64) -> String {
        match &self.source {
            Source::Pending(_) => format!("img-{id}.png"),
            Source::Saved(path) => path.file_name().unwrap().to_string_lossy().into_owned(),
        }
    }
    pub(super) fn read(&self) -> io::Result<Cow<'_, [u8]>> {
        match &self.source {
            Source::Pending(data) => Ok(Cow::Borrowed(data)),
            Source::Saved(path) => {
                let bytes = read_file(path, self.len)?;
                if bytes.len() != self.len || fingerprint(&bytes) != self.fingerprint {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                Ok(Cow::Owned(bytes))
            }
        }
    }
    pub(super) fn same(&self, other: &Self) -> bool {
        if self.len != other.len || self.fingerprint != other.fingerprint {
            return false;
        }
        // 摘要只用来排除不同的图片，合并前仍逐字节核对。
        matches!((self.read(), other.read()), (Ok(a), Ok(b)) if a == b)
    }
}

// 历史文件由本程序以非交错 RGBA8 保存。按行解码，只为双线性取样保留上一行。
pub(super) fn preview(
    data: &[u8],
    width: u32,
    height: u32,
    bounds: [u32; 2],
    cancelled: impl Fn() -> bool,
) -> Result<Thumb, ()> {
    if cancelled() || !image_size_ok(width, height) {
        return Err(());
    }
    let mut reader = png::Decoder::new(data).read_info().map_err(|_| ())?;
    let info = reader.info();
    if (info.width, info.height) != (width, height) {
        return Err(());
    }
    if info.interlaced
        || info.animation_control.is_some()
        || reader.output_color_type() != (png::ColorType::Rgba, png::BitDepth::Eight)
    {
        let (w, h, rgba) = super::decode_png(data)?;
        if (w, h) != (width, height) {
            return Err(());
        }
        return Ok(resample(&rgba, w, h, bounds));
    }
    let mut thumb = blank(width, height, bounds);
    let mut prev = Vec::new();
    let stride = thumb.width as usize * 4;
    let mut ty = 0;
    for y in 0..height as usize {
        if cancelled() {
            return Err(());
        }
        let row = reader.next_row().map_err(|_| ())?.ok_or(())?;
        let current = row.data();
        if current.len() != width as usize * 4 {
            return Err(());
        }
        if thumb.height == height && thumb.width == width {
            thumb.rgba[y * stride..(y + 1) * stride].copy_from_slice(current);
            continue;
        }
        if ty >= thumb.height as usize {
            continue;
        }
        let (top, bottom, fraction) = position(ty, height as usize, thumb.height as usize);
        if y == bottom {
            let first = if top == bottom { current } else { &prev };
            scale_row(
                first,
                current,
                fraction,
                &mut thumb.rgba[ty * stride..(ty + 1) * stride],
            );
            ty += 1;
        }
        if ty < thumb.height as usize && position(ty, height as usize, thumb.height as usize).0 == y
        {
            prev.clear();
            prev.extend_from_slice(current);
        }
    }
    reader.finish().map_err(|_| ())?;
    Ok(thumb)
}
fn blank(width: u32, height: u32, [max_w, max_h]: [u32; 2]) -> Thumb {
    let scale = (max_w as f32 / width as f32)
        .min(max_h as f32 / height as f32)
        .min(1.);
    let width = ((width as f32 * scale).round() as u32).clamp(1, max_w);
    let height = ((height as f32 * scale).round() as u32).clamp(1, max_h);
    Thumb {
        width,
        height,
        rgba: vec![0; (width * height * 4) as usize],
    }
}

fn position(i: usize, from: usize, to: usize) -> (usize, usize, f32) {
    let p = ((i as f32 + 0.5) * from as f32 / to as f32 - 0.5).clamp(0., (from - 1) as f32);
    let low = p.floor() as usize;
    (low, (low + 1).min(from - 1), p - low as f32)
}

pub(super) fn thumbnail(rgba: &[u8], width: u32, height: u32) -> Thumb {
    resample(rgba, width, height, [THUMB_MAX_WIDTH, THUMB_MAX_HEIGHT])
}

fn resample(rgba: &[u8], width: u32, height: u32, bounds: [u32; 2]) -> Thumb {
    if width <= bounds[0] && height <= bounds[1] {
        return Thumb {
            width,
            height,
            rgba: rgba.to_vec(),
        };
    }
    let mut thumb = blank(width, height, bounds);
    let row = |i: usize| &rgba[i * width as usize * 4..(i + 1) * width as usize * 4];
    for (i, line) in thumb
        .rgba
        .chunks_exact_mut(thumb.width as usize * 4)
        .enumerate()
    {
        let (top, bottom, fraction) = position(i, height as usize, thumb.height as usize);
        scale_row(row(top), row(bottom), fraction, line);
    }
    thumb
}

// 与内存中的图片共用同一取样方式。先预乘透明度，插值后再还原直通 RGBA。
fn scale_row(above: &[u8], below: &[u8], fy: f32, output: &mut [u8]) {
    let sample = |rgba: &[u8], x: usize| -> [f32; 4] {
        let index = x * 4;
        let alpha = rgba[index + 3] as f32;
        [
            rgba[index] as f32 * alpha / 255.0,
            rgba[index + 1] as f32 * alpha / 255.0,
            rgba[index + 2] as f32 * alpha / 255.0,
            alpha,
        ]
    };
    let tw = output.len() / 4;
    for tx in 0..tw {
        let (x0, x1, fx) = position(tx, above.len() / 4, tw);
        let p00 = sample(above, x0);
        let p10 = sample(above, x1);
        let p01 = sample(below, x0);
        let p11 = sample(below, x1);
        let mut channels = [0f32; 4];
        for channel in 0..4 {
            let top = p00[channel] + (p10[channel] - p00[channel]) * fx;
            let bottom = p01[channel] + (p11[channel] - p01[channel]) * fx;
            channels[channel] = top + (bottom - top) * fy;
        }
        let alpha = channels[3];
        let index = tx * 4;
        if alpha > 0.0 {
            for i in 0..3 {
                output[index + i] = (channels[i] * 255.0 / alpha).round().clamp(0.0, 255.0) as u8;
            }
            output[index + 3] = alpha.round().clamp(0.0, 255.0) as u8;
        }
    }
}
