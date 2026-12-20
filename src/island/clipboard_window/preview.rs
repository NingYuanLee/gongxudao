//! 图片停留预览。独立浮窗避开剪贴板面板，先画已有缩略图，再按卡片分辨率加载本机 PNG。
use super::*;
use std::{
    cell::{Cell, RefCell},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
};

pub(super) const LOADED: u32 = WM_APP + 394;
const PAD: i32 = 12;
const FOOT: i32 = 42;
const CLASS: &str = "GongxudaoClipboardImagePreview";
/// 一次连续浏览只启动一个解码线程。多个移动消息共用一个唤醒和一个待处理位置。
struct Request {
    source: Arc<Content>,
    size: [u32; 2],
    cancel: Arc<AtomicBool>,
    send: mpsc::SyncSender<Thumb>,
    target: usize,
}
struct Decoder {
    wake: mpsc::SyncSender<()>,
    pending: Arc<Mutex<Option<Request>>>,
}
impl Decoder {
    fn start() -> Option<Self> {
        let (wake, listen) = mpsc::sync_channel(1);
        let pending = Arc::new(Mutex::new(None::<Request>));
        let input = pending.clone();
        std::thread::Builder::new()
            .name("clipboard-preview".into())
            .spawn(move || {
                while listen.recv().is_ok() {
                    let Some(job) = input.lock().unwrap().take() else {
                        continue;
                    };
                    if job.cancel.load(Ordering::Acquire) {
                        continue;
                    }
                    let Some(image) = job.source.preview(job.size, &job.cancel) else {
                        continue;
                    };
                    if !job.cancel.load(Ordering::Acquire) && job.send.send(image).is_ok() {
                        unsafe {
                            PostMessageW(job.target as HWND, LOADED, 0, 0);
                        }
                    }
                }
            })
            .ok()?;
        Some(Self { wake, pending })
    }
    fn submit(&self, job: Request) -> bool {
        *self.pending.lock().unwrap() = Some(job);
        !matches!(
            self.wake.try_send(()),
            Err(mpsc::TrySendError::Disconnected(_))
        )
    }
}

#[derive(Default)]
pub(super) struct Preview {
    hwnd: Cell<Option<HWND>>,
    card: RefCell<Option<Card>>,
    decoder: RefCell<Option<Decoder>>,
    #[cfg(test)]
    pub(super) visibility_changes: Cell<u32>,
}

struct Card {
    id: u64,
    source: Arc<Content>,
    cancel: Arc<AtomicBool>,
    ready: mpsc::Receiver<Thumb>,
    image: Option<Thumb>,
}

