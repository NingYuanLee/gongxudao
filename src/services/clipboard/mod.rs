//! 剪贴板：监听系统剪贴板变化，记录文字与图片历史并保存到本机数据目录。
//!
//! 负责读取、去重、容量淘汰、本地持久化与写回系统剪贴板；不负责界面绘制。
mod images;
use crate::commands::CLIPBOARD_CHANGED;
use crate::wide;
use images::{thumbnail, Png};
use std::{
    collections::{HashSet, VecDeque},
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
        Arc, Mutex, OnceLock,
    },
    thread,
};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HANDLE, HWND, LPARAM, LRESULT, WPARAM},
    System::{
        DataExchange::{
            AddClipboardFormatListener, CloseClipboard, EmptyClipboard, EnumClipboardFormats,
            GetClipboardData, GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW,
            RemoveClipboardFormatListener, SetClipboardData,
        },
        LibraryLoader::GetModuleHandleW,
        Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
        Threading::Sleep,
    },
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostMessageW,
        RegisterClassW, TranslateMessage, HWND_MESSAGE, MSG, WM_CLIPBOARDUPDATE, WNDCLASSW,
    },
};

/// 本地保留的文字与图片条数上限、总占用上限和单条限额。
pub const MAX_TEXT_ENTRIES: usize = 100;
pub const MAX_IMAGE_ENTRIES: usize = 30;
pub const MAX_TOTAL_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_TEXT_CHARS: usize = 20_000;
pub const MAX_IMAGE_SIDE: u32 = 10_000;
pub const MAX_IMAGE_PIXELS: u64 = 24_000_000;
pub const MAX_IMAGE_FILE_BYTES: usize = 20 * 1024 * 1024;
/// 缩略图的物理像素边界。
pub const THUMB_MAX_WIDTH: u32 = 192;
pub const THUMB_MAX_HEIGHT: u32 = 128;
/// 从剪贴板读取单张图片原始数据的字节上限（原始 DIB 比编码后的 PNG 大）。
const MAX_RAW_IMAGE_BYTES: usize = 128 * 1024 * 1024;
const CF_DIB_ID: u32 = 8;
const CF_UNICODETEXT_ID: u32 = 13;
const CF_DIBV5_ID: u32 = 17;
const OPEN_RETRIES: u32 = 15;

#[derive(Clone)]
pub struct Thumb {
    pub width: u32,
    pub height: u32,
    /// RGBA8 直通 alpha，按行优先。
    pub rgba: Vec<u8>,
}

#[derive(Clone)]
pub enum Content {
    Text(String),
    Image {
        width: u32,
        height: u32,
        /// 成功保存后只保留文件位置和校验信息。
        png: Png,
        thumb: Thumb,
    },
}

impl Content {
    pub(crate) fn bytes(&self) -> usize {
        match self {
            Content::Text(text) => text.len(),
            Content::Image { png, .. } => png.len(),
        }
    }
    /// 仅在用户悬停时从已校验的 PNG 读取，输出受显示尺寸限制，避免整张大图常驻。
    pub(crate) fn preview(&self, bounds: [u32; 2], cancel: &AtomicBool) -> Option<Thumb> {
        let Self::Image {
            width, height, png, ..
        } = self
        else {
            return None;
        };
        let data = png.read().ok()?;
        images::preview(
            &data,
            *width,
            *height,
            bounds.map(|size| size.clamp(1, 1536)),
            || cancel.load(Ordering::Acquire),
        )
        .ok()
    }
    fn same(&self, other: &Content) -> bool {
        match (self, other) {
            (Content::Text(a), Content::Text(b)) => a == b,
            (Content::Image { png: a, .. }, Content::Image { png: b, .. }) => a.same(b),
            _ => false,
        }
    }
    fn is_text(&self) -> bool {
        matches!(self, Content::Text(_))
    }
    fn acceptable(&self) -> bool {
        match self {
            Content::Text(text) => text_acceptable(text),
            Content::Image { width, height, .. } => image_size_ok(*width, *height),
        }
    }
}

fn text_acceptable(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= MAX_TEXT_CHARS
}

fn image_size_ok(width: u32, height: u32) -> bool {
    width > 0
        && height > 0
        && width <= MAX_IMAGE_SIDE
        && height <= MAX_IMAGE_SIDE
        && width as u64 * height as u64 <= MAX_IMAGE_PIXELS
}

#[derive(Clone)]
pub struct Entry {
    pub id: u64,
    pub content: Arc<Content>,
}

