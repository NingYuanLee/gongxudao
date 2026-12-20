//! Reproducible memory and pixel checks at 225% and 250% scaling. Run alone in a release test process.
use super::{engine, Frame, Instant};
use crate::pet::character::{choices, render::Renderer};
use std::hash::{DefaultHasher, Hasher};
use windows_sys::Win32::System::{
    ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
    Threading::GetCurrentProcess,
};
const MIB: f64 = 1048576.;

fn counters() -> PROCESS_MEMORY_COUNTERS_EX {
    let mut m = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    unsafe {
        assert_ne!(
            K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                m.cb
            ),
            0
        );
    }
    m
}
fn report(tag: &str, e: Option<&engine::Engine>, r: Option<&Renderer>) {
    let m = counters();
    let (count, stamps, layers) = r.map_or((0, 0, 0), Renderer::footprint);
    let (allocated, live, objects, arrays, elements) =
        e.map_or((0, 0, 0, 0, 0), engine::Engine::stats);
    eprintln!("{tag:>12} priv {:6.1} peak {:6.1} JS {:5.1}/{:5.1} objects {objects} arrays {arrays}/{elements} paints {count}/{:.2} layers {:.2}",
        m.PrivateUsage as f64/MIB,m.PeakPagefileUsage as f64/MIB,
        live as f64/MIB,allocated as f64/MIB,stamps as f64/MIB,layers as f64/MIB);
}

#[test]
#[ignore = "profile repeated turns and activities without other tests running"]
fn character_memory_profile() {
    report("boot", None, None);
    let data = engine::sections().unwrap();
    let engine = engine::Engine::new(data[0]).unwrap();
    let e = &engine;
    report("motion", Some(e), None);
    let bank = engine::decode(data[1]).unwrap();
    let doc = roxmltree::Document::parse(&bank).unwrap();
    let mut renderer = Renderer::new(&doc, &data[2..]);
    let r = &mut renderer;
    report("art", Some(e), Some(r));
    let folder = std::env::var_os("GONGXUDAO_ART_CHECK").map(std::path::PathBuf::from);
    let mut checks = Vec::new();
    let mut run = |r: &mut Renderer, f: Frame| {
        let start = Instant::now();
        let drawing = e.frame(&f).unwrap();
        let js = start.elapsed();
        let core = if f.tucked { 99 } else { 162 };
        let pixels = r.paint(&f, &drawing, core).unwrap();
        let paint = start.elapsed() - js;
        assert!(pixels.iter().any(|v| *v > 200));
        let mut hash = DefaultHasher::new();
        hash.write(&pixels);
        if let Some(folder) = &folder {
            super::save(
                folder.join(format!("frame-{:04}.png", checks.len())),
                pixels,
                f.surface_side(core),
            );
        }
        checks.push((hash.finish(), js.as_micros(), paint.as_micros()));
    };
    let mut f = Frame::new(0, 0, 0, "stand");
    f.tucked = true;
    run(r, f);
    report("perched", Some(e), Some(r));
    for n in [0, 1, 2, 4, 5, 9, 17, 25, 0] {
        let f = Frame::new(0, n, n, "stand");
        run(r, f);
    }
    report("follow", Some(e), Some(r));
    for pass in 0..3 {
        for &c in choices().iter().filter(|c| c.mode >= 3) {
            let mut action = Frame::new(c.mode, c.pose, c.pose, c.key);
            action.progress = 0.45;
            if c.mode == 4 {
                let mut enter = Frame::new(4, -1, c.pose, "transition");
                enter.progress = 0.63;
                run(r, enter);
            }
            run(r, action);
            run(r, action);
        }
        report(&format!("actions{pass}"), Some(e), Some(r));
        assert!(
            r.footprint().1 < 20 * 1024 * 1024,
            "transparent margins retained"
        );
        for n in 0..33 {
            let mut turn = Frame::new(0, n, (n + 1) % 33, "transition");
            turn.progress = 0.48;
            run(r, turn);
        }
        report(&format!("turns{pass}"), Some(e), Some(r));
    }
    for _ in 0..210 {
        run(r, f);
    }
    report("back", Some(e), Some(r));
    let (_, bytes, layers) = r.footprint();
    assert!(
        bytes + layers <= 8 * 1024 * 1024,
        "old paints persisted after returning to the island"
    );
    assert!(
        e.memory() < 32 * 1024 * 1024,
        "motion heap kept growing across sweeps"
    );
    e.collect();
    report("collected", Some(e), Some(r));
    assert!(
        e.memory() < 24 * 1024 * 1024,
        "retained too many pose or curve objects"
    );
    // The end of the sample crosses several cache sweeps. A motionless portrait must not flicker.
    let last = &checks[checks.len() - 210..];
    assert!(last.iter().all(|v| v.0 == last[0].0));
    let mut all = DefaultHasher::new();
    let mut elapsed = Vec::new();
    let mut js_times = Vec::new();
    let mut paint_times = Vec::new();
    for (hash, js, paint) in checks {
        js_times.push(js);
        paint_times.push(paint);
        all.write_u64(hash);
        elapsed.push(js + paint);
    }
    elapsed.sort_unstable();
    let n = elapsed.len();
    eprintln!(
        "frames {n}, pixels {:016x}, p50 {} us p95 {} us max {} us",
        all.finish(),
        elapsed[n / 2],
        elapsed[n * 95 / 100],
        elapsed[n - 1]
    );
    for (name, mut stage) in [("js", js_times), ("paint", paint_times)] {
        stage.sort_unstable();
        eprintln!(
            "{name} p50 {} p95 {} max {} total {:.1}s",
            stage[n / 2],
            stage[n * 95 / 100],
            stage[n - 1],
            stage.iter().sum::<u128>() as f64 / 1e6
        );
    }
    drop(renderer);
    drop(doc);
    drop(bank);
    report("no paints", Some(e), None);
    drop(engine);
    report("done", None, None);
}

