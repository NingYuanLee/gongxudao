//! 岁时圆窗。远景的水岸与山峦沿圆弧收边，窗前的枝叶、器物另行布置，不套圆形裁剪。
use super::{Picture, Transform, CREAM, GOLD, SNOW};

#[derive(Clone, Copy)]
enum Horizon {
    Water,
    Snow,
    Field,
    Night,
}

struct View {
    sky: u32,
    ridge: u32,
    hill: u32,
    bank: u32,
    light: u32,
    horizon: Horizon,
    // 前景为 24 单位原画，按实际重心调整在 112 单位圆窗中的位置。
    at: (f32, f32, f32),
}

fn view(name: &str) -> View {
    use Horizon::*;
    let (sky, ridge, hill, bank, light, horizon, at) = match name {
        "小寒" => (
            0xbfe0f0,
            0x8fb7d6,
            0x608bab,
            0x405e80,
            0xfff4c9,
            Snow,
            (75., 64., 2.94),
        ),
        "大寒" => (
            0xb8d2f0,
            0xa2b4de,
            0x7587c2,
            0x384d7b,
            0xffedd6,
            Snow,
            (73., 49., 3.10),
        ),
        "立春" => (
            0xffe0d5,
            0xe7b4ae,
            0x9bc6a6,
            0x407568,
            0xfffbdf,
            Water,
            (74., 60., 3.),
        ),
        "雨水" => (
            0xc4e7f0,
            0x8ab9cc,
            0x62aaa9,
            0x357383,
            0xf6f9e7,
            Water,
            (73., 39., 3.02),
        ),
        "惊蛰" => (
            0xbbc6e1,
            0x979ac0,
            0x74aa8b,
            0x286353,
            0xffeeb9,
            Field,
            (72., 56., 3.15),
        ),
        "春分" => (
            0xffdcc6,
            0xe4b1a1,
            0x72b799,
            0x347d74,
            0xfff7c8,
            Water,
            (73., 41., 3.19),
        ),
        "清明" => (
            0xcde9dc,
            0x94cdbf,
            0x6db4a2,
            0x326e66,
            0xfffbdc,
            Water,
            (73., 39., 3.10),
        ),
        "谷雨" => (
            0xc9e7cd,
            0x90c393,
            0x4b9a79,
            0x196761,
            0xfff5c3,
            Field,
            (74., 64., 3.04),
        ),
        "立夏" => (
            0xc9ecb9,
            0x96c9a1,
            0x51a678,
            0x267666,
            0xfffaaf,
            Water,
            (79., 46., 3.30),
        ),
        "小满" => (
            0xcdecb5,
            0x81b68a,
            0x569068,
            0x356845,
            0xffface,
            Field,
            (73., 66., 3.08),
        ),
        "芒种" => (
            0xc6e7db,
            0x88b9a0,
            0x87a95f,
            0x4f7745,
            0xfff6c7,
            Field,
            (75., 62., 3.08),
        ),
        "夏至" => (
            0x98deed,
            0x50b8c9,
            0x3eaa94,
            0x166f7b,
            0xffe3a3,
            Water,
            (77., 39., 2.76),
        ),
        "小暑" => (
            0xb7e9e0,
            0x83cbc1,
            0x49aaa1,
            0x176c70,
            0xffefb5,
            Water,
            (73., 54., 3.16),
        ),
        "大暑" => (
            0xffd68a,
            0xffaa72,
            0x7dbfa4,
            0x287585,
            0xfff6bf,
            Water,
            (72., 74., 3.13),
        ),
        "立秋" => (
            0xffebb9,
            0xefbb7c,
            0xce864f,
            0x975a39,
            0xfffcd6,
            Water,
            (75., 54., 3.08),
        ),
        "处暑" => (
            0xffccac,
            0xe9957c,
            0xae7773,
            0x70557a,
            0xffeba6,
            Water,
            (75., 65., 3.05),
        ),
        "白露" => (
            0xd6edf1,
            0x9dcccd,
            0x68a3a0,
            0x3b7570,
            0xfff9ce,
            Water,
            (72., 64., 3.13),
        ),
        "秋分" => (
            0xffd288,
            0xe29351,
            0xbb6234,
            0x814429,
            0xfff7be,
            Field,
            (74., 70., 2.97),
        ),
        "寒露" => (
            0xc3daef,
            0x96a9c2,
            0x81899b,
            0x455b78,
            0xffebbe,
            Water,
            (76., 64., 3.06),
        ),
        "霜降" => (
            0xf9dabc,
            0xe69d77,
            0xb46143,
            0x774c4b,
            0xfff7ca,
            Water,
            (72., 57., 3.05),
        ),
        "立冬" => (
            0xc2dcd8,
            0x9cbdc3,
            0x688993,
            0x355865,
            0xfff4c2,
            Snow,
            (74., 58., 3.05),
        ),
        "小雪" => (
            0xb4d8ec,
            0x86afd6,
            0x5b88b7,
            0x395783,
            0xfff6d5,
            Snow,
            (76., 39., 2.93),
        ),
        "大雪" => (
            0xb3ceea,
            0x82abd6,
            0x5178a8,
            0x325777,
            0xfff8de,
            Snow,
            (73., 68., 3.10),
        ),
        "冬至" => (
            0xd1ccec,
            0x9d9bcd,
            0x747eb4,
            0x4d507e,
            0xffe7ab,
            Snow,
            (76., 43., 3.),
        ),
        "春节" => (
            0xffddb2,
            0xedaf72,
            0xd0714c,
            0x953c35,
            0xfff5cc,
            Water,
            (78., 51., 2.71),
        ),
        "元宵节" => (
            0x6f76ac,
            0x646091,
            0x4a4373,
            0x372d5b,
            0xffe8a4,
            Night,
            (73., 70., 3.12),
        ),
        "龙抬头" => (
            0xc3e7d5,
            0x9fcda1,
            0x5ba085,
            0x366d64,
            0xffedab,
            Water,
            (71., 57., 3.24),
        ),
        "上巳节" => (
            0xfddbd9,
            0xdfacb2,
            0x8fb6a4,
            0x457981,
            0xfff4ca,
            Water,
            (73., 58., 3.07),
        ),
        "清明节" => (
            0xd5eed9,
            0x97d2b4,
            0x61ae9b,
            0x3f736a,
            0xfffbd1,
            Water,
            (72., 71., 3.22),
        ),
        "端午节" => (
            0xb6e4d8,
            0x80bbad,
            0x419287,
            0x226478,
            0xffef9f,
            Water,
            (73., 66., 3.08),
        ),
        "七夕节" => (
            0x555897,
            0x45457e,
            0x323567,
            0x23294e,
            0xffe5a9,
            Night,
            (72., 59., 3.2),
        ),
        "中元节" => (
            0x495c85,
            0x434d70,
            0x363e65,
            0x263356,
            0xffe5ab,
            Night,
            (73., 67., 3.13),
        ),
        "中秋节" => (
            0x506ca0,
            0x435986,
            0x354a76,
            0x273562,
            0xffdf98,
            Night,
            (73., 64., 3.41),
        ),
        "重阳节" => (
            0xffdfa6,
            0xe7ac70,
            0xd27c4b,
            0x91473d,
            0xfff6ca,
            Field,
            (75., 65., 2.98),
        ),
        "冬至节" => (
            0xd7e4f8,
            0x9cb3dd,
            0x7886bb,
            0x4c557f,
            0xffe8af,
            Snow,
            (73., 72., 3.08),
        ),
        "腊八节" => (
            0xf3d1c2,
            0xc3a8b8,
            0x8a7795,
            0x694d6c,
            0xffefc8,
            Snow,
            (73., 68., 3.08),
        ),
        "除夕" => (
            0x69415d,
            0x573559,
            0x47284b,
            0x311f41,
            0xffe7a3,
            Night,
            (74., 65., 3.02),
        ),
        _ => unreachable!("已核对日历图标名称"),
    };
    View {
        sky,
        ridge,
        hill,
        bank,
        light,
        horizon,
        at,
    }
}

