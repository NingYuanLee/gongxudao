//! 宣传片和项目主页专用的透明图层导出。仅读取内嵌角色与指定输出目录，绝不访问桌面内容。
use super::{perch::with_renderer, save, Frame, Instant};
use crate::pet::character::{choices, window_pixels, Playback};
use std::f32::consts::TAU;

fn take(key: &str, t: f32, p: &mut Playback, n: usize) -> Frame {
    let mut f = match key {
        "letter" => Frame::new(1, 0, 0, "letter"),
        "announce" => Frame::new(1, 0, 0, "announce"),
        "alarm" => Frame::new(1, 2, 2, "timerAlarm"),
        "perch" | "front" | "nod" => Frame::new(0, 0, 0, "stand"),
        "turn" => {
            // 顺着上半圆从右转到左，保持指向相邻区，先走完整段再换目标。
            let route = [0, 1, 17, 32, 31, 30, 29, 28, 27, 26, 25, 9, 0];
            let unit = t * route.len() as f32;
            let id = route[(unit as usize).min(route.len() - 1)];
            let mut frame = p.advance(
                1.08 * route.len() as f32 / (n - 1).max(1) as f32,
                id,
                None,
                false,
            );
            let arc = ((unit - 2.5) / 8.).clamp(0., 1.) * TAU * 0.5;
            frame.live[0] = 4.2 * arc.cos() * unit.min(1.) * (13. - unit).clamp(0., 1.);
            frame.live[1] = -3.9 * arc.sin();
            frame.live[11] = 1.;
            return frame;
        }
        "fold" | "ball" => Frame::new(5, 0, 0, "cuju"),
        "pull" => Frame::new(5, 0, 0, "pullHome"),
        "rise" => Frame::new(5, 0, 0, "cujuRise"),
        "puff" => Frame::new(5, 0, 0, "puffUp"),
        _ => {
            let clip = choices()
                .iter()
                .find(|c| c.is_scene() && c.key == key)
                .expect("情景动作");
            Frame::new(clip.mode, clip.pose, clip.pose, clip.key)
        }
    };
    let ramp = |x: f32| {
        let u = x.clamp(0., 1.);
        u * u * (3. - 2. * u)
    };
    f.progress = t;
    match key {
        "front" | "perch" | "nod" => {
            f.tucked = key == "perch";
            f.face = if key == "nod" { 1 } else { -1 };
            let a = t * TAU;
            let blink = ramp(1. - (t - 0.38).abs() / 0.045);
            let twitch = (1. - (t - 0.71).abs() / 0.055).clamp(0., 1.);
            f.live = [
                3.8 * a.sin(),
                -1.9 * (2. * a).sin(),
                blink,
                9. * twitch,
                -3.1 * twitch,
                9.5 * a.sin(),
                4.8 * twitch,
                0.36 * (a * 2.).sin(),
                0.50 * a.sin(),
                0.76 * a.sin(),
                0.4 * twitch,
                1.,
            ];
        }
        "alarm" => f.live[0] = ramp(t / 0.13),
        "fold" => {
            f.live[0] = t * t * 192.;
            f.live[1] = 1.;
        }
        "ball" => {
            f.progress = 1.;
            f.live[0] = 192. + 360. * t;
            f.live[1] = 1.;
        }
        "pull" => {
            f.live[0] = ramp((t - 0.43) / 0.144);
            f.live[1] = -1.;
        }
        "rise" => f.tucked = true,
        "puff" => {
            f.live[0] = (t * 3.).min(2.44);
            f.live[1] = if t * 3. <= 2.44 { -1. } else { t * 3. - 2.44 };
        }
        _ => {}
    }
    f
}

/// GONGXUDAO_SHOTS 格式为动作键、角色边长、帧数，以空格分隔多个三元组。
#[test]
#[ignore = "单独运行，导出透明宣传素材"]
fn export_launch_shots() {
    let dest =
        std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap()).join("shots");
    let jobs =
        std::env::var("GONGXUDAO_SHOTS").unwrap_or_else(|_| "perch:360:1 front:460:1".into());
    std::fs::create_dir_all(&dest).unwrap();
    with_renderer(|e, r| {
        for job in jobs.split_whitespace() {
            let fields: Vec<_> = job.split(':').collect();
            assert_eq!(fields.len(), 3);
            let key = fields[0];
            assert!(!key.is_empty() && key.chars().all(|x| x.is_ascii_alphanumeric()));
            let size = fields[1].parse::<u32>().unwrap();
            let count = fields[2].parse::<usize>().unwrap();
            assert!((40..=1500).contains(&size) && (1..=420).contains(&count));
            let output = dest.join(format!("{key}-{size}-{count}"));
            std::fs::create_dir_all(&output).unwrap();
            let now = Instant::now();
            let mut playback = Playback::default();
            for i in 0..count {
                let t = if count == 1 {
                    0.43
                } else {
                    i as f32 / (count - 1) as f32
                };
                let path = output.join(format!("{i:04}.png"));
                if key == "wood" {
                    save(path, window_pixels(size).unwrap(), size);
                    continue;
                }
                let f = take(key, t, &mut playback, count);
                let frame = e.frame(&f).unwrap();
                assert!(!frame.xml.contains("NaN") && !frame.xml.contains("Infinity"));
                let pixels = r.paint(&f, &frame, size).unwrap();
                save(path, pixels, f.surface_side(size));
            }
            eprintln!("{job} {:?}", now.elapsed());
        }
    });
}