#[test]
#[ignore = "measure a sustained 250% outing in an isolated release test process"]
fn character_activity_memory() {
    use crate::pet::{
        announcement_position,
        behavior::{Controller, Mode},
        character::Playback,
        passage::{offset, Intent, Passage},
        wander::{Stage, Tour},
    };
    use windows_sys::Win32::Foundation::{POINT, RECT};

    let stage = Stage {
        work: RECT {
            left: 0,
            top: 0,
            right: 1080,
            bottom: 620,
        },
        body: RECT {
            left: -660,
            top: 230,
            right: 145,
            bottom: 320,
        },
        core: 180,
    };
    let dock = POINT { x: 32, y: 220 };
    let pad = Frame::stage_margin(180) as i32;
    let landing = announcement_position(stage.body, 180 + pad * 2, stage.work);
    let mut tour = Tour::seeded(
        POINT {
            x: landing.x + pad,
            y: landing.y + pad,
        },
        stage,
        18038,
    );
    let mut playback = Playback::default();
    let mut passage = Passage::new(false);
    let mut behavior = Controller::default();
    let count = std::env::var("GONGXUDAO_MEMORY_STOPS")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(8)
        .clamp(1, 256);
    let mut stops = 0;
    let mut rest = 0;
    let mut hash = DefaultHasher::new();
    let mut costs = Vec::new();
    let mut paint_bytes = Vec::new();
    let mut private = Vec::new();
    super::perch::with_renderer(|e, r| {
        // Sample the real motion tracks at a fixed step so runs use identical inputs.
        let dt = 0.083333336;
        for i in 0..(count + 2) * 620 {
            let outside = i >= 35 && stops < count;
            behavior.set_mode(if outside { Mode::Scene } else { Mode::Follow });
            let pose = behavior.update(0., 0., dt, 0);
            let (region, choice) = if outside { tour.target() } else { (0, None) };
            let mut f = passage.advance(
                &mut playback,
                dt,
                Intent {
                    outside,
                    region,
                    choice,
                    dragging: false,
                    peek: false,
                    offset: offset(dock, tour.position, 240),
                },
            );
            if outside && passage.out() && !f.crossing() {
                tour.advance(&mut f, &mut playback, dt, stage);
                if choice.is_some() && tour.target().1.is_none() {
                    stops += 1;
                }
            }
            f.attention(pose, None, passage.perched() && !f.crossing(), 1.);
            let start = Instant::now();
            let xml = e.frame(&f).unwrap();
            let mid = start.elapsed();
            let pixels = r.paint(&f, &xml, if f.tucked { 110 } else { 180 }).unwrap();
            let elapsed = start.elapsed();
            costs.push((mid.as_micros(), (elapsed - mid).as_micros()));
            hash.write(&pixels);
            let (_, inks, layers) = r.footprint();
            paint_bytes.push(inks + layers);
            if i % 12 == 0 {
                private.push(counters().PrivateUsage);
            }
            if i % 100 == 0 || i == 34 {
                report(&format!("{i}-{}", f.clip), Some(e), Some(r));
            }
            if !outside && f.tucked && stops == count {
                rest += 1;
                if matches!(rest, 1 | 40 | 120 | 200) {
                    report(&format!("rest{rest}"), Some(e), Some(r));
                }
                if rest == 200 {
                    break;
                }
            }
        }
        assert_eq!(rest, 200);
        e.collect();
        report("collected", Some(e), Some(r));
    });
    let n = costs.len();
    let draws = costs.iter().map(|c| c.1).collect::<Vec<_>>();
    let js = costs.iter().map(|c| c.0).collect::<Vec<_>>();
    for (name, mut samples) in [("js", js), ("paint", draws)] {
        samples.sort_unstable();
        eprintln!(
            "timing {name}: mid {} p95 {} max {} total {:.2}s",
            samples[n / 2],
            samples[n * 95 / 100],
            samples[n - 1],
            samples.iter().sum::<u128>() as f64 / 1e6
        );
    }
    private.sort_unstable();
    paint_bytes.sort_unstable();
    assert!(
        paint_bytes[n / 2] < 18 * 1024 * 1024,
        "excessive resident copies of the same view"
    );
    eprintln!(
        "outing {stops} stops {n} frames hash {:016x} paints median {:.2} peak {:.2} \
         process median {:.2} P95 {:.2} MiB",
        hash.finish(),
        paint_bytes[n / 2] as f64 / MIB,
        paint_bytes[n - 1] as f64 / MIB,
        private[private.len() / 2] as f64 / MIB,
        private[private.len() * 95 / 100] as f64 / MIB
    );
    report("done", None, None);
}
