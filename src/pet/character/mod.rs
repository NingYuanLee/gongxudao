//! Native desktop playback of the character's layered SVGs and the authored motion tracks.
mod composite;
mod engine;
mod geometry;
mod ink;
pub(crate) mod menu;
mod paint;
mod playback;
mod render;
mod worker;
pub(crate) use playback::{choices, Choice, Expression, Playback};
pub(crate) use render::paint_decoration;
pub(crate) use worker::Worker;

/// World position and the paired foot offsets travel through the renderer together.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stride {
    pub origin: [i32; 2],
    pub foot: [f32; 2],
    pub weight: f32,
}

/// 回家时的位置与转角必须来自同一张已绘制的角色帧。
#[derive(Clone, Copy, Debug)]
pub(crate) struct HomeStep {
    pub origin: [i32; 2],
    pub phase: f32,
    pub opening: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    pub mode: u8,
    pub from: i32,
    pub to: i32,
    pub clip: &'static str,
    pub face: i32,
    pub motions: crate::config::follow::Motions,
    pub ends: u8,
    pub progress: f32,
    pub live: [f32; 12],
    pub tucked: bool,
    /// Direction from the sill to the landing. The return script reverses it.
    pub bearing: [f32; 2],
    pub stride: Option<Stride>,
    pub home: Option<HomeStep>,
    /// 已交付画面的独立横纵缩放，不改变姿态计算、碰撞范围或落脚点。
    pub zoom: [f32; 2],
}
impl Frame {
    pub(crate) fn new(mode: u8, from: i32, to: i32, clip: &'static str) -> Self {
        Self {
            mode,
            from,
            to,
            clip,
            face: -1,
            motions: Default::default(),
            ends: 3,
            progress: 0.,
            live: [0.; 12],
            tucked: false,
            bearing: [1., 0.],
            stride: None,
            home: None,
            zoom: [1.; 2],
        }
    }
}

#[cfg(test)]
mod tests;

/// 与序仔捧信时的手臂、信封、毛发和铃铛同一帧。只在第一次打开对话时装配。
pub(crate) fn letter_portrait(core: u32) -> Result<(u32, Vec<u8>), String> {
    let data = engine::sections()?;
    let e = engine::Engine::new(data[0])?;
    let bank = engine::decode(data[1])?;
    let doc = roxmltree::Document::parse(&bank).map_err(|e| e.to_string())?;
    let mut renderer = render::Renderer::new(&doc, &data[2..]);
    let mut f = Frame::new(1, 0, 0, "letter");
    f.progress = 4. / 30.;
    Ok((
        f.surface_side(core),
        renderer.paint(&f, &e.frame(&f)?, core)?,
    ))
}

/// The wooden frame belongs to the island's surface. The pet window stays transparent around
/// the moving figure so Windows routes dragging the frame to the island.
pub(crate) fn window_pixels(side: u32) -> Result<Vec<u8>, String> {
    scenery_pixels(side, engine::window_svg()?)
}

/// 编译时嵌入的分层道具共用小窗的 44 单位坐标系和水彩合成器。
pub(super) fn scenery_pixels(side: u32, xml: String) -> Result<Vec<u8>, String> {
    let drawing = engine::Drawing {
        xml,
        paths: Default::default(),
    };
    let bank = roxmltree::Document::parse("<svg/>").unwrap();
    let mut frame = Frame::new(0, 0, 0, "stand");
    frame.tucked = true;
    render::Renderer::new(&bank, &[]).paint(&frame, &drawing, side)
}

#[cfg(test)]
pub(super) fn review_cuju(side: u32, mut visit: impl FnMut(&mut dyn FnMut(Frame) -> Vec<u8>)) {
    let data = engine::sections().unwrap();
    let engine = engine::Engine::new(data[0]).unwrap();
    let bank = engine::decode(data[1]).unwrap();
    let doc = roxmltree::Document::parse(&bank).unwrap();
    let mut renderer = render::Renderer::new(&doc, &data[2..]);
    visit(&mut |f| {
        renderer
            .paint(&f, &engine.frame(&f).unwrap(), side)
            .unwrap()
    });
}

/// 预览与主岛使用同一份分层 SVG，不在窗口绘制回调里初始化动画引擎。
pub(crate) fn tucked_pixels(side: u32) -> Result<Vec<u8>, String> {
    let data = engine::sections()?;
    let e = engine::Engine::new(data[0])?;
    let bank = engine::decode(data[1])?;
    let doc = roxmltree::Document::parse(&bank).map_err(|e| e.to_string())?;
    let mut renderer = render::Renderer::new(&doc, &data[2..]);
    let mut f = Frame::new(0, 0, 0, "stand");
    f.tucked = true;
    renderer.paint(&f, &e.frame(&f)?, side)
}

#[cfg(test)]
pub(crate) fn tucked_front(side: usize) -> Vec<u8> {
    tucked_pixels(side as u32).unwrap()
}