impl Drop for Card {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

fn placement(panel: RECT, work: RECT, tile: RECT, d: u32, width: u32, height: u32) -> Option<RECT> {
    let gap = scale(10, d);
    let pad = scale(PAD, d);
    let foot = scale(FOOT, d);
    let bound = RECT {
        left: work.left + gap,
        top: work.top + gap,
        right: work.right - gap,
        bottom: work.bottom - gap,
    };
    let span = |a: i32, b: i32| a + (b - a) / 2;
    let center = POINT {
        x: span(tile.left, tile.right),
        y: span(tile.top, tile.bottom),
    };
    // 首选左右空间更宽的一侧。两侧都太窄时也可放到上、下方。
    let mut candidates = vec![];
    for (side, area) in [
        (
            0,
            RECT {
                left: panel.right + gap,
                ..bound
            },
        ),
        (
            1,
            RECT {
                right: panel.left - gap,
                ..bound
            },
        ),
        (
            2,
            RECT {
                top: panel.bottom + gap,
                ..bound
            },
        ),
        (
            3,
            RECT {
                bottom: panel.top - gap,
                ..bound
            },
        ),
    ] {
        let w = (area.right - area.left).min(scale(412, d));
        let h = (area.bottom - area.top).min(scale(448, d));
        if w < scale(154, d) || h < scale(110, d) {
            continue;
        }
        let inner = fit_thumb(
            RECT {
                left: 0,
                top: 0,
                right: w - 2 * pad,
                bottom: h - pad - foot,
            },
            width,
            height,
        );
        let tw = (inner.right - inner.left + 2 * pad)
            .max(scale(253, d))
            .min(w);
        let th = inner.bottom - inner.top + pad + foot;
        let x = match side {
            0 => area.left,
            1 => area.right - tw,
            _ => (center.x - tw / 2).clamp(area.left, area.right - tw),
        };
        let y = match side {
            2 => area.top,
            3 => area.bottom - th,
            _ => (center.y - th / 2).clamp(area.top, area.bottom - th),
        };
        let size = (inner.right - inner.left) * (inner.bottom - inner.top);
        let rank = (size, side < 2, area.right - area.left, side == 0);
        candidates.push((
            rank,
            RECT {
                left: x,
                top: y,
                right: x + tw,
                bottom: y + th,
            },
        ));
    }
    candidates
        .into_iter()
        .max_by_key(|(rank, _)| *rank)
        .map(|(_, r)| r)
}

fn picture(area: RECT, d: u32) -> RECT {
    let pad = scale(PAD, d);
    RECT {
        left: pad,
        top: pad,
        right: area.right - pad,
        bottom: area.bottom - scale(FOOT, d),
    }
}

impl Preview {
    pub(super) fn active(&self) -> Option<u64> {
        self.card.borrow().as_ref().map(|c| c.id)
    }
    #[cfg(test)]
    pub(super) fn empty(&self) -> bool {
        self.card.borrow().is_none()
    }
    #[cfg(test)]
    pub(super) fn loaded(&self) -> bool {
        self.card
            .borrow()
            .as_ref()
            .is_some_and(|c| c.image.is_some())
    }
    #[cfg(test)]
    pub(super) fn window_handle(&self) -> HWND {
        self.hwnd.get().unwrap_or(null_mut())
    }
    pub(super) unsafe fn hide(&self) {
        if let Some(hwnd) = self.hwnd.get() {
            if IsWindow(hwnd) != 0 {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
        self.card.borrow_mut().take();
        self.decoder.borrow_mut().take();
    }

    unsafe fn window(&self, parent: HWND) -> Option<HWND> {
        if let Some(hwnd) = self.hwnd.get().filter(|&h| IsWindow(h) != 0) {
            return Some(hwnd);
        }
        let instance = GetModuleHandleW(null());
        let class = wide(CLASS);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return None;
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
            class.as_ptr(),
            wide("剪贴板图片预览").as_ptr(),
            WS_POPUP | WS_BORDER,
            0,
            0,
            0,
            0,
            parent,
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return None;
        }
        #[cfg(test)]
        crate::island::panel_review::cloak(hwnd);
        self.hwnd.set(Some(hwnd));
        Some(hwnd)
    }

    pub(super) unsafe fn show(&self, parent: HWND, id: u64) {
        if self.active() == Some(id) {
            return;
        }
        let snapshot = clipboard::snapshot();
        let Some(entry) = snapshot.entries.iter().find(|e| e.id == id) else {
            return;
        };
        let Content::Image {
            width,
            height,
            thumb,
            ..
        } = entry.content.as_ref()
        else {
            return;
        };
        let d = dpi(parent);
        let Some(hwnd) = self.window(parent) else {
            return;
        };
        let opening = IsWindowVisible(hwnd) == 0;
        // 首次显示时选定固定的画框。横图、竖图、方图只在框内切换，不移动、不重建窗口。
        if opening {
            let mut bounds = RECT::default();
            GetWindowRect(parent, &mut bounds);
            let work = crate::island::dock::work_area(parent);
            let Some(target) = placement(bounds, work, bounds, d, 1, 1) else {
                return;
            };
            panel::place(
                hwnd,
                POINT {
                    x: target.left,
                    y: target.top,
                },
                target.right - target.left,
                target.bottom - target.top,
            );
        }
        let mut area = RECT::default();
        GetClientRect(hwnd, &mut area);
        let region = picture(area, d);
        let target = fit_thumb(region, *width, *height);
        let size = [
            (target.right - target.left) as u32,
            (target.bottom - target.top) as u32,
        ];
        let (send, ready) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let source = entry.content.clone();
        self.card.replace(Some(Card {
            id,
            source: source.clone(),
            cancel: cancel.clone(),
            ready,
            image: None,
        }));
        if opening {
            panel::style(hwnd);
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        InvalidateRect(hwnd, null(), 0);
        if (*width, *height) == (thumb.width, thumb.height)
            || (size[0] <= thumb.width && size[1] <= thumb.height)
        {
            return;
        }
        // 不跨线程投递裸指针。每张卡片独享一个结果通道，过期帧无法覆盖新预览。
        let mut slot = self.decoder.borrow_mut();
        if slot.is_none() {
            *slot = Decoder::start();
        }
        let job = Request {
            source,
            size,
            cancel,
            send,
            target: hwnd as usize,
        };
        if slot.as_ref().is_some_and(|d| !d.submit(job)) {
            *slot = None;
        }
    }

    unsafe fn paint(&self, hwnd: HWND) {
        let mut ps = PAINTSTRUCT::default();
        let dest = BeginPaint(hwnd, &mut ps);
        let d = dpi(hwnd);
        let mut area = RECT::default();
        GetClientRect(hwnd, &mut area);
        panel::buffer(dest, ps.rcPaint, |dc| {
            let fill = panel::surface();
            panel::solid(dc, area, fill);
            let current = self.card.borrow();
            let Some(card) = current.as_ref() else { return };
            let Content::Image {
                width,
                height,
                thumb,
                ..
            } = card.source.as_ref()
            else {
                return;
            };
            let image = card.image.as_ref().unwrap_or(thumb);
            let bounds = picture(area, d);
            draw_thumb(dc, d, bounds, image, fill, true);
            let middle = area.right / 2;
            let mut left = RECT {
                left: bounds.left + scale(2, d),
                top: bounds.bottom,
                right: middle + scale(34, d),
                bottom: area.bottom,
            };
            let mut right = RECT {
                left: left.right,
                top: left.top,
                right: bounds.right - scale(2, d),
                bottom: left.bottom,
            };
            let compact = area.right < scale(236, d);
            if compact {
                left.right = right.right;
                right.left = left.left;
                left.bottom = (left.top + left.bottom) / 2;
                right.top = left.bottom;
            }
            label(
                dc,
                d,
                left,
                &format!("{width} × {height} 像素"),
                (if compact { 11 } else { 13 }, 600, primary()),
                if compact { DT_CENTER } else { DT_LEFT },
            );
            label(
                dc,
                d,
                right,
                &clipboard_size(card.source.bytes()),
                (12, 400, secondary()),
                if compact { DT_CENTER } else { DT_RIGHT },
            );
        });
        EndPaint(hwnd, &ps);
    }
}

#[cfg(test)]
#[test]
fn preview_is_outside_the_whole_flyout_on_all_edges() {
    for d in [96, 144, 240, 288] {
        let s = |x| scale(x, d);
        let work = RECT {
            left: s(-1140),
            top: s(-360),
            right: s(180),
            bottom: s(440),
        };
        for (x, y) in [
            (-1140, -360),
            (-200, -360),
            (-1140, -30),
            (-200, -30),
            (-680, -160),
        ] {
            let panel = RECT {
                left: s(x),
                top: s(y),
                right: s(x + 380),
                bottom: s(y + 470),
            };
            for (w, h) in [(16, 9), (10, 10), (9, 16), (1, 4000), (8000, 1)] {
                let card = placement(panel, work, panel, d, w, h).unwrap();
                assert!(
                    card.left >= work.left
                        && card.top >= work.top
                        && card.right <= work.right
                        && card.bottom <= work.bottom
                );
                assert!(
                    card.left >= panel.right
                        || card.right <= panel.left
                        || card.top >= panel.bottom
                        || card.bottom <= panel.top
                );
            }
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        #[cfg(test)]
        WM_SHOWWINDOW => {
            let view = grid::state(GetWindow(hwnd, GW_OWNER));
            let n = &view.preview.visibility_changes;
            n.set(n.get() + 1);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_PAINT => {
            grid::state(GetWindow(hwnd, GW_OWNER)).preview.paint(hwnd);
            0
        }
        LOADED => {
            let state = grid::state(GetWindow(hwnd, GW_OWNER));
            if let Some(card) = state.preview.card.borrow_mut().as_mut() {
                if let Ok(image) = card.ready.try_recv() {
                    card.image = Some(image);
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
