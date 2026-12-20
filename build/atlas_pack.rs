use std::io::{Cursor, Write};

/// 格子尺寸不再写死：由图宽推出（4 列，每格 width/4），并写进打包头。图集因此可以逐张从 96
/// 换到 256，运行时按头里的尺寸解包，不必和打包器同时切换。
///
/// Each independently compressed cel contains the exact premultiplied BGRA
/// bytes used by the original renderer. Packing happens at build time only.
pub fn pack_png(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = png::Decoder::new(Cursor::new(input))
        .read_info()
        .map_err(|e| e.to_string())?;
    let info = reader.info();
    let channels = match (info.color_type, info.bit_depth) {
        (png::ColorType::Rgba, png::BitDepth::Eight) => 4,
        (png::ColorType::Grayscale, png::BitDepth::Eight) => 1,
        _ => return Err("unsupported animation atlas format".into()),
    };
    let (width, height) = (info.width as usize, info.height as usize);
    let cell = width / 4;
    if cell == 0 || width != cell * 4 || height % cell != 0 {
        return Err("invalid animation atlas dimensions".into());
    }
    let mut raw = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut raw).map_err(|e| e.to_string())?;
    if channels == 4 {
        for pixel in raw.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            let alpha = pixel[3] as u16;
            for c in &mut pixel[..3] {
                *c = ((*c as u16 * alpha + 127) / 255) as u8;
            }
        }
    }
    let count = height / cell * 4;
    let mut offsets = Vec::with_capacity(count + 1);
    let mut payload = Vec::new();
    for id in 0..count {
        offsets.push(payload.len() as u32);
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        for y in 0..cell {
            let start = ((id / 4 * cell + y) * width + id % 4 * cell) * channels;
            encoder
                .write_all(&raw[start..start + cell * channels])
                .map_err(|e| e.to_string())?;
        }
        payload.extend(encoder.finish().map_err(|e| e.to_string())?);
    }
    offsets.push(payload.len() as u32);
    let mut output = Vec::with_capacity(16 + 4 * offsets.len() + payload.len());
    output.extend_from_slice(b"LQA2");
    output.extend_from_slice(&(channels as u32).to_le_bytes());
    output.extend_from_slice(&(count as u32).to_le_bytes());
    output.extend_from_slice(&(cell as u32).to_le_bytes());
    for offset in offsets {
        output.extend_from_slice(&offset.to_le_bytes());
    }
    output.extend(payload);
    Ok(output)
}
