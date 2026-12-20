//! Read-only embedded rig. The motion engine receives only numeric controls and internal clip keys.
use super::{
    ink::{Outlines, Pen},
    Frame,
};
use flate2::read::GzDecoder;
use rquickjs::{function::Func, CatchResultExt, Context, Function, Runtime};
use std::io::Read;

const DATA: &[u8] = include_bytes!("../../../assets/character/motion.bin");

fn package() -> Result<&'static [u8], String> {
    DATA.strip_prefix(b"XZV3")
        .ok_or_else(|| "缺少序仔分层数据".to_owned())
}

fn next(data: &mut &'static [u8]) -> Result<&'static [u8], String> {
    let n = u32::from_le_bytes(data.get(..4).ok_or("无效的分层数据")?.try_into().unwrap()) as usize;
    let block = data.get(4..4 + n).ok_or("序仔图层不完整")?;
    *data = &data[4 + n..];
    Ok(block)
}

pub(super) fn window_svg() -> Result<String, String> {
    decode(next(&mut package()?)?)
}

pub(super) fn sections() -> Result<Vec<&'static [u8]>, String> {
    let mut data = package()?;
    next(&mut data)?; // The static frame belongs to the island, including during a temporary show.
    let mut blocks = Vec::new();
    while !data.is_empty() {
        blocks.push(next(&mut data)?);
    }
    if blocks.len() < 2 {
        return Err("缺少序仔原画".into());
    }
    Ok(blocks)
}

pub(super) fn decode(bytes: &[u8]) -> Result<String, String> {
    let mut text = String::new();
    GzDecoder::new(bytes)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    Ok(text)
}

pub(super) struct Drawing {
    pub xml: String,
    pub paths: Outlines,
}
pub(super) struct Engine {
    pen: Pen,
    context: Context,
    _runtime: Runtime,
}

