//! 每局一次的随机风向。指针与积分使用同一角度，切屏或移动鼠标不改变风力。
use super::{field::Gate, ink::Stroke, portal::Layer, Random};
use tiny_skia::{PixmapMut, Transform};
use windows_sys::Win32::Foundation::{HWND, RECT};
const ART: &str = include_str!("../../../art/original/character/review/cuju-wind.svg");

#[derive(Clone, Copy, Debug)]
pub(super) struct Wind {
    pub degrees: u16,
    pub strength: u32,
}
impl Wind {
    pub fn new(random: &mut Random, strength: u32) -> Self {
        Self {
            degrees: (random.next() % 360) as u16,
            strength,
        }
    }
    pub fn acceleration(self) -> [f32; 2] {
        let (s, c) = (self.degrees as f32).to_radians().sin_cos();
        [c, s].map(|v| {
            if v.abs() < 1e-6 {
                0.
            } else {
                v * self.strength as f32
            }
        })
    }
    pub fn draw(self, mut canvas: PixmapMut) -> Result<(), String> {
        let svg = roxmltree::Document::parse(ART).map_err(|e| e.to_string())?;
        let s = canvas.width() as f32 / 96.;
        for group in svg
            .root_element()
            .children()
            .filter(|n| n.has_tag_name("g"))
        {
            let mut tr = Transform::identity();
            let vane = group.attribute("id") == Some("vane");
            if vane {
                tr = tr
                    .post_translate(-48., -48.)
                    .post_rotate(self.degrees as f32)
                    .post_translate(48., 48.);
            }
            let alpha = if self.strength == 0 && vane { 0. } else { 1. };
            for path in group.children().filter(|n| n.has_tag_name("path")) {
                Stroke::from(path).draw(&mut canvas, tr.post_scale(s, s), alpha)
            }
        }
        Ok(())
    }
    pub unsafe fn layer(self, owner: HWND, pet: HWND, g: Gate) -> Result<Layer, String> {
        let w = g.work;
        let side = (g.side * 86 / crate::pet::FREE_SIDE)
            .max(36)
            .min((w.right - w.left).min(w.bottom - w.top).max(1));
        let left = w.left + (w.right - w.left - side) / 2;
        let top = w.top + (w.bottom - w.top - side) / 2;
        let mut layer = Layer::overlay(
            owner,
            pet,
            RECT {
                left,
                top,
                right: left + side,
                bottom: top + side,
            },
            "序仔 · 挑战风向",
        )?;
        self.draw(layer.canvas())?;
        layer.show(242);
        Ok(layer)
    }
}
