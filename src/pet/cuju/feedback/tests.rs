//! 进球提示的定位、实际字形与原生逐帧审稿。只用合成记录和工作区。
use super::*;
use crate::pet::{cuju::portal::gate_pixels, scale, Pet};

impl Pet {
    pub(crate) fn test_result(&self) -> Option<HWND> {
        Some(self.score_feedback.as_ref()?.layer.hwnd)
    }
    pub(crate) unsafe fn test_expire_result(&mut self) {
        if let Some(fx) = &mut self.score_feedback {
            fx.start -= std::time::Duration::from_secs(3);
        }
        self.tick_with_cursor(None);
    }
}

const EDGES: [Edge; 8] = [
    Edge::Bottom,
    Edge::Left,
    Edge::Right,
    Edge::Top,
    Edge::BottomLeft,
    Edge::TopLeft,
    Edge::TopRight,
    Edge::BottomRight,
];

fn goal(accuracy: u8, bounces: u32) -> Goal {
    Goal {
        shot: 1,
        time: String::new(),
        accuracy,
        bounces,
    }
}
fn sample(dpi: u32, edge: Edge) -> Gate {
    let side = scale(FREE_SIDE, dpi);
    let work = RECT {
        left: 0,
        top: 0,
        right: scale(266, dpi),
        bottom: scale(246, dpi),
    };
    let length = if matches!(edge, Edge::Bottom | Edge::Top) {
        work.right
    } else {
        work.bottom
    };
    Gate::new(work, side, edge, ((length - 3 * side) / 2) as u32)
}

#[test]
fn score_stays_on_screen_and_clears_island() {
    for dpi in [96, 120, 144, 168, 192, 216, 240, 288] {
        let side = scale(FREE_SIDE, dpi);
        for edge in EDGES {
            for (w, h) in [(1280, 720), (340, 290), (180, 130)] {
                let work = RECT {
                    left: -w,
                    top: -80,
                    right: 0,
                    bottom: h - 80,
                };
                for pick in [0, 1, 155, u32::MAX] {
                    let gate = Gate::new(work, side, edge, pick);
                    let l = Layout::new(gate, RECT::default(), 226., 44.);
                    let b = l.bounds;
                    assert!(
                        work.left <= b.left
                            && b.right <= work.right
                            && work.top <= b.top
                            && b.bottom <= work.bottom
                    );
                    assert!(l.tag.x >= 0 && l.tag.x + l.width <= b.right - b.left);
                    for i in 0..=62 {
                        let y = l.tag_y(i as f32 / HZ);
                        assert!(
                            y >= 0 && y + l.height <= b.bottom - b.top,
                            "{edge:?} {dpi} {w}x{h} frame {i}"
                        );
                    }
                    if w == 1280 {
                        assert_eq!(l.below, edge.direction()[1] == -1);
                        let cx = gate.target.x + gate.side / 2;
                        let x = b.left + l.tag.x;
                        assert!(
                            (x..=x + l.width).contains(&cx),
                            "计分签偏离了洞口 {edge:?} {dpi}"
                        );
                    }
                }
            }
        }
    }
    let gate = Gate::new(
        RECT {
            left: 0,
            top: 0,
            right: 1040,
            bottom: 720,
        },
        72,
        Edge::Bottom,
        400,
    );
    let island = RECT {
        left: 340,
        top: 540,
        right: 705,
        bottom: 625,
    };
    let l = Layout::new(gate, island, 226., 44.);
    let x = l.bounds.left + l.tag.x;
    let y = l.bounds.top + l.tag.y;
    assert!(
        x + l.width <= island.left
            || x >= island.right
            || y + l.height + 16 <= island.top
            || y - 9 >= island.bottom
    );
}

