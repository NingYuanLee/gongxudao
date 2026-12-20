//! 只合成测试工作区中的真实图层。透明的测试窗口不显示到用户桌面。
use super::*;
use crate::pet::{
    character::{review_cuju, Frame},
    cuju::{ball::Event, portal::gate_pixels},
    glide::{Glide, Tuning},
};
use std::ptr::null_mut;
use tiny_skia::Pixmap;

#[test]
fn sill_pixels_reach_both_sides_of_each_corner_and_every_straight_edge() {
    let work = RECT {
        left: -2100,
        top: 50,
        right: 200,
        bottom: 1800,
    };
    for e in Edge::STRAIGHT.into_iter().chain(Edge::CORNERS) {
        for side in [72, 90, 108, 144, 180, 216] {
            let gate = Gate::new(work, side, e, 99);
            let n = gate.width() as usize;
            let mut pixels = vec![0; n * n * 4];
            gate_pixels(&mut pixels, gate).unwrap();
            let origin = gate.origin();
            let [x, y] = e.direction();
            let mut touched = [false; 4];
            for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
                if p[3] < 64 {
                    continue;
                }
                let u = origin.x + (i % n) as i32;
                let v = origin.y + (i / n) as i32;
                assert!(
                    (work.left..work.right).contains(&u) && (work.top..work.bottom).contains(&v)
                );
                touched[0] |= u == work.left;
                touched[1] |= u == work.right - 1;
                touched[2] |= v == work.top;
                touched[3] |= v == work.bottom - 1;
            }
            assert_eq!(touched, [x < 0, x > 0, y < 0, y > 0], "{e:?} {side}");
        }
    }
}

fn overlay(desk: &mut Pixmap, layer: &mut Layer, alpha: f32) {
    let p = layer.origin;
    let src = layer.canvas();
    let paint = PixmapPaint {
        opacity: alpha,
        ..Default::default()
    };
    let frame = src.as_ref();
    desk.draw_pixmap(p.x, p.y, frame, &paint, Transform::identity(), None);
}

