//! 位图对照测试使用的分帧压缩图集。正式版的序仔只装配分层矢量。
use std::io::Read;

/// Read-only, independently compressed frames backed by the executable.
/// Only the requested frame is expanded; no full RGBA atlas is resident.
pub struct PackedAtlas {
    bytes: &'static [u8],
    channels: usize,
    count: usize,
    cell: usize,
    payload: usize,
}

impl PackedAtlas {
    pub fn load(bytes: &'static [u8], channels: usize, count: usize) -> Result<Self, String> {
        let payload = 16 + 4 * (count + 1);
        if bytes.len() < payload
            || &bytes[..4] != b"LQA2"
            || Self::word(bytes, 4) != channels
            || Self::word(bytes, 8) != count
        {
            return Err("序仔的压缩动画图集格式不正确。".into());
        }
        let cell = Self::word(bytes, 12);
        if cell == 0 || cell > 4096 {
            return Err("序仔的动画图集格子尺寸不正确。".into());
        }
        let atlas = Self {
            bytes,
            channels,
            count,
            cell,
            payload,
        };
        let mut previous = 0;
        for index in 0..=count {
            let offset = Self::word(bytes, 16 + index * 4);
            if offset < previous || offset > bytes.len() - payload || (index == 0 && offset != 0) {
                return Err("序仔的动画帧索引不正确。".into());
            }
            previous = offset;
        }
        Ok(atlas)
    }

    fn word(bytes: &[u8], offset: usize) -> usize {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize
    }

    pub fn unpack(&self, id: usize, channels: usize) -> Vec<u8> {
        assert!(
            id < self.count && channels == self.channels,
            "invalid embedded animation frame"
        );
        let start = self.payload + Self::word(self.bytes, 16 + id * 4);
        let end = self.payload + Self::word(self.bytes, 20 + id * 4);
        let mut decoder = flate2::read::ZlibDecoder::new(&self.bytes[start..end]);
        // 解包成 (格子 + 2) 见方的缓冲，四周各留 1 像素，双线性采样时边缘不会夹到内核上。
        // 缓冲边长取 max(192, 格子 + 2)：96 格的图集与旧行为逐字节一致，256 格时自动变 258。
        let side = (self.cell + 2).max(192);
        let mut tile = vec![0; side * side * channels];
        for y in 0..self.cell {
            let dst = ((y + 1) * side + 1) * channels;
            decoder
                .read_exact(&mut tile[dst..dst + self.cell * channels])
                .expect("valid build-time animation data");
        }
        tile
    }

    /// 一格的像素边长。帧在 192 单位的世界里摆放，换算比例由它决定。
    pub fn cell(&self) -> usize {
        self.cell
    }
}

#[cfg(test)]
#[path = "../../build/atlas_pack.rs"]
pub(super) mod pack;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_frames_preserve_pixels_and_padding_exactly() {
        for channels in [1, 4] {
            let cell = 96usize;
            let (width, height) = (cell * 4, cell * 2);
            let mut raw = vec![0u8; width * height * channels];
            for (i, pixel) in raw.chunks_exact_mut(channels).enumerate() {
                for (c, value) in pixel.iter_mut().enumerate() {
                    *value = (i * 13 + c * 71) as u8;
                }
            }
            let mut png = Vec::new();
            let mut encoder = png::Encoder::new(&mut png, width as u32, height as u32);
            encoder.set_color(if channels == 4 {
                png::ColorType::Rgba
            } else {
                png::ColorType::Grayscale
            });
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&raw)
                .unwrap();
            let bytes = Box::leak(pack::pack_png(&png).unwrap().into_boxed_slice());
            let atlas = PackedAtlas::load(bytes, channels, 8).unwrap();
            if channels == 4 {
                for p in raw.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                    let alpha = p[3] as u16;
                    for c in &mut p[..3] {
                        *c = ((*c as u16 * alpha + 127) / 255) as u8;
                    }
                }
            }
            let side = (cell + 2).max(192);
            assert_eq!(atlas.cell(), cell);
            for id in 0..8 {
                let tile = atlas.unpack(id, channels);
                for y in 0..side {
                    for x in 0..side {
                        let actual =
                            &tile[(y * side + x) * channels..(y * side + x + 1) * channels];
                        if (1..1 + cell).contains(&x) && (1..1 + cell).contains(&y) {
                            let src = ((id / 4 * cell + y - 1) * width + id % 4 * cell + x - 1)
                                * channels;
                            assert_eq!(actual, &raw[src..src + channels]);
                        } else {
                            assert!(actual.iter().all(|&v| v == 0));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn rejects_invalid_frame_index_tables() {
        assert!(PackedAtlas::load(b"LQA2", 4, 1).is_err());
        let invalid = Box::leak(
            [
                b"LQA2".as_slice(),
                &4u32.to_le_bytes(),
                &1u32.to_le_bytes(),
                &96u32.to_le_bytes(),
                &0u32.to_le_bytes(),
                &999u32.to_le_bytes(),
            ]
            .concat()
            .into_boxed_slice(),
        );
        assert!(PackedAtlas::load(invalid, 4, 1).is_err());
    }
}
