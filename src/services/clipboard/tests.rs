//! 通过合成内容和临时目录检查历史、原图与缩略图，不访问系统剪贴板。
use super::*;

fn temp_dir(prefix: &str) -> tempfile::TempDir {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target");
    fs::create_dir_all(&base).unwrap();
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(&base)
        .unwrap()
}

fn tiny_png(color: [u8; 4]) -> (Vec<u8>, Thumb) {
    let rgba = color.repeat(4);
    (encode_png(2, 2, &rgba).unwrap(), thumbnail(&rgba, 2, 2))
}

#[test]
fn text_validation_and_dedupe_move_to_front() {
    assert!(!text_acceptable("   \n\t "));
    assert!(text_acceptable("hello"));
    assert!(text_acceptable(&"字".repeat(MAX_TEXT_CHARS)));
    assert!(!text_acceptable(&"字".repeat(MAX_TEXT_CHARS + 1)));
    let mut store = Store::new(None);
    assert!(store.submit(Content::Text("first".into())));
    assert!(store.submit(Content::Text("second".into())));
    assert!(!store.submit(Content::Text("second".into())));
    assert_eq!(store.cached.entries.len(), 2);
    assert!(matches!(&*store.cached.entries[0].content, Content::Text(t) if t == "second"));
    assert!(store.submit(Content::Text("first".into())));
    assert_eq!(store.cached.entries.len(), 2);
    assert!(matches!(&*store.cached.entries[0].content, Content::Text(t) if t == "first"));
    assert!(!store.submit(Content::Text("   ".into())));
    assert!(!store.submit(Content::Image {
        width: MAX_IMAGE_SIDE + 1,
        height: 1,
        png: Vec::new().into(),
        thumb: Thumb {
            width: 0,
            height: 0,
            rgba: Vec::new()
        },
    }));
}

#[test]
fn limits_keep_newest_entries_and_oldest_are_evicted() {
    let mut store = Store::new(None);
    for i in 0..=MAX_TEXT_ENTRIES {
        assert!(store.submit(Content::Text(format!("text-{i}"))));
    }
    assert_eq!(store.entries.len(), MAX_TEXT_ENTRIES);
    assert!(
        matches!(&*store.entries.front().unwrap().content, Content::Text(t) if t == &format!("text-{}", MAX_TEXT_ENTRIES))
    );
    assert!(!store
        .entries
        .iter()
        .any(|e| matches!(&*e.content, Content::Text(t) if t == "text-0")));
    for i in 0..=MAX_IMAGE_ENTRIES {
        let (png, thumb) = tiny_png([i as u8, 0, 0, 255]);
        assert!(store.submit(Content::Image {
            width: 2,
            height: 2,
            png: png.into(),
            thumb
        }));
    }
    assert_eq!(
        store
            .entries
            .iter()
            .filter(|e| !e.content.is_text())
            .count(),
        MAX_IMAGE_ENTRIES
    );
    assert_eq!(
        store.entries.iter().filter(|e| e.content.is_text()).count(),
        MAX_TEXT_ENTRIES
    );
    // 总量超限时优先淘汰最旧的条目。
    let mut store = Store::new(None);
    store.entries.push_back(Entry {
        id: 1,
        content: Arc::new(Content::Text("old".into())),
    });
    store.entries.push_front(Entry {
        id: 2,
        content: Arc::new(Content::Text("new".into())),
    });
    store.bytes = MAX_TOTAL_BYTES + 1;
    store.enforce_limits();
    assert_eq!(store.entries.len(), 1);
    assert_eq!(store.entries[0].id, 2);
}