#[test]
#[ignore = "隔离绘制双侧碰撞，逐帧合成蜷身、残影和撞痕到 GONGXUDAO_ART_CHECK"]
fn cuju_rebound_review() {
    let out = std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap());
    let work = RECT {
        left: 0,
        top: 0,
        right: 680,
        bottom: 336,
    };
    let n = 144;
    let gate = Gate::new(work, n, Edge::Top, 124);
    let tune = Tuning {
        strength: 1.,
        damping: 2000.,
        restitution: 0.78,
    };
    let mut flight = Flight::default();
    let mut effects = Effects::new(null_mut(), null_mut(), gate, null_mut());
    let mut glide = Glide::launch(POINT { x: 104, y: 128 }, (2190., 0.), 2., tune).unwrap();
    let mut frame = Frame::new(5, 0, 0, "cuju");
    frame.live[1] = 1.;
    frame.progress = 1.;
    let mut width = Vec::new();
    let mut seen_trail = false;
    let mut bounces = 0;
    let mut finished = false;
    let mut times = Vec::new();
    let mut desk = Pixmap::new(work.right as u32, work.bottom as u32).unwrap();
    let mut wood = Pixmap::new(gate.width() as u32, gate.width() as u32).unwrap();
    gate_pixels(wood.data_mut(), gate).unwrap();
    let character = unsafe { Surface::new(n).unwrap() };
    review_cuju(n as u32, |paint| {
        for i in 0..=120 {
            let dt = 1. / 60.;
            flight.tick(dt, Some(frame));
            unsafe {
                effects.tick(dt);
            }
            let event = flight.advance(&mut glide, dt, 2., gate, tune);
            match event {
                Event::Bounce(hit) => {
                    bounces += 1;
                    eprintln!("第 {i} 帧碰墙 {:?}，压缩 {:.3}", hit.normal, hit.power[0]);
                    unsafe {
                        effects.impact(hit, bounces as u32).unwrap();
                        assert!(!effects.numbers.is_empty());
                    }
                }
                Event::Stopped => {
                    eprintln!("第 {i} 帧停止");
                    effects.clear();
                    finished = true;
                }
                Event::Rolling => {}
                Event::Score(_) => panic!("横向滚动不应进入顶部洞口"),
            }
            if !finished {
                assert_eq!(effects.walls.iter().flatten().count(), bounces);
            }
            let [x, y] = flight.squash();
            frame.live[..4].copy_from_slice(&[flight.angle, 1., x, y]);
            let pixels = paint(frame);
            let src = PixmapRef::from_bytes(&pixels, n as u32, n as u32).unwrap();
            let mut position = glide.position();
            unsafe {
                std::ptr::copy_nonoverlapping(pixels.as_ptr(), character.bits, pixels.len());
                let now = std::time::Instant::now();
                effects.position(&mut position, &character, &flight, !finished);
                times.push(now.elapsed());
            }
            if let Some(ref mut trail) = effects.trail {
                let canvas = trail.canvas();
                let peak = canvas
                    .as_ref()
                    .data()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| p[3])
                    .max()
                    .unwrap();
                seen_trail |= peak >= 120;
                assert!(peak < 195, "残影盖过了主体");
            }
            let mut lo = n;
            let mut hi = 0;
            for (idx, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
                if p[3] < 36 {
                    continue;
                }
                let x = idx as i32 % n;
                lo = lo.min(x);
                hi = hi.max(x + 1);
            }
            width.push(hi - lo);
            let left = lo + position.x;
            let right = hi + position.x;
            assert!(left >= 0 && right <= work.right);
            match flight.pinned()[0] {
                -1 => assert_eq!(left, 0),
                1 => assert_eq!(right, work.right),
                _ => {}
            }
            desk.fill(Color::from_rgba8(240, 239, 229, 255));
            if !finished {
                let p = gate.origin();
                desk.draw_pixmap(
                    p.x,
                    p.y,
                    wood.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
            for tile in &mut effects.turf.sprigs {
                let opacity = tile.alpha();
                overlay(&mut desk, &mut tile.layer, opacity as f32 / 255.);
            }
            assert!(effects.turf.sprigs.len() <= 15);
            for wall in effects.walls.iter_mut().flatten() {
                overlay(&mut desk, &mut wall.rail, 235. / 255.);
                if let Some(f) = &mut wall.flash {
                    overlay(
                        &mut desk,
                        &mut f.layer,
                        1. - ease((f.age / PULSE - 0.26) / 0.74),
                    );
                }
            }
            if let Some(w) = &mut effects.trail {
                overlay(&mut desk, w, 1.);
            }
            for n in &mut effects.numbers {
                let alpha = n.opacity();
                overlay(&mut desk, &mut n.layer, alpha as f32 / 255.);
            }
            desk.draw_pixmap(
                position.x,
                position.y,
                src,
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            for px in desk.data_mut().as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }
            let file = std::fs::File::create(out.join(format!("roll-{i:03}.png"))).unwrap();
            let mut enc = png::Encoder::new(file, desk.width(), desk.height());
            enc.set_color(png::ColorType::Rgba);
            enc.write_header()
                .unwrap()
                .write_image_data(desk.data())
                .unwrap();
            if finished {
                break;
            }
        }
    });
    times.sort();
    eprintln!(
        "144px 共 {} 帧，宽度 {}–{}，贴边与残影合成 P95 {:?}（隐藏窗口）",
        width.len(),
        width.iter().min().unwrap(),
        width.iter().max().unwrap(),
        times[times.len() * 95 / 100]
    );
    assert!(effects.turf.sprigs.is_empty() && effects.numbers.is_empty());
    assert!(finished && bounces == 2 && seen_trail);
    assert!(width.iter().min().unwrap() * 12 < width.iter().max().unwrap() * 9);
    assert!(effects.walls.iter().all(Option::is_none) && effects.trail.is_none());
}