#[test]
fn score_uses_each_record_and_draws_burst_once() {
    unsafe {
        let gate = sample(144, Edge::Bottom);
        let make = |a, b| Art::new(gate, RECT::default(), &goal(a, b)).unwrap();
        let art = make(100, 0);
        assert_eq!(art.sparks.len(), 9);
        assert!(art.sparks.iter().all(|s| !s.paths.is_empty()));
        let part = |art: &Art, x: i32, w: i32| {
            let s = art.layout.scale;
            let area = tiny_skia::IntRect::from_xywh(
                (x as f32 * s) as i32,
                (8. * s) as i32,
                (w as f32 * s) as u32,
                (25. * s) as u32,
            )
            .unwrap();
            art.plate.clone_rect(area).unwrap().take()
        };
        let mut last = None;
        for a in [0, 34, 35, 64, 65, 89, 90, 100] {
            let next = make(a, 0);
            let grade = part(&next, 38, 34);
            let points = part(&next, 75, 63);
            if let Some((old_grade, old_points)) = last {
                assert_eq!(grade != old_grade, matches!(a, 35 | 65 | 90));
                assert!(points != old_points);
            }
            last = Some((grade, points));
        }
        let banked = make(90, 2);
        assert!(part(&art, 38, 100) == part(&banked, 38, 100));
        assert!(part(&art, 144, 72) != part(&banked, 144, 72));
        assert!(part(&make(90, 3), 144, 72) != part(&banked, 144, 72));
        let b = art.layout.bounds;
        let mut canvas = Pixmap::new((b.right - b.left) as u32, (b.bottom - b.top) as u32).unwrap();
        let mut frame = |t| {
            art.draw(canvas.as_mut(), t);
            canvas
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] != 0)
                .count()
        };
        assert!(frame(0.25) > frame(1.));
        assert_eq!(frame(END_BURST), frame(FADE));
    }
}

#[test]
#[ignore = "在 GONGXUDAO_ART_CHECK 下导出四边、四角实际计分字形、木窗与星芒"]
fn cuju_score_review() {
    let out = std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap());
    for dpi in [96, 144, 216, 288] {
        let mut cost = std::time::Duration::ZERO;
        let mut count = 0;
        for (edge, score) in EDGES.into_iter().zip([100, 78, 52, 16].into_iter().cycle()) {
            let gate = sample(dpi, edge);
            let hits = edge.turns() as u32;
            let art = unsafe {
                Art::new(
                    gate,
                    RECT::default(),
                    &goal(score - hits.min(2) as u8 * 5, hits),
                )
                .unwrap()
            };
            let n = gate.width() as u32;
            let mut wood = Pixmap::new(n, n).unwrap();
            gate_pixels(wood.data_mut(), gate).unwrap();
            let b = art.layout.bounds;
            let mut result =
                Pixmap::new((b.right - b.left) as u32, (b.bottom - b.top) as u32).unwrap();
            let mut desk = Pixmap::new(gate.work.right as u32, gate.work.bottom as u32).unwrap();
            for i in 0..=62 {
                let t = i as f32 / HZ;
                let start = Instant::now();
                art.draw(result.as_mut(), t);
                cost += start.elapsed();
                count += 1;
                if dpi == 288 && edge == Edge::Right && std::env::var_os("GONGXUDAO_FILM").is_some()
                {
                    use super::super::tests::write_frame;
                    if i == 0 {
                        write_frame(out.join("goal.png"), &wood);
                    }
                    write_frame(out.join(format!("points-{i:02}.png")), &result);
                }
                if ![1, 5, 9, 15, 33, 54, 62].contains(&i) {
                    continue;
                }
                let bg = if matches!(
                    edge,
                    Edge::Bottom | Edge::Right | Edge::BottomLeft | Edge::TopRight
                ) {
                    [243, 241, 232]
                } else {
                    [58, 46, 37]
                };
                desk.fill(Color::from_rgba8(bg[0], bg[1], bg[2], 255));
                let p = gate.origin();
                let mut place = |x, y, layer: &Pixmap, opacity| {
                    let paint = PixmapPaint {
                        opacity,
                        ..Default::default()
                    };
                    desk.draw_pixmap(x, y, layer.as_ref(), &paint, Transform::identity(), None);
                };
                place(
                    p.x,
                    p.y,
                    &wood,
                    1. - ease((t / super::super::FALL - 0.6) / 0.4),
                );
                place(
                    b.left,
                    b.top,
                    &result,
                    1. - ease((t - FADE) / (SECONDS - FADE)),
                );
                for px in desk.data_mut().as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                }
                let name = format!("{edge:?}-{dpi}-{i}.png").to_lowercase();
                let mut png = png::Encoder::new(
                    std::fs::File::create(out.join(name)).unwrap(),
                    desk.width(),
                    desk.height(),
                );
                png.set_color(png::ColorType::Rgba);
                png.write_header()
                    .unwrap()
                    .write_image_data(desk.data())
                    .unwrap();
            }
        }
        eprintln!(
            "四边四角 {dpi} DPI 飘分重绘平均 {:?}，{count} 帧（不含窗口提交）",
            cost / count
        );
    }
}