#[test]
fn persistence_round_trip_removes_orphan_files_and_clears() {
    let dir = temp_dir("gongxudao-clipboard-");
    let path = dir.path().to_path_buf();
    let (png, thumb) = tiny_png([10, 20, 30, 255]);
    let mut store = Store::new(Some(path.clone()));
    assert!(store.submit(Content::Text("hello".into())));
    assert!(store.submit(Content::Image {
        width: 2,
        height: 2,
        png: png.clone().into(),
        thumb
    }));
    let image_id = store.entries.front().unwrap().id;
    let text_file = path.join("index.json");
    let image_file = path.join(format!("img-{image_id}.png"));
    assert!(text_file.exists());
    assert!(image_file.exists());
    let mut loaded = Store::new(Some(path.clone()));
    loaded.load();
    assert_eq!(loaded.entries.len(), 2);
    assert!(
        matches!(&*loaded.entries[0].content, Content::Image { png: data, .. } if data.pending().is_none() && data.read().unwrap().as_ref()==png)
    );
    assert!(matches!(&*loaded.entries[1].content, Content::Text(text) if text == "hello"));
    // 移除图片条目后，孤立图片文件在持久化时被清理。
    assert!(loaded.remove(image_id));
    assert!(!image_file.exists());
    // 清空后剩余索引为空，重启不会再恢复。
    loaded.clear();
    let mut empty = Store::new(Some(path.clone()));
    empty.load();
    assert!(empty.entries.is_empty());
    // 损坏或越界的文件名不会被读取。
    assert!(valid_image_name("img-12.png"));
    assert!(!valid_image_name("../img-12.png"));
    assert!(!valid_image_name("img-12.jpg"));
    assert!(!valid_image_name("img-.png"));
}