fn star(p: &mut Picture, x: f32, y: f32, r: f32, c: u32) {
    let restore = p.ts;
    p.ts = Transform::from_scale(r, r)
        .post_translate(x, y)
        .post_concat(restore);
    p.fill("M0-1Q0 0 0.88 0Q0 0 0 1Q0 0-0.88 0Q0 0 0-1Z", c);
    p.ts = restore;
}

fn sky(p: &mut Picture, name: &str, v: &View, detail: bool) {
    p.dot(52., 56., 45., v.sky);
    match name {
        "七夕节" => {
            p.fill("M19 25Q57 22 90.7 78Q57 35 14 33Z", 0x8179b3);
            p.fill("M21 24Q51 23 76 55Q47 30 18 28Z", 0xa8a0d3);
            star(p, 28., 40., if detail { 5. } else { 7. }, CREAM);
            star(p, 51., 24., if detail { 4. } else { 6. }, GOLD);
        }
        "除夕" => fireworks(p, detail),
        "秋分" => {
            p.fill("M52 11A45 45 0 0 1 97 56L96 65H52Z", 0x5269a5);
            p.dot(33., 39., 10.5, v.light);
            p.fill(
                "M72 24C66 34 75 43 84 38C80 51 56 42 66 28Q69 25 72 24Z",
                CREAM,
            );
            if detail {
                star(p, 57., 29., 2.7, CREAM);
                star(p, 81., 50., 2., CREAM);
            }
        }
        "小雪" | "雨水" | "惊蛰" | "夏至" => {}
        _ => {
            let (x, y, r) = match name {
                "中秋节" => (37., 40., 20.5),
                "元宵节" => (37., 35., 15.),
                "冬至" | "冬至节" => (34., 52., 14.),
                "处暑" => (38., 49., 16.),
                "大暑" => (35., 34., 16.),
                "小满" | "芒种" => (34., 43., 14.),
                "春分" => (35., 39., 15.),
                _ => (36., 40., 12.5),
            };
            p.dot(x, y, r, v.light);
        }
    }
    if !detail {
        return;
    }
    match v.horizon {
        Horizon::Night => {
            for (x, y, r) in [
                (23., 31., 1.2),
                (62., 20., 1.2),
                (72., 31., 1.4),
                (55., 40., 0.9),
                (19., 46., 1.),
                (46., 20., 1.2),
                (84., 42., 0.8),
            ] {
                p.dot(x, y, r, 0xfff7d6);
            }
            star(p, 58., 30., 2.7, CREAM);
        }
        Horizon::Snow => {
            for (x, y, r) in [
                (21., 43., 1.45),
                (34., 22., 1.65),
                (52., 33., 1.8),
                (57., 49., 1.3),
                (70., 21., 1.35),
                (77., 31., 1.8),
                (16., 54., 1.4),
            ] {
                p.dot(x, y, r, SNOW);
            }
        }
        _ if matches!(name, "雨水" | "谷雨" | "惊蛰") => {
            p.line(
                "M21 37L18 45M27 46L24 54M44 36L41 43M54 21L51 27",
                0xf1fbff,
                1.8,
            );
        }
        _ => p.line("M19 42H31M26 46H44M43 32H51", v.light, 1.38),
    }
}