#[derive(Clone)]
pub struct Snapshot {
    pub entries: Arc<[Entry]>,
    pub revision: u64,
    pub bytes: usize,
    pub warning: Option<&'static str>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            entries: Arc::from(Vec::<Entry>::new()),
            revision: 0,
            bytes: 0,
            warning: None,
        }
    }
}

struct Store {
    entries: VecDeque<Entry>,
    next_id: u64,
    revision: u64,
    bytes: usize,
    cached: Snapshot,
    dir: Option<PathBuf>,
}

impl Store {
    fn new(dir: Option<PathBuf>) -> Self {
        Self {
            entries: VecDeque::new(),
            next_id: 1,
            revision: 0,
            bytes: 0,
            cached: Snapshot::default(),
            dir,
        }
    }
    fn refresh(&mut self) {
        self.cached = Snapshot {
            entries: Arc::from(self.entries.iter().cloned().collect::<Vec<_>>()),
            revision: self.revision,
            bytes: self.bytes,
            warning: self.cached.warning,
        };
    }
    /// 索引提交前保留上次快照。新增记录允许短暂留在内存，删除操作必须在磁盘上成功。
    fn finish(&mut self, deleting: bool) {
        let result = self.persist();
        self.cached.warning = match result {
            Ok(true) => None,
            Ok(false) => Some("部分图片未能清理，请稍后重试"),
            Err(_) if deleting => {
                self.entries = self.cached.entries.iter().cloned().collect();
                self.bytes = self.cached.bytes;
                Some("删除未保存，已保留记录，请重试")
            }
            Err(_) => Some("保存失败，新记录暂存在内存中"),
        };
        self.revision = self.revision.wrapping_add(1);
        self.refresh();
    }

    // 原生列表以正数记录 ID，负数用于表示删除热区，零为无选项。
    fn allocate(&mut self) -> u64 {
        loop {
            let candidate = self.next_id;
            self.next_id = if candidate >= i64::MAX as u64 {
                1
            } else {
                candidate + 1
            };
            if (1..=i64::MAX as u64).contains(&candidate)
                && !self.entries.iter().any(|e| e.id == candidate)
            {
                return candidate;
            }
        }
    }