#[test]
fn dib_and_dibv5_round_trip_with_alpha() {
    let rgba = vec![
        255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 255, 255, 255, 64,
    ];
    let mut pixels = rgba.clone();
    dib_pixels(&mut pixels, 2, 2);
    let dib = |alpha| [dib_header(2, 2, alpha), pixels.clone()].concat();
    let (w, h, parsed) = dib_to_rgba(&dib(true)).unwrap();
    assert_eq!((w, h), (2, 2));
    assert_eq!(parsed, rgba);
    // 旧式 32 位 CF_DIB（BI_RGB）不带透明通道，写回后按不透明读取。
    let legacy_dib = dib(false);
    assert_eq!(read_u32(&legacy_dib, 0), 40);
    let (w, h, parsed) = dib_to_rgba(&legacy_dib).unwrap();
    assert_eq!((w, h), (2, 2));
    assert_eq!(parsed[0..3], [255, 0, 0]);
    assert!(parsed
        .as_chunks::<4>()
        .0
        .iter()
        .all(|pixel| pixel[3] == 255));
    // 旧式 32 位 BI_RGB 忽略全零 alpha 字节。
    let mut legacy = dib(false);
    for pixel in legacy[40..].as_chunks_mut::<4>().0 {
        pixel[3] = 0;
    }
    let (_, _, parsed) = dib_to_rgba(&legacy).unwrap();
    assert!(parsed.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
}

#[test]
fn dib_rejects_invalid_headers_and_oversized_images() {
    assert!(dib_to_rgba(&[0u8; 10]).is_err());
    let mut header = vec![0u8; 40];
    write_u32(&mut header, 0, 40);
    write_u32(&mut header, 4, 10);
    write_u32(&mut header, 8, 10);
    write_u16(&mut header, 12, 1);
    write_u16(&mut header, 14, 32);
    assert!(dib_to_rgba(&header).is_err());
    write_u32(&mut header, 4, MAX_IMAGE_SIDE + 1);
    write_u16(&mut header, 14, 24);
    assert!(dib_to_rgba(&header).is_err());
}

#[test]
fn png_round_trip_and_thumbnail_fit_the_boundary() {
    let width = 400u32;
    let height = 200u32;
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for (index, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = index as u32 % width;
        let y = index as u32 / width;
        pixel.copy_from_slice(&[x as u8, y as u8, 200, if x < 200 { 255 } else { 128 }]);
    }
    let png = encode_png(width, height, &rgba).unwrap();
    let (w, h, decoded) = decode_png(&png).unwrap();
    assert_eq!((w, h), (width, height));
    assert_eq!(decoded, rgba);
    let thumb = thumbnail(&rgba, width, height);
    assert!(thumb.width <= THUMB_MAX_WIDTH && thumb.height <= THUMB_MAX_HEIGHT);
    assert_eq!((thumb.width, thumb.height), (192, 96));
    assert_eq!(thumb.rgba.len(), (thumb.width * thumb.height * 4) as usize);
    let (small_w, small_h) = (12u32, 10u32);
    let small = vec![255u8; (small_w * small_h * 4) as usize];
    let kept = thumbnail(&small, small_w, small_h);
    assert_eq!((kept.width, kept.height), (small_w, small_h));
    assert!(decode_png(b"not a png").is_err());
}

#[test]
fn stale_ids_and_missing_files_are_skipped_on_load() {
    let dir = temp_dir("gongxudao-clipboard-load-");
    fs::write(
        dir.path().join("index.json"),
        r#"{"version":1,"next_id":3,"entries":[{"kind":"text","id":1,"text":""},{"kind":"text","id":2,"text":"ok"},{"kind":"image","id":5,"width":2,"height":2,"file":"../escape.png"},{"kind":"text","id":2,"text":"dup"}]}"#,
    )
    .unwrap();
    let mut store = Store::new(Some(dir.path().to_path_buf()));
    store.load();
    assert_eq!(store.entries.len(), 1);
    assert!(matches!(&*store.entries[0].content, Content::Text(t) if t == "ok"));
    assert!(store.next_id >= 3);
    // 图像条目索引有效但文件缺失时跳过。
    fs::write(
        dir.path().join("index.json"),
        r#"{"version":1,"next_id":9,"entries":[{"kind":"image","id":4,"width":2,"height":2,"file":"img-4.png"}]}"#,
    )
    .unwrap();
    let mut store = Store::new(Some(dir.path().to_path_buf()));
    store.load();
    assert!(store.entries.is_empty());
    assert!(store.next_id >= 9);
}

fn image(entry: &Entry) -> (&Png, &Thumb) {
    let Content::Image { png, thumb, .. } = &*entry.content else {
        panic!("expected test image")
    };
    (png, thumb)
}

#[test]
fn stored_images_release_originals_and_keep_byte_count_and_order() {
    let dir = temp_dir("gongxudao-history-");
    let mut store = Store::new(Some(dir.path().to_owned()));
    let mut data = Vec::new();
    for n in 0..MAX_IMAGE_ENTRIES {
        let pixels = [34, n as u8, 54, 192].repeat(240 * 137);
        let raw = image_content(240, 137, &pixels).unwrap();
        data.push(encode_png(240, 137, &pixels).unwrap());
        assert!(store.submit(raw));
    }
    let total = data.iter().map(Vec::len).sum::<usize>();
    for _ in 0..2 {
        assert_eq!(store.cached.entries.len(), MAX_IMAGE_ENTRIES);
        assert_eq!(store.cached.bytes, total);
        for (entry, bytes) in store.cached.entries.iter().zip(data.iter().rev()) {
            let (png, thumb) = image(entry);
            assert!(png.pending().is_none());
            assert_eq!(png.read().unwrap().as_ref(), bytes);
            assert!(thumb.rgba.len() <= THUMB_MAX_WIDTH as usize * THUMB_MAX_HEIGHT as usize * 4);
        }
        store = Store::new(Some(dir.path().to_owned()));
        store.load();
    }
    let again = || image_content(240, 137, &[34, 0, 54, 192].repeat(240 * 137)).unwrap();
    assert!(store.submit(again()));
    assert!(!store.submit(again()));
    assert_eq!(store.cached.entries[0].id, 1);
    assert_eq!(store.cached.entries.len(), MAX_IMAGE_ENTRIES);
    assert_eq!(store.cached.bytes, total);
}

#[test]
fn failed_save_keeps_the_original_until_index_commit_and_recovers() {
    let dir = temp_dir("gongxudao-retry-");
    let mut store = Store::new(Some(dir.path().to_owned()));
    let index = dir.path().join("index.json");
    fs::create_dir(&index).unwrap();
    let pixels = [12, 32, 12, 157].repeat(9);
    let bytes = encode_png(3, 3, &pixels).unwrap();
    assert!(store.submit(image_content(3, 3, &pixels).unwrap()));
    let old = store.cached.clone();
    assert!(old.warning.is_some());
    assert_eq!(image(&old.entries[0]).0.pending().unwrap(), bytes);
    fs::remove_dir(&index).unwrap();
    assert!(store.submit(Content::Text("next".into())));
    let (png, _) = image(&store.cached.entries[1]);
    assert!(store.cached.warning.is_none());
    assert!(png.pending().is_none());
    assert_eq!(png.read().unwrap().as_ref(), bytes);
    assert_eq!(image(&old.entries[0]).0.read().unwrap().as_ref(), bytes);
}

#[test]
fn missing_or_changed_file_cannot_replace_the_selected_image() {
    let dir = temp_dir("gongxudao-modified-");
    let mut store = Store::new(Some(dir.path().to_owned()));
    let raw = || image_content(2, 2, &[7, 31, 58, 63].repeat(4)).unwrap();
    store.submit(raw());
    let entry = &store.cached.entries[0];
    let (png, _) = image(entry);
    let file = dir.path().join(png.filename(entry.id));
    let mut data = fs::read(&file).unwrap();
    data[0] ^= 1;
    fs::write(&file, &data).unwrap();
    assert!(png.read().is_err());
    assert!(!entry.content.same(&raw()));
    fs::remove_file(&file).unwrap();
    assert!(png.read().is_err());
    assert!(store.submit(raw()));
    assert_eq!(store.cached.entries[0].id, 2);
}

#[test]
fn restored_previews_match_full_decode_including_translucent_edges() {
    let dir = temp_dir("gongxudao-preview-");
    let path = dir.path().join("img-1.png");
    for (w, h) in [
        (1, 1),
        (3, 5),
        (192, 128),
        (193, 128),
        (192, 129),
        (1, 740),
        (803, 1),
        (319, 467),
        (451, 187),
        (726, 531),
        (2048, 1009),
    ] {
        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| [i as u8, (i / 7) as u8, (i / 11) as u8, (i * 19) as u8])
            .collect();
        let data = encode_png(w, h, &rgba).unwrap();
        let expect = thumbnail(&rgba, w, h);
        fs::write(&path, &data).unwrap();
        let (png, thumb) = Png::restore(path.clone(), w, h).unwrap();
        assert_eq!((thumb.width, thumb.height), (expect.width, expect.height));
        assert!(thumb.rgba == expect.rgba, "incorrect sampling for {w}x{h}");
        assert_eq!(png.read().unwrap().as_ref(), data);
        let pic = Content::Image {
            width: w,
            height: h,
            png,
            thumb,
        };
        let cancel = AtomicBool::new(true);
        assert!(pic.preview([512, 480], &cancel).is_none());
        cancel.store(false, Ordering::Release);
        let large = pic.preview([512, 480], &cancel).unwrap();
        assert!(large.width <= 512 && large.height <= 480);
        assert!(large.width <= w && large.height <= h);
        if w == 2048 {
            assert_eq!(large.width, 512);
        }
        assert!(Png::restore(path.clone(), w + 1, h).is_none());
        fs::write(&path, &data[..data.len() / 2]).unwrap();
        assert!(Png::restore(path.clone(), w, h).is_none());
        assert!(pic.preview([800, 600], &cancel).is_none());
    }
}