fn landscape(p: &mut Picture, v: &View, detail: bool) {
    // 四道弧线分别与同一个半径 45 的窗沿相交，避免贴一个小方形遮罩。
    p.fill(
        "M7.18 60C16 51 22 57 32 49C42 40 48 43 60 54Q82 42 96.82 60A45 45 0 0 1 7.18 60Z",
        v.ridge,
    );
    p.fill(
        "M9.23 70Q21 66 30 59C40 50 49 57 57 64C74 80 83 58 94.77 70A45 45 0 0 1 9.23 70Z",
        v.hill,
    );
    match v.horizon {
        Horizon::Field => {
            p.fill(
                "M11.76 76Q35 66 64 81Q83 72 92.24 76A45 45 0 0 1 11.76 76Z",
                v.bank,
            );
            p.fill("M22 89Q44 71 92.24 76Q42 79 34 97Q28 94 22 89Z", v.hill);
            if detail {
                p.line(
                    "M17 78Q27 78 34 81M21 84L26 85M28 91Q38 83 48 81M39 95Q46 86 58 84",
                    v.light,
                    1.3,
                );
            }
        }
        Horizon::Snow => {
            p.fill(
                "M23 64L32 57Q39 52 48 58L57 64L48 62L44 65L38 60L32 64L29 62Z",
                0xf8fcff,
            );
            p.fill(
                "M11.76 76C34 63 49 84 65 78Q82 70 92.24 76A45 45 0 0 1 11.76 76Z",
                v.bank,
            );
            p.fill(
                "M11.76 76C34 63 49 84 65 78Q82 70 92.24 76Q63 86 40 77Q23 74 14 80Z",
                0xe5f3ff,
            );
            if detail {
                p.line("M26 84H42M35 89H59M56 93H64", SNOW, 1.44);
                for (x, y) in [(16., 64.), (30., 70.), (44., 65.), (48., 82.), (23., 58.)] {
                    p.dot(x, y, 1.25, SNOW);
                }
            }
        }
        _ => {
            p.fill(
                "M11.76 76Q28 69 48 76C63 82 75 67 92.24 76A45 45 0 0 1 11.76 76Z",
                v.bank,
            );
            if detail {
                p.line("M25 82H47M43 88H70M32 92H50M66 81H79", v.light, 1.48);
            } else {
                p.line("M30 84H47", v.light, 3.);
            }
        }
    }
}
fn fireworks(p: &mut Picture, detail: bool) {
    let saved = p.ts;
    for (x, y, r, c) in [(33., 41., 16., 0xffbd5c), (66., 27., 10., 0xff8175)] {
        let n = if detail { 10 } else { 7 };
        for i in 0..n {
            p.ts = Transform::from_scale(r, r)
                .post_rotate(i as f32 * 360. / n as f32)
                .post_translate(x, y)
                .post_concat(saved);
            p.fill("M0-0.18Q-0.25-1.1 0-1Q0.24-1 0-0.18Z", c);
            if detail {
                p.dot(0.3, -0.86, 0.047, SNOW);
            }
        }
        p.ts = saved;
        p.dot(x, y, r * 0.14, CREAM);
    }
}
fn birds(p: &mut Picture, c: u32) {
    p.line("M28 28Q31 26 36 31Q39 26 44 26M46 37Q50 36 53 39Q55 35 60 36M21 37Q24 36 26 39Q29 36 32 36",c,1.7);
}