    /// 追加或置顶一条内容；返回历史是否发生变化。
    fn submit(&mut self, content: Content) -> bool {
        if !content.acceptable() {
            return false;
        }
        let bytes = content.bytes();
        if bytes > MAX_TOTAL_BYTES {
            return false;
        }
        if let Some(position) = self.entries.iter().position(|e| e.content.same(&content)) {
            if position == 0 {
                return false;
            }
            let entry = self.entries.remove(position).unwrap();
            self.entries.push_front(entry);
            self.finish(false);
            return true;
        }
        let id = self.allocate();
        self.entries.push_front(Entry {
            id,
            content: Arc::new(content),
        });
        self.bytes += bytes;
        self.enforce_limits();
        self.finish(false);
        true
    }
    fn enforce_limits(&mut self) {
        while self.entries.iter().filter(|e| e.content.is_text()).count() > MAX_TEXT_ENTRIES {
            let Some(index) = self.entries.iter().rposition(|e| e.content.is_text()) else {
                break;
            };
            if let Some(entry) = self.entries.remove(index) {
                self.bytes = self.bytes.saturating_sub(entry.content.bytes());
            }
        }
        while self.entries.iter().filter(|e| !e.content.is_text()).count() > MAX_IMAGE_ENTRIES {
            let Some(index) = self.entries.iter().rposition(|e| !e.content.is_text()) else {
                break;
            };
            if let Some(entry) = self.entries.remove(index) {
                self.bytes = self.bytes.saturating_sub(entry.content.bytes());
            }
        }
        while self.bytes > MAX_TOTAL_BYTES {
            let Some(entry) = self.entries.pop_back() else {
                self.bytes = 0;
                break;
            };
            self.bytes = self.bytes.saturating_sub(entry.content.bytes());
        }
    }
    fn remove(&mut self, id: u64) -> bool {
        let Some(position) = self.entries.iter().position(|e| e.id == id) else {
            return false;
        };
        if let Some(entry) = self.entries.remove(position) {
            self.bytes = self.bytes.saturating_sub(entry.content.bytes());
        }
        self.finish(true);
        true
    }
    fn clear(&mut self) {
        if self.entries.is_empty() && self.cached.warning.is_none() {
            return;
        }
        self.entries.clear();
        self.bytes = 0;
        self.finish(true);
    }
    /// 返回索引提交后的图片清理结果。索引已替换时，不能因为文件被占用而恢复旧索引。
    fn persist(&mut self) -> io::Result<bool> {
        let Some(dir) = &self.dir else {
            return Ok(true);
        };
        fs::create_dir_all(dir)?;
        let mut items = Vec::with_capacity(self.entries.len());
        let mut referenced = HashSet::new();
        let mut saved = Vec::new();
        for (position, entry) in self.entries.iter().enumerate() {
            match &*entry.content {
                Content::Text(text) => items.push(serde_json::json!({
                    "kind": "text",
                    "id": entry.id,
                    "text": text,
                })),
                Content::Image {
                    width, height, png, ..
                } => {
                    let file = png.filename(entry.id);
                    if let Some(data) = png.pending() {
                        write_atomic(dir, &file, data)?;
                        saved.push((position, dir.join(&file)));
                    }
                    referenced.insert(file.clone());
                    items.push(serde_json::json!({
                        "kind": "image",
                        "id": entry.id,
                        "width": width,
                        "height": height,
                        "file": file,
                    }));
                }
            }
        }
        let index = serde_json::json!({
            "version": 1,
            "next_id": self.next_id,
            "entries": items,
        });
        let bytes = serde_json::to_vec(&index).map_err(io::Error::other)?;
        write_atomic(dir, "index.json", &bytes)?;
        // 新条目尚未发布给面板。失败时仍可从内存复制，下次持久化会重试。
        for (position, path) in saved {
            if let Content::Image { png, .. } = Arc::make_mut(&mut self.entries[position].content) {
                png.saved(path);
            }
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return Ok(false);
        };
        let mut clean = true;
        for result in entries {
            let Ok(item) = result else {
                clean = false;
                continue;
            };
            let name = item.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if valid_image_name(name)
                && !referenced.contains(name)
                && fs::remove_file(item.path()).is_err()
            {
                clean = false;
            }
        }
        Ok(clean)
    }
    fn load(&mut self) {
        let Some(dir) = self.dir.clone() else {
            return;
        };
        // 历史文本即使每个字符都按六字节 JSON 转义，加上图像元数据也应小于此上限。
        let path = dir.join("index.json");
        const LIMIT: u64 = (MAX_TEXT_ENTRIES * MAX_TEXT_CHARS * 6 + 256 * 1024) as u64;
        if !fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= LIMIT) {
            return;
        }
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            return;
        };
        let Some(items) = value.get("entries").and_then(serde_json::Value::as_array) else {
            return;
        };
        let mut entries = VecDeque::new();
        let mut ids = HashSet::new();
        let mut bytes = 0usize;
        let (mut texts, mut images) = (0, 0);
        for item in items {
            if texts == MAX_TEXT_ENTRIES && images == MAX_IMAGE_ENTRIES {
                break;
            }
            let id = item
                .get("id")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            if id == 0 || id > i64::MAX as u64 || ids.contains(&id) {
                continue;
            }
            match item.get("kind").and_then(serde_json::Value::as_str) {
                Some("text") if texts < MAX_TEXT_ENTRIES => {
                    let Some(text) = item.get("text").and_then(serde_json::Value::as_str) else {
                        continue;
                    };
                    if !text_acceptable(text) {
                        continue;
                    }
                    if bytes + text.len() > MAX_TOTAL_BYTES {
                        break;
                    }
                    texts += 1;
                    ids.insert(id);
                    bytes += text.len();
                    entries.push_back(Entry {
                        id,
                        content: Arc::new(Content::Text(text.to_string())),
                    });
                }
                Some("image") if images < MAX_IMAGE_ENTRIES => {
                    let dimension = |k: &str| u32::try_from(item.get(k)?.as_u64()?).ok();
                    let (Some(width), Some(height)) = (dimension("width"), dimension("height"))
                    else {
                        continue;
                    };
                    let Some(file) = item.get("file").and_then(serde_json::Value::as_str) else {
                        continue;
                    };
                    if !valid_image_name(file)
                        || file != format!("img-{id}.png")
                        || !image_size_ok(width, height)
                    {
                        continue;
                    }
                    let Some((png, thumb)) = Png::restore(dir.join(file), width, height) else {
                        continue;
                    };
                    if bytes + png.len() > MAX_TOTAL_BYTES {
                        break;
                    }
                    images += 1;
                    ids.insert(id);
                    bytes += png.len();
                    entries.push_back(Entry {
                        id,
                        content: Arc::new(Content::Image {
                            width,
                            height,
                            png,
                            thumb,
                        }),
                    });
                }
                _ => {}
            }
        }
        let highest = entries.iter().map(|e| e.id + 1).max().unwrap_or(1);
        let saved_next = value
            .get("next_id")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1);
        self.entries = entries;
        self.next_id = saved_next.max(highest).max(1);
        if self.next_id > i64::MAX as u64 {
            self.next_id = 1;
        }
        self.bytes = bytes;
        self.enforce_limits();
        self.revision += 1;
        self.refresh();
    }
}

