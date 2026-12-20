//! 序仔的对话信笺。林景和图标来自分层 SVG，头像直接取捧信动画，文字使用原生控件。
use super::dialog::{CHAT_INPUT, CHAT_OUTPUT};
use super::*;
use crate::config::theme;
use panel::{label, tone};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::OnceLock,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
mod transcript;

pub(super) const W: i32 = 480;
pub(super) const H: i32 = 400;
pub(super) const CLOSE: usize = 316;
pub(super) const FIRST: usize = 317;
pub(super) const LAST: usize = 319;
pub(super) const READY: u32 = WM_APP + 371;
pub(super) const IDEAS: [(&str, &str, &str); 3] = [
    (
        "专注 25 分钟",
        "tomato",
        "帮我开启一个 25 分钟的专注番茄钟。",
    ),
    ("出去溜达", "paw", "序仔，出去溜达一会儿吧。"),
    (
        "今天的节气",
        "calendar",
        "现在是什么节气？给我讲讲这个时节吧。",
    ),
];
const MASTER: &str = include_str!("../../../art/original/character/review/island-chat.svg");
const PORTRAIT: u32 = 288;
static LETTER: OnceLock<Option<(u32, Vec<u8>)>> = OnceLock::new();
static LOADING: AtomicBool = AtomicBool::new(false);

fn paper() -> u32 {
    tone(0xfcf8ed, 0x1c3030)
}
fn ink() -> u32 {
    tone(0x1c453b, 0xfbf1d8)
}
fn sub() -> u32 {
    tone(0x59715f, 0xb3ccbd)
}
fn line_ink() -> u32 {
    tone(0xdfd4b8, 0x536c60)
}
fn message(reply: bool) -> u32 {
    if reply {
        tone(0xfffef8, 0x293f3d)
    } else {
        tone(0xd7f0d5, 0x266353)
    }
}

fn prepare() -> Option<(u32, Vec<u8>)> {
    pet::character::letter_portrait(PORTRAIT)
        .map_err(|e| eprintln!("无法装配捧信姿态 {e}"))
        .ok()
}
pub(super) fn load_portrait(w: HWND) {
    if LETTER.get().is_some() {
        return;
    }
    if cfg!(test) {
        LETTER.get_or_init(prepare);
        return;
    }
    if LOADING.swap(true, Ordering::AcqRel) {
        return;
    }
    let dest = w as isize;
    if std::thread::Builder::new()
        .name("xuzai-letter".into())
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            LETTER.get_or_init(prepare);
            unsafe {
                PostMessageW(dest as HWND, READY, 0, 0);
            }
        })
        .is_err()
    {
        LOADING.store(false, Ordering::Release)
    }
}
fn tint(pixels: &mut [u8], bg: u32) {
    let [r, g, b] = theme::channels(bg);
    for p in pixels.as_chunks_mut::<4>().0 {
        let clear = u16::from(255 - p[3]);
        for (dst, c) in p[..3].iter_mut().zip([b, g, r]) {
            *dst = dst.saturating_add(((clear * u16::from(c) + 127) / 255) as u8)
        }
        p[3] = 255;
    }
}