fn seasonal(p: &mut Picture, name: &str, v: &View, detail: bool) {
    if detail && matches!(name, "立秋" | "寒露" | "小寒" | "重阳节" | "处暑") {
        birds(p, v.bank);
    }
    match name {
        "春节" => {
            p.line("M105 9Q81 21 52 22M78 17V33", 0x95422d, 2.35);
            if detail {
                p.line("M57 22V35M54 58V71M59 58V68", 0xbb4826, 1.8);
                p.fill("M54 33C39 34 39 58 54 59H61C75 56 76 34 61 33Z", 0xe54a24);
                p.line("M52 34Q43 46 53 57M59 34Q58 43 61 57", 0xff8651, 1.55);
                p.line("M51 33H62M51 58H62", GOLD, 2.3);
            }
        }
        "立夏" => {
            p.line("M103 11Q80 17 64 13M79 14V22", 0x466b35, 2.6);
            p.fill(
                "M94 13Q99 22 104 21Q104 13 94 13ZM72 14Q61 12 56 22Q67 25 72 14Z",
                0x4f9550,
            );
        }
        "谷雨" => {
            p.fill("M45 27Q51 17 63 22Q77 14 85 29Z", 0xf1fbfd);
            if detail {
                p.line("M34 64Q50 60 65 62M23 74Q34 69 47 70", 0xa2d677, 1.8);
            }
        }
        "清明" => {
            if detail {
                p.line("M22 45L19 53M39 36L36 44M33 60L31 66", 0xe9fcff, 1.7);
            }
        }
        "小暑" => {
            p.line("M75 82Q78 58 72 44M50 83Q49 69 40 65", 0x236b51, 2.05);
            p.fill(
                "M21 74C20 58 55 58 63 77L53 76L56 82Q25 88 21 74Z",
                0x80b255,
            );
            if detail {
                p.line("M51 74L28 71M50 74L38 79M51 74L42 66", 0xb2d978, 1.25);
                p.fill(
                    "M33 34Q16 28 19 33Q24 36 33 34ZM33 34Q49 24 49 28Q49 33 33 34Z",
                    0xfffbde,
                );
                p.line("M38 32L26 39", 0xa45239, 1.55);
                p.dot(37.7, 32.6, 1.7, 0xbc4833);
            }
        }
        "大暑" | "夏至" => {
            p.fill(
                "M15 46Q16 41 22 42C24 33 36 35 36 42Q43 40 45 46Z",
                0xfffbeb,
            );
            if detail {
                p.line("M34 51H51M16 49H25", SNOW, 1.7);
            }
        }
        "清明节" => {
            p.line("M32 72Q24 58 36 39", 0xfffbec, 1.45);
            p.fill("M21 32L36 21L48 31L35 44Z", 0xf37844);
            p.fill("M21 32L36 21L35 32L48 31L35 44L35 32Z", 0xffcb5b);
        }
        "端午节" => {
            p.fill("M14 65Q29 70 56 66L48 74H23Q16 72 14 65Z", 0xb73e28);
            p.fill(
                "M12 61L18 57L16 52L24 56L20 59L23 68L18 68L17 63L12 64Z",
                0xe15727,
            );
            p.line(
                "M26 64L32 73M34 64L40 73M42 64L48 73",
                GOLD,
                if detail { 1.7 } else { 2.9 },
            );
            if detail {
                p.dot(17.5, 59., 1.12, 0x452f29);
                p.line("M21 76H43", 0xd9f7d7, 1.45);
            }
        }
        "中元节" if detail => {
            for (x, y, r) in [(28., 71., 3.4), (42., 64., 2.5), (40., 85., 4.)] {
                p.dot(x, y, r, 0xffb84e);
                p.line(
                    &format!("M{} {}h{}", x - r * 1.4, y + r, r * 2.8),
                    0xf7a38a,
                    1.9,
                );
            }
        }
        "中秋节" => {
            p.line("M103 15Q87 25 72 27L64 35M85 24L82 15", 0xc88447, 2.);
            for (x, y) in [(82., 18.), (95., 21.), (69., 33.), (77., 26.)] {
                for (dx, dy) in [(-2.8, 0.), (2.8, 0.), (0., -2.8), (0., 2.8)] {
                    p.dot(x + dx, y + dy, 2.75, 0xffbc51);
                }
                p.dot(x, y, 1.67, 0xea6a25);
            }
        }
        "霜降" => {
            p.line("M99 14Q93 22 79 27L77 46M91 21L73 18", 0x6d4a38, 3.);
            p.fill(
                "M91 22Q100 17 103 30Q94 31 91 22ZM79 27Q72 20 62 27Q73 35 79 27Z",
                0xae5b25,
            );
        }
        "七夕节" | "元宵节" if detail => p.line("M20 47H37M32 51H48", 0xd9cae7, 1.2),
        "白露" | "寒露" if detail => {
            p.line("M19 58Q40 52 57 56M14 63Q30 59 42 60", 0xe0faf7, 1.7);
            p.dot(30., 68., 2.5, 0xdef5fe);
            p.dot(40., 62., 1.8, 0xf8fcff);
        }
        "立冬" if detail => {
            p.fill("M26 45L36 62H33L40 72H12L19 62H16Z", 0x346960);
            p.fill("M26 45L32 55L27 53L25 55L23 52L20 55Z", SNOW);
        }
        _ => {}
    }
}