#[test]
fn both_clipboard_formats_reuse_the_same_rows_without_touching_the_clipboard() {
    for (w, h) in [(1, 1), (5, 7), (25, 16), (99, 123)] {
        let original: Vec<u8> = (0..w * h)
            .flat_map(|i| [i as u8, (i / 3) as u8, 117, ((i + 1) % 255) as u8])
            .collect();
        let mut rows = original.clone();
        dib_pixels(&mut rows, w, h);
        for alpha in [true, false] {
            let header = dib_header(w, h, alpha);
            // 只检查交给系统之前的内存块，测试不打开或写入真实剪贴板。
            let result = unsafe {
                let memory = allocate_global(&header, &rows).unwrap();
                let p = GlobalLock(memory) as *const u8;
                assert!(!p.is_null());
                let data = std::slice::from_raw_parts(p, header.len() + rows.len());
                let decoded = dib_to_rgba(data);
                GlobalUnlock(memory);
                GlobalFree(memory);
                decoded
            };
            let (dw, dh, rgba) = result.unwrap();
            assert_eq!((dw, dh), (w, h));
            for (pixel, source) in rgba
                .as_chunks::<4>()
                .0
                .iter()
                .zip(original.as_chunks::<4>().0)
            {
                assert_eq!(&pixel[..3], &source[..3]);
                assert_eq!(pixel[3], if alpha { source[3] } else { 255 });
            }
        }
    }
}

