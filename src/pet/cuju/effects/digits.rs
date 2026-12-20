//! 每次有效反弹只绘制一个水平数字。预先描边，逐帧只移动透明窗口。
use super::*;
use crate::pet::caption::Caption;

pub(super) struct Number {
    pub layer: Layer,
    start: POINT,
    delta: i32,
    age: f32,
}
impl Number {
    pub unsafe fn new(
        owner: HWND,
        pet: HWND,
        gate: Gate,
        hit: Impact,
        number: u32,
    ) -> Result<Self, String> {
        let r = gate.work;
        let scale = gate.side as f32 / FREE_SIDE as f32;
        let px = |v: f32| (v * scale).round() as i32;
        let label = number.to_string();
        let w = px(15. + 17. * label.len() as f32).min(r.right - r.left);
        let h = px(35.).min(r.bottom - r.top);
        let p = hit.center;
        let side = if p.x < (r.left + r.right) / 2 { 1 } else { -1 };
        let above = p.y - r.top > px(99.);
        let dy = if above { -1 } else { 1 };
        let (dx, offset) = if hit.normal[0] != 0 {
            (0, px(53.))
        } else {
            (side * px(55.), px(7.))
        };
        let x = (p.x + dx - w / 2).clamp(r.left, r.right - w);
        let y = (p.y + dy * offset - h / 2).clamp(r.top, r.bottom - h);
        let delta = (y + dy * px(19.)).clamp(r.top, r.bottom - h) - y;
        let mut layer = Layer::overlay(
            owner,
            pet,
            RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            "序仔 · 碰撞次数",
        )?;
        let mut digits = tiny_skia::Pixmap::new(w as u32, h as u32).ok_or("碰撞数字尺寸无效")?;
        let brush = Caption::new(w, h, px(24.), 800)?;
        for i in 0..12 {
            let angle = std::f32::consts::TAU * i as f32 / 12.;
            brush.place(
                &mut digits,
                &label,
                w / 2 + px(2.15 * angle.cos()),
                h / 2 + px(2.15 * angle.sin()),
                0x324217,
            );
        }
        brush.place(&mut digits, &label, w / 2, h / 2, 0x73e1ff);
        layer.canvas().data_mut().copy_from_slice(digits.data());
        layer.show(255);
        Ok(Self {
            layer,
            start: POINT { x, y },
            delta,
            age: 0.,
        })
    }
    pub fn opacity(&self) -> u8 {
        ((1. - ease((self.age - 0.54) / 0.29)) * 255.).round() as u8
    }
    pub unsafe fn tick(&mut self, dt: f32) -> bool {
        self.age += dt;
        if self.age >= 0.83 {
            return false;
        }
        let rise = 1. - (1. - (self.age / 0.66).min(1.)).powi(3);
        self.layer.move_to(POINT {
            x: self.start.x,
            y: self.start.y + (self.delta as f32 * rise).round() as i32,
        });
        self.layer.show(self.opacity())
    }
}