// 梅花与初绽的桃花用同一枝干。枝梢伸出右上沿，花瓣和花蕊随花的大小调整。
pub(super) fn blossom(p: &mut Picture, winter: bool, detail: bool) {
    let branch = if winter { 0x663f42 } else { 0x775141 };
    p.line(
        "M104 12Q96 27 78 35L69 46L48 54M80 35Q70 36 64 27M89 30L87 16M70 45L62 60",
        branch,
        if detail { 2.65 } else { 3.8 },
    );
    if detail {
        p.line("M96 22L77 29M60 50L51 46M72 32L68 16", branch, 1.55);
    }
    if !winter {
        p.fill("M75 43Q82 40 88 47Q78 50 75 43ZM84 27Q73 25 73 15Q82 15 84 27ZM60 55Q50 57 48 65Q58 65 60 55Z",0x68a362);
        p.fill(
            "M74 42Q68 39 55 46Q65 50 74 42ZM86 34Q97 25 104 34Q98 39 86 34Z",
            0x9cc65c,
        );
    } else {
        p.line("M96 22L88 26M66 46L57 49", SNOW, 2.45);
    }
    for (i, (x, y, r)) in [
        (86., 18., 10.),
        (94.7, 36., 9.6),
        (74., 35., 10.6),
        (59., 51., 9.2),
        (80., 54., 7.),
        (63., 27., 6.3),
        (65., 63., 5.6),
    ]
    .into_iter()
    .enumerate()
    {
        if !detail && i > 3 {
            break;
        }
        let color = if winter {
            [0xed4c56, 0xd84053, 0xf76561][i % 3]
        } else {
            [0xff8085, 0xf3697d, 0xff939c][i % 3]
        };
        let size = if detail { r } else { r + 2. };
        for j in 0..5 {
            let a = std::f32::consts::TAU * j as f32 / 5. + i as f32 * 0.27;
            p.dot(
                x + a.sin() * size * 0.54,
                y + a.cos() * size * 0.54,
                size * 0.46,
                color,
            );
        }
        p.dot(x, y, size * 0.34, 0xffdf87);
        if detail {
            p.dot(x, y, size * 0.15, 0xfff8d3);
        }
    }
    if detail {
        p.dot(78., 67., 1.8, 0xf98875);
        p.dot(52., 73., 1.6, 0xffc7ac);
    }
}

// 圆窗绘在 112 单位画布，前景保留 24 单位的手绘路径。主岛上的前景适度放大。
pub(super) fn arrange(p: &mut Picture, name: &str, detail: bool) -> Transform {
    let v = view(name);
    sky(p, name, &v, detail);
    landscape(p, &v, detail);
    seasonal(p, name, &v, detail);
    let (mut x, y, mut size) = v.at;
    if !detail {
        size += 0.13;
        x -= 1.95;
    }
    Transform::from_translate(-12., -12.)
        .post_scale(size, size)
        .post_translate(x, y)
        .post_concat(p.ts)
}