fn valid_image_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("img-") else {
        return false;
    };
    let Some(id) = rest.strip_suffix(".png") else {
        return false;
    };
    !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
}

fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(dir.join(name)).map_err(|error| error.error)?;
    Ok(())
}

fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("Gongxudao").join("clipboard"))
}

/// 编码、校验与写盘都在写端。界面只短暂锁住发布槽来克隆 Arc。
struct History {
    writer: Mutex<Store>,
    visible: Mutex<Snapshot>,
}
impl History {
    fn new(dir: Option<PathBuf>) -> Self {
        Self {
            writer: Mutex::new(Store::new(dir)),
            visible: Mutex::new(Snapshot::default()),
        }
    }
    fn change<T>(&self, edit: impl FnOnce(&mut Store) -> T) -> T {
        let mut store = self.writer.lock().unwrap();
        let answer = edit(&mut store);
        let previous = std::mem::replace(&mut *self.visible.lock().unwrap(), store.cached.clone());
        drop(store);
        drop(previous);
        answer
    }
    fn snapshot(&self) -> Snapshot {
        self.visible.lock().unwrap().clone()
    }
}
fn history() -> &'static History {
    static HISTORY: OnceLock<History> = OnceLock::new();
    HISTORY.get_or_init(|| History::new(data_dir()))
}

static ENABLED: AtomicBool = AtomicBool::new(true);
static IGNORED_SEQUENCE: AtomicU32 = AtomicU32::new(0);
/// 串行化自身写回与监听读取，避免监听线程在记录忽略序号前先读到自身写回。
static WRITE_GATE: Mutex<()> = Mutex::new(());
static OWNER: AtomicIsize = AtomicIsize::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);

/// 是否开启剪贴板监听。
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_enabled(value: bool) {
    ENABLED.store(value, Ordering::Relaxed);
}

pub fn snapshot() -> Snapshot {
    history().snapshot()
}

pub fn has_history() -> bool {
    !history().visible.lock().unwrap().entries.is_empty()
}

pub fn clear() {
    history().change(Store::clear);
    notify_owner();
}

pub fn remove(id: u64) {
    if history().change(|s| s.remove(id)) {
        notify_owner();
    }
}

fn notify_owner() {
    let owner = OWNER.load(Ordering::Relaxed) as HWND;
    if !owner.is_null() {
        unsafe {
            PostMessageW(owner, CLIPBOARD_CHANGED, 0, 0);
        }
    }
}

/// 启动剪贴板监听线程并记录通知主岛用的窗口句柄；重复调用只更新句柄与开关。
pub fn init(owner: HWND, enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
    OWNER.store(owner as isize, Ordering::Relaxed);
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = thread::Builder::new()
        .name("clipboard".into())
        .spawn(listen);
    if spawned.is_err() {
        STARTED.store(false, Ordering::Release);
    }
}