impl Engine {
    pub fn new(block: &[u8]) -> Result<Self, String> {
        let runtime = Runtime::new().map_err(|e| e.to_string())?;
        runtime.set_max_stack_size(1024 * 1024);
        runtime.set_memory_limit(96 * 1024 * 1024);
        let context = Context::full(&runtime).map_err(|e| e.to_string())?;
        let json = decode(block)?;
        let pen = Pen::default();
        context.with(|ctx| {
            let load = || -> rquickjs::Result<()> {
                ctx.globals()
                    .set("nativeCurve", Func::from(super::geometry::curve))?;
                ctx.globals()
                    .set("nativeLinks", Func::from(super::ink::links))?;
                ctx.globals()
                    .set("nativePlace", Func::from(super::geometry::place))?;
                ctx.globals()
                    .set("nativeOutside", Func::from(super::geometry::outside))?;
                let paths = pen.clone();
                ctx.globals().set(
                    "nativeInk",
                    Func::from(move |coords, values| paths.ink(coords, values)),
                )?;
                let marks = pen.clone();
                ctx.globals().set(
                    "nativeMark",
                    Func::from(move |a, b, values| marks.marking(a, b, values)),
                )?;
                ctx.globals()
                    .set("nativeBend", Func::from(super::geometry::bend))?;
                ctx.globals().set("rigData", json)?;
                ctx.eval::<(), _>(include_str!("nodes.js"))?;
                ctx.eval::<(), _>("XzEmbedded.init(rigData);delete globalThis.rigData;void 0")?;
                ctx.eval::<(), _>(include_str!(concat!(env!("OUT_DIR"), "/motion.js")))?;
                ctx.eval::<(), _>(include_str!("player.js"))
            };
            load()
                .catch(&ctx)
                .map_err(|e| format!("装配序仔动作失败 {e}"))
        })?;
        Ok(Self {
            context,
            pen,
            _runtime: runtime,
        })
    }
    #[cfg(test)]
    pub fn memory(&self) -> i64 {
        self._runtime.memory_usage().memory_used_size
    }
    #[cfg(test)]
    pub fn collect(&self) {
        self._runtime.run_gc();
    }
    #[cfg(test)]
    pub fn stats(&self) -> (i64, i64, i64, i64, i64) {
        let m = self._runtime.memory_usage();
        (
            m.malloc_size,
            m.memory_used_size,
            m.obj_count,
            m.array_count,
            m.fast_array_elements,
        )
    }
    pub fn frame(&self, f: &Frame) -> Result<Drawing, String> {
        let svg = self.context.with(|ctx| {
            let draw = || -> rquickjs::Result<String> {
                let func: Function = ctx.globals().get("drawCharacter")?;
                let mut live = Vec::with_capacity(17);
                live.extend(f.live);
                if f.crossing() {
                    live.extend(f.bearing);
                } else if let Some(step) = f.stride {
                    live.extend([step.foot[0], step.foot[1], step.weight]);
                } else if f.mode == 0
                    && (matches!(f.clip, "peek" | "transition")
                        || (f.clip == "stand" && f.face > 0))
                {
                    use crate::config::follow::Motion::*;
                    live.extend([Blink, LeftEar, RightEar, Tuft, Tail].map(|m| {
                        if f.motions.enabled(m) {
                            1.
                        } else {
                            0.
                        }
                    }));
                }
                func.call((
                    vec![f.mode as i32, f.from, f.to, f.face, f.ends as i32],
                    f.clip,
                    f.tucked,
                    f.progress,
                    live,
                ))
            };
            draw()
                .catch(&ctx)
                .map_err(|e| format!("序仔 {} {}→{} {} {e}", f.mode, f.from, f.to, f.clip))
        });
        let paths = self.pen.take();
        svg.map(|xml| Drawing { xml, paths })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arm_paths_match_the_viewer_through_a_pedal_cycle() {
        let data = sections().unwrap();
        let a = Engine::new(data[0]).unwrap();
        let b = Engine::new(data[0]).unwrap();
        b.context
            .with(|ctx| ctx.eval::<(), _>("delete XzEmbedded.bend; void 0").unwrap());
        let mut frame = Frame::new(4, 31, 31, "cycleA");
        for phase in [0., 0.15, 0.42, 0.6, 0.87, 1.] {
            frame.progress = phase;
            let fast = a.frame(&frame).unwrap();
            let reference = b.frame(&frame).unwrap();
            assert!(fast.xml == reference.xml, "arm paths differ at t={phase}");
        }
    }

    #[test]
    fn flex_rounds_signed_half_steps_like_math_round() {
        let d = super::super::geometry::bend(
            "M-1.125 1.125L-0.001 -0.001Z".to_string(),
            vec![1., 1., 0., 1., 0.],
        )
        .unwrap();
        assert_eq!(d, "M-1.12 1.13 L0 0 Z");
    }

    #[test]
    fn evicted_sources_rebuild_identically() {
        let sections = sections().unwrap();
        let engine = Engine::new(sections[0]).unwrap();
        engine.context.with(|ctx| {
            let ok = ctx
                .eval::<bool, _>(
                    r#"
                (()=>{
                    const art=XzEmbedded.rig.art;
                    const first=art[0].el;
                    const xml=first.xml();
                    for(const part of art) {
                        if(!part.el.firstElementChild)return false;
                    }
                    return art[0].el!==first && art[0].el.xml()===xml;
                })()
            "#,
                )
                .catch(&ctx)
                .unwrap();
            assert!(ok);
        });
    }

    #[test]
    fn compact_contours_preserve_mirror_width_inset_and_tail_limits() {
        let sections = sections().unwrap();
        let engine = Engine::new(sections[0]).unwrap();
        engine.context.with(|ctx| {
            let ok = ctx
                .eval::<bool, _>(
                    r#"
                (()=>{
                    const art={ring:new Float64Array([1,2,2,.25,4,5,1,-.5])};
                    const p=XzEmbedded.place(0,"tail",art,[-2,0,0,2,14,2]);
                    const pts=XzMotion.points(p);
                    const m=[1,0,0,1,0,0],box=[6,6,594,566];
                    return JSON.stringify(pts)==="[[12,6,4,0.5],[6,12,2,-1]]" &&
                        p.l===6 && p.r===12 && p.t===6 && p.b===12 &&
                        !XzEmbedded.outside(p.pts,m,box) &&
                        XzEmbedded.outside(p.pts,[1,0,0,1,-.01,0],box);
                })()
            "#,
                )
                .catch(&ctx)
                .unwrap();
            assert!(ok);
        });
    }
}