struct Crest {
    dpi: u32,
    light: bool,
    ready: bool,
    bgra: Vec<u8>,
}
impl Crest {
    fn new(d: u32, light: bool, ready: bool) -> Self {
        let w = scale(W, d) as u32;
        let h = scale(112, d) as u32;
        let ratio = d as f32 / 96.;
        let doc = roxmltree::Document::parse(MASTER).expect("chat art");
        let mut bgra = pet::character::paint_decoration(
            &doc,
            if light { "day" } else { "night" },
            w,
            h,
            ratio,
        )
        .unwrap_or_else(|| vec![0; (w * h * 4) as usize]);
        tint(&mut bgra, paper());
        if let Some((side, raw)) = LETTER.get().and_then(Option::as_ref) {
            use tiny_skia::{FilterQuality, PixmapMut, PixmapPaint, PixmapRef, Transform};
            if let (Some(mut dst), Some(src)) = (
                PixmapMut::from_bytes(&mut bgra, w, h),
                PixmapRef::from_bytes(raw, *side, *side),
            ) {
                // 两张表面都是预乘 BGRA。只把角色当同色序透明层合成。
                let k = ratio * 112. / PORTRAIT as f32;
                let ts = Transform::from_translate(-7. * ratio, -9. * ratio).pre_scale(k, k);
                dst.draw_pixmap(
                    0,
                    0,
                    src,
                    &PixmapPaint {
                        quality: FilterQuality::Bicubic,
                        ..Default::default()
                    },
                    ts,
                    None,
                );
            }
        }
        Self {
            dpi: d,
            light,
            ready,
            bgra,
        }
    }
    unsafe fn paint(&self, dc: HDC, x: i32, y: i32) {
        let w = scale(W, self.dpi);
        let h = scale(112, self.dpi);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        SetDIBitsToDevice(
            dc,
            x,
            y,
            w as u32,
            h as u32,
            0,
            0,
            0,
            h as u32,
            self.bgra.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        );
        if !self.ready {
            let side = scale(67, self.dpi);
            let icon = LoadImageW(
                GetModuleHandleW(null()),
                crate::commands::APP_ICON,
                IMAGE_ICON,
                side,
                side,
                LR_SHARED,
            );
            if !icon.is_null() {
                DrawIconEx(
                    dc,
                    x + scale(23, self.dpi),
                    y + scale(15, self.dpi),
                    icon,
                    side,
                    side,
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
            }
        }
    }
}
type Icons = HashMap<(&'static str, i32), Vec<u8>>;
thread_local! {
    static ICONS:RefCell<Icons>=RefCell::new(HashMap::new());
}
unsafe fn emblem(dc: HDC, x: i32, y: i32, side: i32, name: &'static str, bg: u32) {
    if side <= 0 {
        return;
    }
    ICONS.with_borrow_mut(|cache| {
        if cache.len() >= 40 {
            cache.clear()
        }
        let raw = cache.entry((name, side)).or_insert_with(|| {
            let xml = roxmltree::Document::parse(MASTER).unwrap();
            pet::character::paint_decoration(
                &xml,
                name,
                side as u32,
                side as u32,
                side as f32 / 40.,
            )
            .unwrap_or_default()
        });
        if !raw.is_empty() {
            let mut pixels = raw.clone();
            tint(&mut pixels, bg);
            crate::icons::island_icons::blit(dc, x, y, side, &pixels)
        }
    })
}

#[derive(Default)]
pub(super) struct Chat {
    crest: RefCell<Option<Crest>>,
    provider: RefCell<String>,
    pub(super) composing: Cell<bool>,
    feed: transcript::Feed,
}
impl Chat {
    pub(super) fn has_messages(&self) -> bool {
        !self.feed.empty()
    }
    pub(super) unsafe fn setup(&self, w: HWND) -> Result<(), String> {
        self.feed.attach(GetDlgItem(w, CHAT_OUTPUT as i32))?;
        if SetWindowSubclass(
            GetDlgItem(w, CHAT_INPUT as i32),
            Some(input_proc),
            520,
            std::ptr::from_ref(&self.composing) as usize,
        ) == 0
        {
            return Err("无法创建序仔输入框。".into());
        }
        Ok(())
    }
    pub(super) fn release(&self) {
        self.crest.replace(None);
    }
    pub(super) unsafe fn layout(
        &self,
        w: HWND,
        d: u32,
        font: HFONT,
        place: &impl Fn(usize, i32, i32, i32, i32),
        hint: usize,
    ) {
        let curve = scale(44, d);
        let region = CreateRoundRectRgn(0, 0, scale(W, d) + 1, scale(H, d) + 1, curve, curve);
        if !region.is_null() && SetWindowRgn(w, region, 1) == 0 {
            DeleteObject(region);
        }
        place(CHAT_CLEAR, 288, 23, 90, 34);
        place(CHAT_TASKS, 389, 23, 34, 34);
        place(CLOSE, 431, 23, 34, 34);
        place(CHAT_INPUT, 34, 299, 411, 41);
        place(CHAT_SEND, 350, 345, 99, 36);
        place(hint, 35, 350, 302, 24);
        for (i, x) in [27, 181, 317].into_iter().enumerate() {
            place(
                FIRST + i,
                x,
                219,
                if i == 0 {
                    144
                } else if i == 1 {
                    126
                } else {
                    135
                },
                42,
            )
        }
        place(CHAT_OUTPUT, 10, 108, 460, 167);
        self.feed.layout(GetDlgItem(w, CHAT_OUTPUT as i32), d, font);
    }
    pub(super) unsafe fn set(
        &self,
        w: HWND,
        d: u32,
        font: HFONT,
        provider: &str,
        turns: &[(&str, bool)],
        busy: bool,
    ) {
        let out = GetDlgItem(w, CHAT_OUTPUT as i32);
        *self.provider.borrow_mut() = provider.to_string();
        self.feed.replace(out, turns, d, font);
        let show = |id: usize, on: bool| {
            let child = GetDlgItem(w, id as i32);
            if (GetWindowLongW(child, GWL_STYLE) as u32 & WS_VISIBLE != 0) != on {
                ShowWindow(child, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        };
        show(CHAT_OUTPUT, !turns.is_empty());
        for id in FIRST..=LAST {
            show(id, turns.is_empty());
            EnableWindow(GetDlgItem(w, id as i32), i32::from(!busy));
        }
    }
    unsafe fn banner(&self, dc: HDC, d: u32, x: i32, y: i32) {
        let light = theme::is_light();
        let ready = LETTER.get().is_some_and(Option::is_some);
        let mut cache = self.crest.borrow_mut();
        if cache
            .as_ref()
            .is_none_or(|c| (c.dpi, c.light, c.ready) != (d, light, ready))
        {
            *cache = Some(Crest::new(d, light, ready))
        }
        if let Some(b) = cache.as_ref() {
            b.paint(dc, x, y)
        }
    }
    pub(super) unsafe fn paint(&self, dc: HDC, d: u32, dirty: RECT, focus: bool, busy: bool) {
        panel::solid(dc, dirty, paper());
        if dirty.top < scale(112, d) {
            self.banner(dc, d, 0, 0);
            label(
                dc,
                d,
                rect(d, 111, 15, 70, 35),
                "序仔",
                (23, 700, ink()),
                DT_LEFT,
            );
            let color = tone(0x2f674d, 0xc7e4ce);
            label(
                dc,
                d,
                rect(d, 111, 48, 155, 22),
                &self.provider.borrow(),
                (12, 500, color),
                DT_LEFT,
            );
        }
        if self.feed.empty() {
            let tile = message(true);
            let r = rect(d, 27, 121, 425, 79);
            rounded(
                dc,
                rect(d, 27, 124, 425, 79),
                scale(31, d),
                tone(0xede6cf, 0x162828),
                tone(0xede6cf, 0x162828),
            );
            rounded(dc, r, scale(31, d), tile, line_ink());
            emblem(
                dc,
                scale(44, d),
                scale(138, d),
                scale(42, d),
                "sprout",
                tile,
            );
            label(
                dc,
                d,
                rect(d, 98, 130, 285, 30),
                "岛主，我在呢！",
                (18, 650, ink()),
                DT_LEFT,
            );
            label(
                dc,
                d,
                rect(d, 98, 160, 316, 25),
                "想聊聊天，还是有事想交给我？",
                (14, 400, sub()),
                DT_LEFT,
            );
            emblem(
                dc,
                scale(407, d),
                scale(134, d),
                scale(21, d),
                "heart",
                tile,
            );
        }
        let shadow = tone(0xe9dfc7, 0x142726);
        rounded(dc, rect(d, 17, 289, 446, 102), scale(38, d), shadow, shadow);
        let stroke = if focus {
            tone(0x498b66, 0x8cce9e)
        } else {
            line_ink()
        };
        let mut sheet = rect(d, 17, 286, 446, 102);
        let radius = scale(37, d);
        let weight = if focus { scale(2, d) } else { scale(1, d) }.max(1);
        rounded(dc, sheet, radius, stroke, stroke);
        InflateRect(&mut sheet, -weight, -weight);
        rounded(dc, sheet, radius - weight * 2, message(true), message(true));
        if busy {
            label(
                dc,
                d,
                rect(d, 170, 22, 83, 23),
                "处理中…",
                (12, 500, sub()),
                DT_LEFT,
            );
        }
        let edge = tone(0x648672, 0x70967a);
        let old = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let pen = CreatePen(PS_SOLID, scale(1, d).max(1), edge);
        let prev = SelectObject(dc, pen);
        RoundRect(
            dc,
            0,
            0,
            scale(W, d),
            scale(H, d),
            scale(44, d),
            scale(44, d),
        );
        SelectObject(dc, prev);
        SelectObject(dc, old);
        DeleteObject(pen);
    }
    pub(super) unsafe fn button(&self, item: &DRAWITEMSTRUCT, d: u32, busy: bool) {
        let id = item.CtlID as usize;
        let r = item.rcItem;
        let hot = panel::hot(item.hwndItem) != 0;
        let down = item.itemState & ODS_SELECTED != 0;
        let disabled = item.itemState & ODS_DISABLED != 0;
        let focus = item.itemState & ODS_FOCUS != 0;
        let head = matches!(id, CHAT_CLEAR | CHAT_TASKS | CLOSE);
        let send = id == CHAT_SEND;
        let mut pos = RECT::default();
        GetWindowRect(item.hwndItem, &mut pos);
        let mut origin = POINT {
            x: pos.left,
            y: pos.top,
        };
        ScreenToClient(GetParent(item.hwndItem), &mut origin);
        panel::buffer(item.hDC, r, |dc| {
            if head {
                self.banner(dc, d, -origin.x, -origin.y)
            } else {
                panel::solid(dc, r, if send { message(true) } else { paper() });
            }
            let (fill, edge, fg) = if send {
                if busy {
                    (
                        if down || hot {
                            rgb(169, 64, 46)
                        } else {
                            rgb(187, 75, 52)
                        },
                        rgb(133, 57, 41),
                        0xffffff,
                    )
                } else {
                    (
                        if down {
                            rgb(30, 86, 67)
                        } else if hot {
                            rgb(34, 118, 85)
                        } else {
                            rgb(42, 108, 80)
                        },
                        rgb(30, 79, 60),
                        0xffffff,
                    )
                }
            } else if head {
                (
                    if down {
                        rgb(213, 231, 186)
                    } else if hot {
                        rgb(255, 254, 237)
                    } else {
                        rgb(255, 249, 222)
                    },
                    rgb(115, 152, 110),
                    rgb(37, 77, 57),
                )
            } else {
                (
                    if down {
                        tone(0xc9e1bb, 0x386852)
                    } else if hot {
                        tone(0xe5f1d4, 0x3c604e)
                    } else {
                        tone(0xfffbed, 0x293f3b)
                    },
                    line_ink(),
                    ink(),
                )
            };
            let mut slot = r;
            if down {
                slot.top += scale(2, d)
            }
            slot.bottom -= scale(2, d);
            let radius = (slot.bottom - slot.top).min(slot.right - slot.left);
            let base = if send {
                tone(0x185942, 0x132d28)
            } else if head {
                rgb(128, 154, 105)
            } else {
                tone(0xe0d5b9, 0x122a27)
            };
            if !down {
                let mut shade = slot;
                OffsetRect(&mut shade, 0, scale(2, d));
                rounded(dc, shade, radius, base, base);
            }
            let border = if focus || hot && !disabled {
                tone(0x35654d, 0xcfb475)
            } else {
                edge
            };
            rounded(dc, slot, radius, fill, border);
            let icon = match id {
                CHAT_SEND if busy => "stop",
                CHAT_SEND => "plane",
                CHAT_TASKS => "gear",
                CLOSE => "close",
                CHAT_CLEAR => "quill",
                FIRST..=LAST => IDEAS[id - FIRST].1,
                _ => return,
            };
            let single = matches!(id, CHAT_TASKS | CLOSE);
            let sz = scale(
                if head {
                    19
                } else if send {
                    22
                } else {
                    24
                },
                d,
            );
            let left = if single {
                (slot.right - sz) / 2
            } else {
                scale(
                    if send {
                        16
                    } else if head {
                        10
                    } else {
                        13
                    },
                    d,
                )
            };
            let y = (slot.top + slot.bottom - sz) / 2;
            emblem(dc, left, y, sz, icon, fill);
            if !single {
                let text = window_text(item.hwndItem);
                let size = if send { 15 } else { 13 };
                let x = left + sz + scale(if head { 4 } else { 7 }, d);
                label(
                    dc,
                    d,
                    RECT { left: x, ..slot },
                    &text,
                    (
                        size,
                        if send { 650 } else { 550 },
                        if disabled { rgb(123, 137, 114) } else { fg },
                    ),
                    DT_LEFT,
                );
            }
        });
    }
}
pub(super) unsafe fn colors(dc: HDC, hint: bool) -> LRESULT {
    let bg = message(true);
    SetTextColor(dc, if hint { sub() } else { ink() });
    SetBkColor(dc, bg);
    SetDCBrushColor(dc, bg);
    GetStockObject(DC_BRUSH) as isize
}

pub(super) unsafe fn use_idea(w: HWND, id: usize) {
    let h = GetDlgItem(w, CHAT_INPUT as i32);
    let text = window_text(h);
    if text.trim().is_empty() || IDEAS.iter().any(|v| v.2 == text) {
        SetWindowTextW(h, wide(IDEAS[id - FIRST].2).as_ptr());
        SendMessageW(h, EM_SETSEL, 0, -1);
    }
    SetFocus(h);
}

unsafe extern "system" fn input_proc(
    w: HWND,
    m: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    tag: usize,
) -> LRESULT {
    let composing = &*(tag as *const Cell<bool>);
    match m {
        WM_IME_STARTCOMPOSITION => composing.set(true),
        WM_IME_ENDCOMPOSITION | WM_KILLFOCUS => composing.set(false),
        _ => {}
    }
    let result = DefSubclassProc(w, m, wp, lp);
    if matches!(m, WM_PAINT | WM_PRINTCLIENT) && GetWindowTextLengthW(w) == 0 && GetFocus() != w {
        let dc = if m == WM_PAINT { GetDC(w) } else { wp as HDC };
        let mut r = RECT::default();
        GetClientRect(w, &mut r);
        r.bottom = (r.bottom / 2).max(1);
        let d = ((r.right * 96 + 205) / 411).max(55) as u32;
        label(dc, d, r, "和序仔说点什么…", (14, 400, sub()), DT_LEFT);
        if m == WM_PAINT {
            ReleaseDC(w, dc);
        }
    }
    if matches!(m, WM_SETFOCUS | WM_KILLFOCUS | WM_SETTEXT) {
        InvalidateRect(w, null(), 0);
    }
    result
}