fn listen() {
    unsafe {
        history().change(Store::load);
        if has_history() {
            notify_owner();
        }
        let class = wide("GongxudaoClipboardListener");
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(listener_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        if AddClipboardFormatListener(hwnd) == 0 {
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        RemoveClipboardFormatListener(hwnd);
    }
}

unsafe extern "system" fn listener_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE {
        handle_clipboard_update(hwnd);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe fn handle_clipboard_update(hwnd: HWND) {
    let content = {
        let _gate = WRITE_GATE.lock().unwrap();
        if !ENABLED.load(Ordering::Relaxed) {
            return;
        }
        let sequence = GetClipboardSequenceNumber();
        if sequence != 0 && sequence == IGNORED_SEQUENCE.load(Ordering::Relaxed) {
            return;
        }
        let Some(content) = read_clipboard(hwnd) else {
            return;
        };
        content
    };
    let changed = history().change(|s| s.submit(content));
    if changed {
        notify_owner();
    }
}

unsafe fn open_with_retry(hwnd: HWND) -> bool {
    for attempt in 0..OPEN_RETRIES {
        if OpenClipboard(hwnd) != 0 {
            return true;
        }
        if attempt + 1 < OPEN_RETRIES {
            Sleep(10);
        }
    }
    false
}

unsafe fn clipboard_formats() -> Vec<u32> {
    let mut formats = Vec::new();
    let mut format = EnumClipboardFormats(0);
    while format != 0 && formats.len() < 256 {
        formats.push(format);
        format = EnumClipboardFormats(format);
    }
    formats
}

fn registered_format(name: &str) -> u32 {
    let name = wide(name);
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

unsafe fn can_include_allowed(format: u32) -> bool {
    let handle = GetClipboardData(format);
    if handle.is_null() || GlobalSize(handle) < 4 {
        return false;
    }
    let pointer = GlobalLock(handle) as *const u32;
    if pointer.is_null() {
        return false;
    }
    let value = *pointer;
    GlobalUnlock(handle);
    value != 0
}

/// 打开剪贴板期间只检查格式并取原始数据，解析与编码放到关闭剪贴板之后。
enum OpenedClipboard {
    Text(String),
    /// 按优先级排列的图片格式：(剪贴板格式 ID, 是否为 PNG 编码)。
    Image(Vec<(u32, bool)>),
}

unsafe fn inspect_open_clipboard() -> Option<OpenedClipboard> {
    let formats = clipboard_formats();
    if formats.is_empty() {
        return None;
    }
    let exclude = registered_format("ExcludeClipboardContentFromMonitorProcessing");
    if exclude != 0 && formats.contains(&exclude) {
        return None;
    }
    let can_include = registered_format("CanIncludeClipboardHistory");
    if can_include != 0 && formats.contains(&can_include) && !can_include_allowed(can_include) {
        return None;
    }
    if formats.contains(&CF_UNICODETEXT_ID) {
        return Some(OpenedClipboard::Text(read_unicode_text()?));
    }
    let mut candidates = Vec::new();
    if formats.contains(&CF_DIBV5_ID) {
        candidates.push((CF_DIBV5_ID, false));
    }
    let png_format = registered_format("PNG");
    if png_format != 0 && formats.contains(&png_format) {
        candidates.push((png_format, true));
    }
    if formats.contains(&CF_DIB_ID) {
        candidates.push((CF_DIB_ID, false));
    }
    (!candidates.is_empty()).then_some(OpenedClipboard::Image(candidates))
}

unsafe fn read_clipboard(hwnd: HWND) -> Option<Content> {
    if !open_with_retry(hwnd) {
        return None;
    }
    let sequence = GetClipboardSequenceNumber();
    let opened = inspect_open_clipboard();
    CloseClipboard();
    match opened? {
        OpenedClipboard::Text(text) => text_acceptable(&text).then_some(Content::Text(text)),
        OpenedClipboard::Image(candidates) => {
            for (format, png) in candidates {
                if !open_with_retry(hwnd) {
                    return None;
                }
                if GetClipboardSequenceNumber() != sequence {
                    CloseClipboard();
                    return None;
                }
                let data = clipboard_bytes(format, MAX_RAW_IMAGE_BYTES);
                CloseClipboard();
                let Some(data) = data else {
                    continue;
                };
                let parsed = if png {
                    decode_png(&data)
                } else {
                    dib_to_rgba(&data)
                };
                drop(data);
                if let Ok((width, height, rgba)) = parsed {
                    return image_content(width, height, &rgba);
                }
            }
            None
        }
    }
}

unsafe fn clipboard_bytes(format: u32, limit: usize) -> Option<Vec<u8>> {
    let handle = GetClipboardData(format);
    if handle.is_null() {
        return None;
    }
    let size = GlobalSize(handle);
    if size == 0 || size > limit {
        return None;
    }
    let pointer = GlobalLock(handle) as *const u8;
    if pointer.is_null() {
        return None;
    }
    let bytes = std::slice::from_raw_parts(pointer, size).to_vec();
    GlobalUnlock(handle);
    Some(bytes)
}

unsafe fn read_unicode_text() -> Option<String> {
    let handle = GetClipboardData(CF_UNICODETEXT_ID);
    if handle.is_null() {
        return None;
    }
    let size = GlobalSize(handle);
    if size < 2 {
        return None;
    }
    let pointer = GlobalLock(handle) as *const u16;
    if pointer.is_null() {
        return None;
    }
    let count = size / 2;
    let slice = std::slice::from_raw_parts(pointer, count);
    let len = slice.iter().position(|&c| c == 0).unwrap_or(count);
    let text = String::from_utf16_lossy(&slice[..len]);
    GlobalUnlock(handle);
    Some(text)
}

fn image_content(width: u32, height: u32, rgba: &[u8]) -> Option<Content> {
    if !image_size_ok(width, height) {
        return None;
    }
    let png = encode_png(width, height, rgba).ok()?;
    if png.len() > MAX_IMAGE_FILE_BYTES {
        return None;
    }
    let thumb = thumbnail(rgba, width, height);
    Some(Content::Image {
        width,
        height,
        png: png.into(),
        thumb,
    })
}

fn read_u16(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

fn read_u32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn read_i32(data: &[u8], offset: usize) -> i32 {
    read_u32(data, offset) as i32
}

fn write_u16(data: &mut [u8], offset: usize, value: u16) {
    data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// 解析 CF_DIB／CF_DIBV5 数据，返回 RGBA8 直通 alpha 像素。
fn dib_to_rgba(data: &[u8]) -> Result<(u32, u32, Vec<u8>), ()> {
    if data.len() < 40 {
        return Err(());
    }
    let header = read_u32(data, 0) as usize;
    if header < 40 || header > data.len() {
        return Err(());
    }
    let width = read_i32(data, 4);
    let height = read_i32(data, 8);
    let planes = read_u16(data, 12);
    let bpp = read_u16(data, 14);
    let compression = read_u32(data, 16);
    let colors_used = read_u32(data, 32) as usize;
    if width <= 0 || height == 0 || planes != 1 {
        return Err(());
    }
    let (w, h) = (width as u32, height.unsigned_abs());
    if !image_size_ok(w, h) {
        return Err(());
    }
    let top_down = height < 0;
    let bi_rgb = compression == 0;
    let bi_bitfields = compression == 3;
    let (offset, stride, use_alpha) = match bpp {
        24 if bi_rgb => {
            let stride = (w as usize * 3 + 3) & !3;
            (header, stride, false)
        }
        32 if bi_rgb => {
            let stride = w as usize * 4;
            // V4／V5 头才携带可信 alpha；旧式 32 位 DIB 的 alpha 字节常为 0。
            (header + colors_used * 4, stride, header >= 108)
        }
        32 if bi_bitfields && header >= 108 => {
            let red = read_u32(data, 40);
            let green = read_u32(data, 44);
            let blue = read_u32(data, 48);
            let alpha = read_u32(data, 52);
            if red != 0x00FF_0000
                || green != 0x0000_FF00
                || blue != 0x0000_00FF
                || (alpha != 0 && alpha != 0xFF00_0000)
            {
                return Err(());
            }
            (header, w as usize * 4, alpha == 0xFF00_0000)
        }
        _ => return Err(()),
    };
    let needed = offset
        .checked_add(stride.checked_mul(h as usize).ok_or(())?)
        .ok_or(())?;
    if needed > data.len() {
        return Err(());
    }
    let mut rgba = vec![0u8; w as usize * h as usize * 4];
    let mut any_alpha = false;
    for y in 0..h as usize {
        let source_y = if top_down { y } else { h as usize - 1 - y };
        let row = offset + source_y * stride;
        for x in 0..w as usize {
            let destination = (y * w as usize + x) * 4;
            match bpp {
                24 => {
                    let source = row + x * 3;
                    rgba[destination] = data[source + 2];
                    rgba[destination + 1] = data[source + 1];
                    rgba[destination + 2] = data[source];
                    rgba[destination + 3] = 255;
                }
                _ => {
                    let source = row + x * 4;
                    let alpha = data[source + 3];
                    any_alpha |= alpha != 0;
                    rgba[destination] = data[source + 2];
                    rgba[destination + 1] = data[source + 1];
                    rgba[destination + 2] = data[source];
                    rgba[destination + 3] = if use_alpha { alpha } else { 255 };
                }
            }
        }
    }
    if use_alpha && !any_alpha {
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
    }
    Ok((w, h, rgba))
}

fn decode_png(data: &[u8]) -> Result<(u32, u32, Vec<u8>), ()> {
    let mut decoder = png::Decoder::new(io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| ())?;
    if !image_size_ok(reader.info().width, reader.info().height) {
        return Err(());
    }
    let mut buffer = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).map_err(|_| ())?;
    let (width, height) = (info.width, info.height);
    if !image_size_ok(width, height) {
        return Err(());
    }
    let bytes = &buffer[..info.buffer_size()];
    let pixels = match info.color_type {
        png::ColorType::Rgba => {
            buffer.truncate(info.buffer_size());
            buffer
        }
        png::ColorType::Rgb => bytes
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => bytes.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => bytes
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Indexed => return Err(()),
    };
    if pixels.len() != width as usize * height as usize * 4 {
        return Err(());
    }
    Ok((width, height, pixels))
}

fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, ()> {
    let mut output = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut output, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|_| ())?;
        writer.write_image_data(rgba).map_err(|_| ())?;
        writer.finish().map_err(|_| ())?;
    }
    Ok(output)
}

/// CF_DIBV5 和 CF_DIB 共用自底向上的 BGRA 像素。只在交给系统时分别附加格式头。
fn dib_pixels(rgba: &mut [u8], width: u32, height: u32) {
    let stride = width as usize * 4;
    let (top, bottom) = rgba.split_at_mut(height as usize / 2 * stride);
    for (a, b) in top
        .chunks_exact_mut(stride)
        .zip(bottom.rchunks_exact_mut(stride))
    {
        a.swap_with_slice(b);
    }
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
}

fn dib_header(width: u32, height: u32, alpha: bool) -> Vec<u8> {
    let size = if alpha { 124 } else { 40 };
    let mut header = vec![0u8; size];
    write_u32(&mut header, 0, size as u32);
    write_u32(&mut header, 4, width);
    write_u32(&mut header, 8, height);
    write_u16(&mut header, 12, 1);
    write_u16(&mut header, 14, 32);
    write_u32(&mut header, 20, width * height * 4);
    if alpha {
        write_u32(&mut header, 16, 3);
        write_u32(&mut header, 40, 0x00FF_0000);
        write_u32(&mut header, 44, 0x0000_FF00);
        write_u32(&mut header, 48, 0x0000_00FF);
        write_u32(&mut header, 52, 0xFF00_0000);
        write_u32(&mut header, 56, 0x7352_4742);
    }
    header
}

unsafe fn allocate_global(header: &[u8], bytes: &[u8]) -> Option<HANDLE> {
    let handle = GlobalAlloc(GMEM_MOVEABLE, header.len().checked_add(bytes.len())?);
    if handle.is_null() {
        return None;
    }
    let pointer = GlobalLock(handle) as *mut u8;
    if pointer.is_null() {
        GlobalFree(handle);
        return None;
    }
    std::ptr::copy_nonoverlapping(header.as_ptr(), pointer, header.len());
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.add(header.len()), bytes.len());
    GlobalUnlock(handle);
    Some(handle)
}

unsafe fn write_text_clipboard(text: &str) -> Result<(), String> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
    open_for_write()?;
    let _ = EmptyClipboard();
    let success = match allocate_global(&[], bytes) {
        Some(handle) => {
            if SetClipboardData(CF_UNICODETEXT_ID, handle).is_null() {
                let _ = GlobalFree(handle);
                false
            } else {
                true
            }
        }
        None => false,
    };
    CloseClipboard();
    if success {
        Ok(())
    } else {
        Err("写回剪贴板失败".into())
    }
}

unsafe fn write_image_clipboard(png: &[u8]) -> Result<(), String> {
    let (width, height, mut pixels) =
        decode_png(png).map_err(|_| "图片数据无法读取".to_string())?;
    dib_pixels(&mut pixels, width, height);
    let blocks = [
        (
            CF_DIBV5_ID,
            allocate_global(&dib_header(width, height, true), &pixels),
        ),
        (
            CF_DIB_ID,
            allocate_global(&dib_header(width, height, false), &pixels),
        ),
    ];
    drop(pixels);
    if blocks.iter().all(|(_, handle)| handle.is_none()) {
        return Err("图片写回所需内存不足".into());
    }
    if let Err(error) = open_for_write() {
        for (_, handle) in blocks {
            if let Some(handle) = handle {
                GlobalFree(handle);
            }
        }
        return Err(error);
    }
    let cleared = EmptyClipboard() != 0;
    let mut success = false;
    for (format, handle) in blocks {
        if let Some(handle) = handle {
            if cleared && !SetClipboardData(format, handle).is_null() {
                success = true;
            } else {
                GlobalFree(handle);
            }
        }
    }
    CloseClipboard();
    if success {
        Ok(())
    } else {
        Err("写回剪贴板失败".into())
    }
}

unsafe fn open_for_write() -> Result<(), String> {
    for attempt in 0..OPEN_RETRIES {
        if OpenClipboard(std::ptr::null_mut()) != 0 {
            return Ok(());
        }
        if attempt + 1 < OPEN_RETRIES {
            Sleep(10);
        }
    }
    Err("剪贴板被其他程序占用".into())
}

unsafe fn remember_write() {
    let sequence = GetClipboardSequenceNumber();
    IGNORED_SEQUENCE.store(sequence, Ordering::Relaxed);
}

/// 把指定条目写回系统剪贴板；自身写回不会再次被记录为新条目。
pub fn copy_entry(id: u64) -> Result<(), String> {
    let content = snapshot()
        .entries
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.content.clone())
        .ok_or_else(|| "该条记录已不存在".to_string())?;
    let _gate = WRITE_GATE.lock().unwrap();
    let result = unsafe {
        match &*content {
            Content::Text(text) => write_text_clipboard(text),
            Content::Image { png, .. } => {
                let bytes = png
                    .read()
                    .map_err(|_| "图片原文件已丢失或被修改，无法复制".to_string())?;
                write_image_clipboard(&bytes)
            }
        }
    };
    if result.is_ok() {
        unsafe {
            remember_write();
        }
    }
    result
}

