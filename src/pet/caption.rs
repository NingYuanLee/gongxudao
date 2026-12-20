//! 序仔透明浮层的灰度字形蒙版。只在生成菜单或计分签时使用，不占用待机画布。
use super::Surface;
use crate::wide;
use std::slice;
use tiny_skia::Pixmap;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};

pub(super) struct Caption {
    mask: Surface,
    height: i32,
    font: HFONT,
    old: HGDIOBJ,
}
impl Drop for Caption {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mask.dc, self.old);
            DeleteObject(self.font);
        }
    }
}
impl Caption {
    pub(super) unsafe fn new(
        width: i32,
        height: i32,
        size: i32,
        weight: i32,
    ) -> Result<Self, String> {
        let mask = Surface::rectangle(width, height)?;
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        if font.is_null() {
            return Err("序仔提示字体不可用".into());
        }
        let old = SelectObject(mask.dc, font);
        SetTextColor(mask.dc, 0xffffff);
        SetBkColor(mask.dc, 0);
        Ok(Self {
            mask,
            height,
            font,
            old,
        })
    }
    pub(super) unsafe fn place(&self, tile: &mut Pixmap, label: &str, x: i32, y: i32, ink: u32) {
        let mask = &self.mask;
        assert_eq!(tile.width(), mask.side as u32);
        let top = (y - self.height / 2).clamp(0, tile.height() as i32 - self.height);
        let n = (mask.side * self.height * 4) as usize;
        std::ptr::write_bytes(mask.bits, 0, n);
        let s = wide(label);
        let mut sz = SIZE::default();
        let len = (s.len() - 1) as i32;
        GetTextExtentPoint32W(mask.dc, s.as_ptr(), len, &mut sz);
        TextOutW(mask.dc, x - sz.cx / 2, y - top - sz.cy / 2, s.as_ptr(), len);
        GdiFlush();
        let rgb = [(ink >> 16) as u8, (ink >> 8) as u8, ink as u8];
        for (m, p) in slice::from_raw_parts(mask.bits, n)
            .as_chunks::<4>()
            .0
            .iter()
            .zip(&mut tile.data_mut().as_chunks_mut::<4>().0[(top * mask.side) as usize..])
        {
            let a = m[2] as u32;
            if a == 0 {
                continue;
            }
            for k in 0..3 {
                p[k] = ((rgb[k] as u32 * a + p[k] as u32 * (255 - a) + 127) / 255) as u8;
            }
            p[3] = (a + (p[3] as u32 * (255 - a) + 127) / 255) as u8;
        }
    }
}