#[test]
fn drawing_never_waits_for_clipboard_disk_io() {
    let state = History::new(None);
    state.change(|s| s.submit(Content::Text("first".into())));
    let old = state.snapshot();
    std::thread::scope(|scope| {
        let (tx, rx) = std::sync::mpsc::sync_channel(0);
        let (go, wait) = std::sync::mpsc::sync_channel(0);
        let edit = &state;
        scope.spawn(move || {
            edit.change(|s| {
                s.submit(Content::Text("second".into()));
                tx.send(()).unwrap();
                wait.recv_timeout(std::time::Duration::from_secs(3))
                    .unwrap();
            })
        });
        rx.recv().unwrap();
        assert!(state.writer.try_lock().is_err());
        assert!(Arc::ptr_eq(&state.snapshot().entries, &old.entries));
        go.send(()).unwrap();
    });
    assert_eq!(state.snapshot().entries.len(), 2);
    assert_eq!(old.entries.len(), 1);
}

#[test]
fn failed_removal_keeps_visible_history_and_only_orphan_png_files_are_pruned() {
    let dir = temp_dir("clipboard-retry-delete-");
    let mut s = Store::new(None);
    s.submit(Content::Text("keep".into()));
    s.dir = Some(dir.path().to_owned());
    let index = dir.path().join("index.json");
    fs::create_dir(&index).unwrap();
    let id = s.cached.entries[0].id;
    assert!(s.remove(id));
    assert_eq!(s.cached.entries[0].id, id);
    assert!(s.cached.warning.is_some());
    s.clear();
    assert_eq!(s.cached.entries.len(), 1);
    fs::remove_dir(index).unwrap();
    fs::write(dir.path().join("img-notes.txt"), "safe").unwrap();
    fs::write(dir.path().join("img-18.png"), b"orphan").unwrap();
    s.clear();
    assert!(s.cached.entries.is_empty() && s.cached.warning.is_none());
    assert!(dir.path().join("img-notes.txt").is_file());
    assert!(!dir.path().join("img-18.png").exists());
}

#[test]
fn corrupt_index_cannot_wrap_or_collide_with_native_list_ids() {
    let dir = temp_dir("clipboard-ids-");
    fs::write(
        dir.path().join("index.json"),
        r#"{"version":1,"next_id":18446744073709551615,"entries":[
       {"id":18446744073709551615,"kind":"text","text":"overflow"},
       {"id":1,"kind":"text","text":"   "},
       {"id":1,"kind":"text","text":"ok"},
       {"id":9223372036854775807,"kind":"text","text":"high"}
   ]}"#,
    )
    .unwrap();
    let mut s = Store::new(Some(dir.path().to_owned()));
    s.load();
    assert_eq!(s.cached.entries.len(), 2);
    assert!(s.submit(Content::Text("new".into())));
    let ids = s
        .cached
        .entries
        .iter()
        .map(|e| e.id)
        .collect::<HashSet<_>>();
    assert_eq!(ids.len(), 3);
    assert!(ids.iter().all(|&id| (1..=i64::MAX as u64).contains(&id)));
}