/// 测试用：向全局历史写入一组示例条目，供面板预览测试使用。
#[cfg(test)]
pub(crate) fn fill_for_test() {
    history().change(|store| {
        store.entries.clear();
        store.bytes = 0;
        let _ = store.submit(Content::Text(
            "第一条：用于预览的较长文字，包含中文、English 与数字 12345，会在两行内截断显示。"
                .into(),
        ));
        let (width, height) = (64u32, 40u32);
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for (index, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = index as u32 % width;
            let y = index as u32 / width;
            pixel.copy_from_slice(&[(x * 4) as u8, (y * 6) as u8, 180, 255]);
        }
        let png = encode_png(width, height, &rgba).unwrap();
        let thumb = thumbnail(&rgba, width, height);
        let _ = store.submit(Content::Image {
            width,
            height,
            png: png.into(),
            thumb,
        });
        let _ = store.submit(Content::Text("第二条：最新复制的一段文字".into()));
        store.revision += 1;
        store.refresh();
    });
}

/// 只在隔离的窗口测试进程中使用，无系统剪贴板或文件读写。
#[cfg(test)]
pub(crate) fn panel_fixture() {
    let mut data = Store::new(None);
    let lines = [
        "把整理好的文件放进「周末出游」文件夹，明天早上出发前再核对一遍。",
        "会议纪要：周五下午三点确认设计稿，测试反馈统一记录在共享文档。",
        "一份热拿铁，少糖。",
        "颜色记录  #97D8B6  #FEE9AE  #254E45",
        "沿着湖边的小路往南走，经过两座木桥，在白色灯塔前集合。记得带上画本和水彩笔。",
    ];
    for i in 0..100 {
        let line = lines[i % lines.len()];
        let body = if i < 95 {
            format!("{i}  {}", line.repeat(38))
        } else {
            line.into()
        };
        data.submit(Content::Text(body));
    }
    for i in 0_u32..30 {
        let (w, h) = [(256, 144), (160, 160), (108, 192), (240, 144), (288, 162)][i as usize % 5];
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let r = (x * 180 / w + 2 * i) as u8;
                let g = (y * 160 / h + 2 * i) as u8;
                rgba.extend_from_slice(&[r, g, 178, if i.is_multiple_of(2) { 180 } else { 255 }]);
            }
        }
        let png = encode_png(w, h, &rgba).unwrap();
        data.submit(Content::Image {
            width: w,
            height: h,
            png: png.into(),
            thumb: thumbnail(&rgba, w, h),
        });
    }
    assert_eq!(data.cached.entries.len(), 130);
    history().change(|store| *store = data);
}

/// 原生宣传预览仅在临时历史中装入事先导出的角色帧，完全不碰系统剪贴板。
#[cfg(test)]
pub(crate) fn showcase(root: &Path) {
    assert!(root.starts_with(Path::new(env!("CARGO_MANIFEST_DIR")).join("target")));
    let mut data = Store::new(None);
    for line in [
        "去天台看星星",
        "给花浇水，再泡一杯茶。",
        "周末去西湖写生，别忘了带画笔。",
        "晚霞是橘子汽水的颜色。",
        "共序岛 · 桌面伙伴",
    ] {
        data.submit(Content::Text(line.into()));
    }
    for i in (0..30).rev() {
        let data_path = root.join(format!("photo-{i}.png"));
        let bytes = fs::read(data_path).unwrap();
        let (w, h, rgba) = decode_png(&bytes).unwrap();
        assert!(data.submit(image_content(w, h, &rgba).unwrap()));
    }
    history().change(|s| *s = data);
}

#[cfg(test)]
mod tests;
