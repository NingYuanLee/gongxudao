//! 验证碰撞和球门开合。真实窗口测试只使用 target 下的独立记录。
use super::*;
use crate::pet::glide::Step;
use field::Edge;

/// 导出与原生透明窗口相同的帧。应用内部使用预乘 BGRA。
pub(super) fn write_frame(path: std::path::PathBuf, pix: &tiny_skia::Pixmap) {
    let mut rgba = pix.data().to_vec();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        let alpha = pixel[3] as u32;
        for c in &mut pixel[..3] {
            *c = (u32::from(*c) * 255)
                .checked_div(alpha)
                .unwrap_or(0)
                .min(255) as u8;
        }
    }
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, pix.width(), pix.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&rgba)
        .unwrap();
}

#[test]
fn shot_can_rebound_before_scoring_or_stop_before_reaching_the_gate() {
    let work = RECT {
        left: -600,
        top: 100,
        right: 300,
        bottom: 980,
    };
    let side = 72;
    let gate = Gate::new(work, side, Edge::Left, 380);
    for (speed, expected) in [(280., false), (2400., true)] {
        let mut glide = Glide::launch(
            POINT {
                x: 200,
                y: gate.target.y,
            },
            (speed, 0.),
            1.,
            Tuning {
                strength: 1.,
                damping: 1100.,
                restitution: 0.85,
            },
        )
        .unwrap();
        let mut hit = None;
        let mut walls = 0;
        for _ in 0..70 {
            if !glide.advance_traced(
                0.065,
                1.,
                (side, work),
                Tuning {
                    strength: 1.,
                    damping: 1100.,
                    restitution: 0.85,
                },
                None,
                |s: Step, _| {
                    if let Some((t, precision)) = gate.hit(s) {
                        hit = Some(precision);
                        return Some(crate::pet::glide::Contact::Goal(t));
                    }
                    if s.wall[0] {
                        walls += 1
                    }
                    None
                },
            ) {
                break;
            }
        }
        assert_eq!(hit, expected.then_some(100));
        if expected {
            assert_eq!(walls, 1);
            assert_eq!(glide.position().x, work.left);
        }
    }
}
#[test]
#[ignore = "隔离计分簿和不可见窗口，验证斜向反弹进球只记录一次碰撞"]
fn cuju_glancing_records() {
    use std::ptr::null_mut;
    let root = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    assert!(root.starts_with(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target")));
    let log = root.join("Gongxudao/cuju.log");
    assert!(!log.exists());
    let tune = Tuning {
        strength: 1.,
        damping: 1100.,
        restitution: 0.85,
    };
    let mut checks = 0;
    for scale in [1, 2, 3] {
        let side = 72 * scale;
        let work = RECT {
            left: -720 * scale,
            top: -720 * scale,
            right: 720 * scale,
            bottom: 720 * scale,
        };
        for edge in Edge::STRAIGHT {
            let gate = Gate::new(work, side, edge, (612 * scale) as u32);
            let [x, y] = edge.direction();
            for dir in [-1, 1] {
                for ratio in [10, 24] {
                    let dt = if ratio == 10 { 1. / 60. } else { 0.055 };
                    let pad = (side as f32 * (0.5 - ball::RADIUS)).round() as i32;
                    let along = ((pad + scale) * ratio + 62 * scale) * dir;
                    let at = POINT {
                        x: gate.target.x + along * y - x * scale,
                        y: gate.target.y + along * x - y * scale,
                    };
                    let v = (
                        (1920 / ratio * x - 1920 * y * dir) as f32,
                        (1920 / ratio * y - 1920 * x * dir) as f32,
                    );
                    let mut glide = Glide::launch(at, v, scale as f32, tune).unwrap();
                    let mut shown = Frame::new(5, 0, 0, "cuju");
                    shown.progress = 1.;
                    shown.live[1] = 1.;
                    // 没有 owner，Layer::show 不会把测试窗口显示到桌面。
                    unsafe {
                        let portal = Layer::gate(null_mut(), null_mut(), gate).unwrap();
                        let effects = Effects::new(null_mut(), null_mut(), gate, portal.hwnd);
                        let mut game = Game::new(gate, portal, None, effects);
                        game.launch();
                        let mut outcome = None;
                        for _ in 0..100 {
                            game.tick(dt, &mut None, Some(shown));
                            let (running, goal) =
                                game.advance(&mut glide, dt, scale as f32, side, work, tune);
                            if !running {
                                outcome = goal;
                                break;
                            }
                        }
                        let goal =
                            outcome.unwrap_or_else(|| panic!("{edge:?}, {dir}, {ratio}, {scale}"));
                        assert!(matches!(game.phase, Phase::Sink(_)));
                        assert_eq!(goal.bounces, 1);
                        assert_eq!(goal.points(), goal.accuracy + 5);
                        assert_eq!(goal.grade(), "擦边");
                        assert!(game
                            .advance(&mut glide, dt, scale as f32, side, work, tune)
                            .1
                            .is_none());
                        checks += 1;
                        let sheet = scores::snapshot();
                        assert_eq!(sheet.attempts, checks);
                        assert_eq!(sheet.goals.len() as u64, checks);
                        assert_eq!(sheet.goals.last(), Some(&goal));
                    }
                }
            }
        }
    }
    let text = std::fs::read_to_string(log).unwrap();
    let goals: Vec<_> = text.lines().filter(|l| l.starts_with("G ")).collect();
    assert_eq!(goals.len() as u64, checks);
    assert!(goals.iter().all(|s| s.ends_with(" 1")));
    eprintln!("{checks} 次斜弹，四边双向、三种比例、两种角度。每次均只记一球和一次碰撞。");
}

impl Pet {
    pub(crate) fn test_burrow(&self) -> Option<(POINT, windows_sys::Win32::Foundation::HWND)> {
        let b = self.game.as_ref()?.burrow.as_ref()?;
        Some((b.layer.origin, b.layer.hwnd))
    }
    pub(crate) fn test_gate(&self) -> Option<(POINT, POINT, windows_sys::Win32::Foundation::HWND)> {
        let g = self.game.as_ref()?;
        let [x, y] = g.gate.edge.direction();
        Some((g.gate.target, POINT { x, y }, g.portal.as_ref()?.hwnd))
    }
    pub(crate) unsafe fn test_game_frame(&mut self) -> Option<Frame> {
        self.last_tick = self.started.elapsed().as_secs_f64() - 0.016;
        self.tick_with_cursor(Some(self.last_mouse));
        self.shown
    }
}

#[test]
#[ignore = "导出实装物理的轨迹、各帧时序与接触事件，供检查弯道"]
fn assisted_route_review() {
    let root = std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap());
    let work = RECT {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 760,
    };
    let mut shots = Vec::new();
    for (id, (pos, edge, at, deg, speed)) in [
        ([280, 340], Edge::Right, 268, 0, 1800.),
        ([280, 340], Edge::Right, 268, 30, 1800.),
        ([280, 340], Edge::Right, 268, 80, 1800.),
        ([540, 340], Edge::Right, 268, 180, 1800.),
        ([540, 340], Edge::Right, 268, 157, 2250.),
        ([250, 320], Edge::Right, 268, -135, 2400.),
        ([760, 440], Edge::TopRight, 0, -135, 2100.),
        ([860, 610], Edge::Left, 421, 15, 1750.),
        ([720, 250], Edge::BottomLeft, 0, -42, 2250.),
        ([1160, 570], Edge::Right, 12, -120, 2200.),
        ([620, 35], Edge::Top, 940, -60, 1750.),
        ([590, 480], Edge::Bottom, 540, -90, 1600.),
        ([450, 340], Edge::Right, 268, 120, 82.),
        ([820, 290], Edge::TopLeft, 0, 35, 1800.),
        ([360, 580], Edge::Top, 388, -170, 2100.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut g = Gate::new(work, 72, edge, at);
        g.difficulty = settings::Difficulty::Assist;
        let (sin, cos) = (deg as f32).to_radians().sin_cos();
        let p = POINT {
            x: pos[0],
            y: pos[1],
        };
        let mut glide =
            Glide::launch(p, (cos * speed, sin * speed), 1., Tuning::default()).unwrap();
        let mut f = Flight::default();
        let mut path = Vec::new();
        let mut score = None;
        for i in 0..450 {
            f.tick(1. / 60., None);
            let ev = f.advance(&mut glide, 1. / 60., 1., g, Tuning::default());
            path.push(serde_json::json!([
                glide.precise(),
                glide.velocity(),
                f.angle,
                matches!(ev, Event::Bounce(_))
            ]));
            match ev {
                Event::Score(q) => {
                    score = Some(q);
                    break;
                }
                Event::Stopped => break,
                _ => {}
            }
            assert!(i < 449)
        }
        shots.push(serde_json::json!({"id":id,"origin":pos,"goal":[g.target.x,g.target.y],"deg":deg,"speed":speed,"path":path,"score":score}));
    }
    std::fs::write(root.join("traj.json"), serde_json::to_vec(&shots).unwrap()).unwrap()
}
#[test]
fn assisted_routes_obey_energy_and_gate_contacts_on_every_edge() {
    use settings::Difficulty;
    let mut checked = 0;
    let mut scored = 0;
    for s in [1, 2, 3] {
        let work = RECT {
            left: -1180 * s,
            top: 83 * s,
            right: 436 * s,
            bottom: 960 * s,
        };
        let side = 72 * s;
        let area = ball::rolling_area(work, side);
        for edge in Edge::STRAIGHT.into_iter().chain(Edge::CORNERS) {
            let mut gate = Gate::new(work, side, edge, 362 * s as u32);
            gate.difficulty = Difficulty::Assist;
            for pos in [
                POINT {
                    x: -420 * s,
                    y: 520 * s,
                },
                POINT {
                    x: work.left,
                    y: work.bottom - side,
                },
                gate.target,
            ] {
                for angle in (0..360).step_by(15) {
                    let (dy, dx) = (angle as f32).to_radians().sin_cos();
                    for (speed, damping, dt) in [
                        (82., 4000., 1. / 90.),
                        (710., 0., 0.055),
                        (2500., 2000., 1. / 60.),
                        (1550., 90000., 0.10),
                    ] {
                        let tune = Tuning {
                            strength: 1.,
                            damping,
                            restitution: 0.,
                        };
                        let mut glide =
                            Glide::launch(pos, (dx * speed, dy * speed), s as f32, tune).unwrap();
                        let mut flight = Flight::default();
                        let mut t = 0.;
                        loop {
                            flight.tick(dt, None);
                            let old_speed = glide.velocity();
                            let old_speed = old_speed[0].hypot(old_speed[1]);
                            let prev = glide.precise();
                            let event = flight.advance(&mut glide, dt, s as f32, gate, tune);
                            t += dt;
                            let [x, y] = glide.precise();
                            assert!((area.left as f32 - 0.2..=(area.right - side) as f32 + 0.2)
                                .contains(&x));
                            assert!((area.top as f32 - 0.2..=(area.bottom - side) as f32 + 0.2)
                                .contains(&y));
                            assert!(
                                (prev[0] - x).hypot(prev[1] - y) < s as f32 * 3600. * dt + 1.5,
                                "轨迹跳变 {edge:?}，{angle}，{t}"
                            );
                            let [vx, vy] = glide.velocity();
                            assert!(
                                vx.hypot(vy) <= old_speed + 0.01,
                                "引导意外补速 {edge:?} {angle} {t}"
                            );
                            assert!(
                                t < 8. && flight.angle.is_finite(),
                                "{edge:?} {angle} {speed} {t}"
                            );
                            match event {
                                Event::Stopped => {
                                    assert_eq!(glide.velocity(), [0., 0.]);
                                    checked += 1;
                                    break;
                                }
                                Event::Score(_) => {
                                    let error =
                                        (gate.target.x as f32 - x).hypot(gate.target.y as f32 - y);
                                    assert!(error < side as f32, "门外计分 {edge:?}，{error}");
                                    checked += 1;
                                    scored += 1;
                                    break;
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(checked, 6912);
    assert!(scored > 0 && scored < checked);
    eprintln!(
        "引导路线 {checked} 局，命中 {scored} 局，未进 {} 局",
        checked - scored
    );
}
#[test]
fn assist_follows_the_same_speed_curve_and_can_fall_short() {
    let mut gate = Gate::new(
        RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 760,
        },
        72,
        Edge::Right,
        268,
    );
    let start = POINT {
        x: gate.target.x - 400,
        y: gate.target.y,
    };
    for speed in [82., 200., 800., 1250., 1300., 2300.] {
        let t = Tuning::default();
        let mut guided = Glide::launch(start, (speed, 0.), 1., t).unwrap();
        let mut plain = guided;
        let mut curve = Flight::default();
        let mut line = Flight::default();
        let mut end = false;
        for _ in 0..240 {
            gate.difficulty = settings::Difficulty::Assist;
            let a = curve.advance(&mut guided, 1. / 60., 1., gate, t);
            gate.difficulty = settings::Difficulty::Standard;
            let b = line.advance(&mut plain, 1. / 60., 1., gate, t);
            assert_eq!(std::mem::discriminant(&a), std::mem::discriminant(&b));
            assert!((guided.precise()[0] - plain.precise()[0]).abs() < 0.02);
            assert_eq!(guided.velocity(), plain.velocity());
            let range = speed * speed / (2. * t.damping);
            match a {
                Event::Rolling => continue,
                Event::Stopped => {
                    assert!(range < 400.);
                    assert!((guided.precise()[0] - start.x as f32 - range).abs() < 0.02);
                }
                Event::Score(q) => {
                    assert!(range >= 400.);
                    assert_eq!(q, 100);
                }
                Event::Bounce(_) => panic!("正对洞心不应反弹"),
            }
            end = true;
            break;
        }
        assert!(end);
    }
}

#[test]
fn assisted_turn_changes_heading_without_gaining_or_losing_speed() {
    let mut g = Gate::new(
        RECT {
            left: 0,
            top: 0,
            right: 1750,
            bottom: 1160,
        },
        72,
        Edge::Right,
        410,
    );
    g.difficulty = settings::Difficulty::Assist;
    let p = POINT {
        x: 600,
        y: g.target.y,
    };
    for damping in [0., 2000., 4000.] {
        let t = Tuning {
            damping,
            ..Default::default()
        };
        let mut ball = Glide::launch(p, (0., 1000.), 1., t).unwrap();
        let mut f = Flight::default();
        for i in 1..=30 {
            let event = f.advance(&mut ball, 1. / 60., 1., g, t);
            let [vx, vy] = ball.velocity();
            let expected = (1000. - i as f32 * damping / 60.).max(0.);
            assert!(
                (vx.hypot(vy) - expected).abs() < 0.04,
                "{damping} {i} {vx} {vy}"
            );
            if matches!(event, Event::Stopped) {
                assert!(expected < 0.01);
                break;
            }
            assert!(matches!(event, Event::Rolling));
        }
        assert!(ball.precise()[0] > p.x as f32 && ball.precise()[1] > p.y as f32);
    }
}

#[test]
fn assisted_straight_shots_stay_straight_and_bends_are_continuous() {
    let mut g = Gate::new(
        RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 760,
        },
        72,
        Edge::Right,
        268,
    );
    g.difficulty = settings::Difficulty::Assist;
    let t = Tuning::default();
    for deg in (0..360).step_by(5) {
        let (s, c) = (deg as f32).to_radians().sin_cos();
        let mut glide = Glide::launch(
            POINT {
                x: 480,
                y: g.target.y,
            },
            (2300. * c, 2300. * s),
            1.,
            t,
        )
        .unwrap();
        let mut flight = Flight::default();
        let mut previous = None::<[f32; 2]>;
        for i in 0..250 {
            flight.tick(1. / 60., None);
            match flight.advance(&mut glide, 1. / 60., 1., g, t) {
                Event::Bounce(_) => {
                    previous = None;
                    continue;
                }
                Event::Score(_) | Event::Stopped => break,
                Event::Rolling => {}
            }
            let v = glide.velocity();
            if deg == 0 {
                assert_eq!(glide.position().y, g.target.y)
            }
            if let Some(u) = previous {
                let angle = (v[1] * u[0] - v[0] * u[1])
                    .atan2(v[0] * u[0] + v[1] * u[1])
                    .to_degrees()
                    .abs();
                assert!(angle < 13., "第 {i} 帧突然转了 {angle} 度，离手 {deg} 度");
            }
            previous = Some(v);
        }
    }
}
#[test]
fn gust_matches_the_vane_fixed_force_and_dpi() {
    let mut rng = Random::new();
    let mut angles = std::collections::BTreeSet::new();
    for _ in 0..120 {
        let wind = wind::Wind::new(&mut rng, 720);
        angles.insert(wind.degrees);
        let [x, y] = wind.acceleration();
        assert!((x.hypot(y) - 720.).abs() < 0.001);
    }
    assert!(angles.len() > 40);
    for scale in [1., 1.5, 2., 3.] {
        for degrees in [0, 45, 90, 180, 200, 270, 349] {
            for strength in [0, 720, 4000] {
                let breeze = wind::Wind { degrees, strength }.acceleration();
                let mut flight = Flight::default();
                flight.breeze = breeze;
                let t = Tuning {
                    damping: 0.,
                    ..Tuning::default()
                };
                let mut g = Gate::new(
                    RECT {
                        left: -5000,
                        top: -5000,
                        right: 5000,
                        bottom: 5000,
                    },
                    (scale * 72.) as i32,
                    Edge::Top,
                    100,
                );
                g.difficulty = settings::Difficulty::Challenge;
                let mut glide = Glide::launch(POINT::default(), (1000., 5.), scale, t).unwrap();
                for _ in 0..10 {
                    assert!(matches!(
                        flight.advance(&mut glide, 0.02, scale, g, t),
                        Event::Rolling
                    ))
                }
                for (i, initial) in [1000., 5.].into_iter().enumerate() {
                    assert!(
                        (glide.velocity()[i] / scale - initial - breeze[i] * 0.2).abs() < 0.012
                    );
                    assert!(
                        (glide.precise()[i] / scale - initial * 0.2 - breeze[i] * 0.02).abs()
                            < 0.004
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "在指定审稿目录导出不同风向的原生风向标"]
fn cuju_vane_sheet() {
    let path = std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap());
    let mut sheet = tiny_skia::Pixmap::new(768, 384).unwrap();
    for i in 0..8 {
        let mut tile = tiny_skia::Pixmap::new(192, 192).unwrap();
        wind::Wind {
            degrees: i * 45,
            strength: 720,
        }
        .draw(tile.as_mut())
        .unwrap();
        for p in tile.data_mut().as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        sheet.draw_pixmap(
            (i % 4) as i32 * 192,
            (i / 4) as i32 * 192,
            tile.as_ref(),
            &Default::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
    let output = std::fs::File::create(path.join("wind.png")).unwrap();
    let mut enc = png::Encoder::new(output, sheet.width(), sheet.height());
    enc.set_color(png::ColorType::Rgba);
    let mut writer = enc.write_header().unwrap();
    let mut raw = sheet.data().to_vec();
    for p in raw.as_chunks_mut::<4>().0 {
        if p[3] > 0 {
            let a = p[3];
            for c in &mut p[0..3] {
                *c = ((u16::from(*c) * 255) / u16::from(a)) as u8;
            }
        }
    }
    writer.write_image_data(&raw).unwrap();
}
