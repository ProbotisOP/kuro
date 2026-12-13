use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    GetClipboardOwner, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_CONTROL,
};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetWindowThreadProcessId,
    RegisterClassW, TranslateMessage, HWND_MESSAGE, MSG, WM_CLIPBOARDUPDATE, WNDCLASSW,
};

const CF_DIB_FMT: u32 = 8;
const CF_UNICODETEXT_FMT: u32 = 13;
const CF_HDROP_FMT: u32 = 15;

#[derive(Debug, Clone)]
pub struct ClipCaptureEvent {
    pub badge: String,
    pub preview: String,
    pub kind: String,
    pub color_hex: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClipItem {
    pub id: i64,
    pub content: String,
    pub kind: String,
    pub pinned: bool,
    pub created_at: i64,
}

pub struct ClipboardStore {
    conn: Mutex<Connection>,
    shelf_dir: PathBuf,
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn classify_text(s: &str) -> &'static str {
    let t = s.trim();
    if t.starts_with("http://") || t.starts_with("https://") {
        "url"
    } else if t.starts_with('#')
        && (t.len() == 4 || t.len() == 7 || t.len() == 9)
        && t[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        "color"
    } else if (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']')) {
        "json"
    } else if t.starts_with("eyJ") && t.matches('.').count() == 2 {
        "jwt"
    } else if (t.len() == 10 || t.len() == 13) && t.chars().all(|c| c.is_ascii_digit()) {
        "timestamp"
    } else {
        "text"
    }
}

impl ClipboardStore {
    pub fn open(data_dir: &PathBuf) -> Arc<Self> {
        let _ = std::fs::create_dir_all(data_dir);
        let shelf_dir = data_dir.join("shelf");
        let _ = std::fs::create_dir_all(&shelf_dir);
        let db_path = data_dir.join("clipboard.db");
        let conn = Connection::open(db_path).expect("open clipboard sqlite");
        let _ = conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS clips (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                content TEXT NOT NULL UNIQUE,
                kind TEXT NOT NULL,
                pinned INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );",
        );
        Arc::new(Self {
            conn: Mutex::new(conn),
            shelf_dir,
        })
    }

    pub fn insert_text(&self, text: &str) -> bool {
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed.len() > 64_000 {
            return false;
        }
        let kind = classify_text(trimmed);
        let ts = now_secs();
        if let Ok(conn) = self.conn.lock() {
            // Auto-expire unpinned items older than 24h
            let _ = conn.execute(
                "DELETE FROM clips WHERE pinned = 0 AND created_at < ?1",
                params![ts - 86_400],
            );
            let _ = conn.execute(
                "INSERT INTO clips (content, kind, pinned, created_at) VALUES (?1, ?2, 0, ?3)
                 ON CONFLICT(content) DO UPDATE SET created_at = excluded.created_at",
                params![text, kind, ts],
            );
            // Keep max 80 unpinned entries
            let _ = conn.execute(
                "DELETE FROM clips WHERE id IN (
                    SELECT id FROM clips WHERE pinned = 0 ORDER BY created_at DESC LIMIT -1 OFFSET 80
                )",
                [],
            );
            return true;
        }
        false
    }

    pub fn list(&self, query: &str) -> Vec<ClipItem> {
        let Ok(conn) = self.conn.lock() else {
            return vec![];
        };
        let ts = now_secs();
        let _ = conn.execute(
            "DELETE FROM clips WHERE pinned = 0 AND created_at < ?1",
            params![ts - 86_400],
        );
        let q = format!("%{}%", query.trim());
        let mut stmt = match conn.prepare(
            "SELECT id, content, kind, pinned, created_at FROM clips
             WHERE content LIKE ?1
             ORDER BY pinned DESC, created_at DESC LIMIT 60",
        ) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        stmt.query_map(params![q], |row| {
            Ok(ClipItem {
                id: row.get(0)?,
                content: row.get(1)?,
                kind: row.get(2)?,
                pinned: row.get::<_, i64>(3)? != 0,
                created_at: row.get(4)?,
            })
        })
        .map(|rows| rows.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    pub fn toggle_pin(&self, id: i64) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute(
                "UPDATE clips SET pinned = CASE WHEN pinned = 0 THEN 1 ELSE 0 END WHERE id = ?1",
                params![id],
            );
        }
    }

    pub fn delete(&self, id: i64) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute("DELETE FROM clips WHERE id = ?1", params![id]);
        }
    }

    pub fn clear_unpinned(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute("DELETE FROM clips WHERE pinned = 0", []);
        }
    }
}

struct WatcherCtx {
    store: Arc<ClipboardStore>,
    on_change: Box<dyn Fn(ClipCaptureEvent) + Send + Sync>,
    on_snip: Box<dyn Fn(String) + Send + Sync>,
    fmt_exclude: u32,
    fmt_history: u32,
}

fn easter_egg_for_text(s: &str) -> ClipCaptureEvent {
    let t = s.trim();
    let kind = classify_text(t).to_string();
    let preview: String = t
        .chars()
        .take(56)
        .map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c })
        .collect();
    let mut color_hex = None;
    let badge = match kind.as_str() {
        "jwt" => "Secret JWT captured · decode in Clips".to_string(),
        "json" => "Valid JSON snagged".to_string(),
        "color" => {
            color_hex = Some(t.to_string());
            format!("Color {} swatched", t.to_uppercase())
        }
        "timestamp" => "Unix epoch captured".to_string(),
        "url" => {
            let low = t.to_lowercase();
            if low.contains("github.com") {
                "GitHub link snagged".into()
            } else if low.contains("youtube.com") || low.contains("youtu.be") {
                "YouTube link snagged".into()
            } else if low.contains("localhost") || low.contains("127.0.0.1") {
                "Localhost dev URL snagged".into()
            } else {
                "Link captured by Kuro".into()
            }
        }
        _ => {
            let low = t.to_lowercase();
            if (4..=8).contains(&t.len()) && t.chars().all(|c| c.is_ascii_digit()) {
                "Verification code snagged".into()
            } else if low.ends_with(".pdf") {
                "PDF path captured".into()
            } else if low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".webp") {
                "Image path captured".into()
            } else if low.ends_with(".zip") || low.ends_with(".rar") || low.ends_with(".7z") {
                "Archive path captured".into()
            } else if low.ends_with(".rs") || low.ends_with(".ts") || low.ends_with(".py") {
                "Source file path captured".into()
            } else if t.contains("fn ") || t.contains("const ") || t.contains("import ") || t.contains("SELECT ") || t.contains("def ") {
                "Code snippet captured".into()
            } else if t.len() > 160 {
                format!("Wall of text saved ({} chars)", t.len())
            } else {
                "Captured by Kuro".into()
            }
        }
    };
    ClipCaptureEvent {
        badge,
        preview,
        kind,
        color_hex,
    }
}

fn easter_egg_for_files(files: &[String]) -> ClipCaptureEvent {
    let first = files.first().map(|s| s.as_str()).unwrap_or("");
    let fname = std::path::Path::new(first)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let ext = std::path::Path::new(first)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let kind_lbl = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => "Image file",
        "pdf" => "PDF document",
        "mp4" | "mkv" | "mov" | "webm" => "Video file",
        "mp3" | "wav" | "flac" => "Audio file",
        "zip" | "rar" | "7z" | "tar" | "gz" => "Archive",
        "rs" => "Rust source",
        "ts" | "tsx" | "js" | "py" | "svelte" => "Code file",
        "twbx" | "xlsx" | "csv" | "json" => "Data file",
        "" => "Folder",
        _ => "File",
    };
    let badge = if files.len() == 1 {
        format!("{} copied", kind_lbl)
    } else {
        format!("{} files copied ({})", files.len(), kind_lbl)
    };
    let preview = if files.len() == 1 {
        fname.to_string()
    } else {
        format!("{} +{} more", fname, files.len() - 1)
    };
    ClipCaptureEvent {
        badge,
        preview,
        kind: "file".into(),
        color_hex: None,
    }
}

static WATCHER_CTX: OnceLock<WatcherCtx> = OnceLock::new();

unsafe fn owner_is_snipping_tool() -> bool {
    let Ok(owner) = GetClipboardOwner() else {
        return false;
    };
    if owner.0.is_null() {
        return false;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(owner, Some(&mut pid));
    if pid == 0 {
        return false;
    }
    let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return false;
    };
    let mut buf = [0u16; 260];
    let mut size = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        proc_h,
        PROCESS_NAME_FORMAT(0),
        PWSTR(buf.as_mut_ptr()),
        &mut size,
    )
    .is_ok();
    let _ = windows::Win32::Foundation::CloseHandle(proc_h);
    if !ok {
        return false;
    }
    let path = String::from_utf16_lossy(&buf[..size as usize]).to_lowercase();
    path.ends_with("screenclippinghost.exe") || path.ends_with("snippingtool.exe")
}

unsafe fn save_clipboard_dib(dir: &PathBuf) -> Option<String> {
    let h = GetClipboardData(CF_DIB_FMT).ok()?;
    let hmem = windows::Win32::Foundation::HGLOBAL(h.0);
    let dib_size = GlobalSize(hmem);
    if dib_size < 40 || dib_size > 25_000_000 {
        return None;
    }
    let ptr = GlobalLock(hmem) as *const u8;
    if ptr.is_null() {
        return None;
    }
    let dib = std::slice::from_raw_parts(ptr, dib_size).to_vec();
    let _ = GlobalUnlock(hmem);

    let bi_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]);
    let bi_bit_count = u16::from_le_bytes([dib[14], dib[15]]);
    let bi_clr_used = u32::from_le_bytes([dib[32], dib[33], dib[34], dib[35]]);
    let palette_bytes = if bi_clr_used > 0 {
        bi_clr_used * 4
    } else if bi_bit_count <= 8 {
        (1u32 << bi_bit_count) * 4
    } else {
        0
    };
    let bf_off_bits = 14 + bi_size + palette_bytes;
    let bf_size = 14 + dib.len() as u32;

    let mut bmp = Vec::with_capacity(bf_size as usize);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&bf_size.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&bf_off_bits.to_le_bytes());
    bmp.extend_from_slice(&dib);

    let file = dir.join(format!("snip_{}.bmp", now_secs()));
    std::fs::write(&file, bmp).ok()?;
    Some(file.to_string_lossy().to_string())
}

unsafe fn handle_clipboard_update() {
    let Some(ctx) = WATCHER_CTX.get() else {
        return;
    };
    // Skip password-manager protected clipboard payloads
    if (ctx.fmt_exclude != 0 && IsClipboardFormatAvailable(ctx.fmt_exclude).is_ok())
        || (ctx.fmt_history != 0 && IsClipboardFormatAvailable(ctx.fmt_history).is_ok())
    {
        return;
    }
    if OpenClipboard(HWND::default()).is_err() {
        return;
    }
    let mut captured_ev: Option<ClipCaptureEvent> = None;
    let mut snip_path: Option<String> = None;

    if IsClipboardFormatAvailable(CF_HDROP_FMT).is_ok() {
        if let Ok(h) = GetClipboardData(CF_HDROP_FMT) {
            let hdrop = HDROP(h.0);
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            if count > 0 {
                let mut paths = Vec::new();
                let mut buf = [0u16; 520];
                for i in 0..count.min(12) {
                    let n = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
                    if n > 0 {
                        paths.push(String::from_utf16_lossy(&buf[..n]));
                    }
                }
                if !paths.is_empty() {
                    let joined = paths.join("\n");
                    let _ = ctx.store.insert_text(&joined);
                    captured_ev = Some(easter_egg_for_files(&paths));
                }
            }
        }
    } else if IsClipboardFormatAvailable(CF_UNICODETEXT_FMT).is_ok() {
        if let Ok(h) = GetClipboardData(CF_UNICODETEXT_FMT) {
            let hmem = windows::Win32::Foundation::HGLOBAL(h.0);
            let ptr = GlobalLock(hmem) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 64_000 {
                    len += 1;
                }
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                let _ = GlobalUnlock(hmem);
                if ctx.store.insert_text(&s) {
                    captured_ev = Some(easter_egg_for_text(&s));
                }
            }
        }
    } else if IsClipboardFormatAvailable(CF_DIB_FMT).is_ok() {
        if owner_is_snipping_tool() {
            snip_path = save_clipboard_dib(&ctx.store.shelf_dir);
        }
        captured_ev = Some(ClipCaptureEvent {
            badge: "Image copied to clipboard".into(),
            preview: "Ready to paste (Ctrl+V)".into(),
            kind: "image".into(),
            color_hex: None,
        });
    }
    let _ = CloseClipboard();

    if let Some(ev) = captured_ev {
        (ctx.on_change)(ev);
    }
    if let Some(path) = snip_path {
        (ctx.on_snip)(path);
    }
}

unsafe extern "system" fn clip_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE {
        handle_clipboard_update();
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn spawn_clipboard_watcher<F, S>(store: Arc<ClipboardStore>, on_change: F, on_snip: S)
where
    F: Fn(ClipCaptureEvent) + Send + Sync + 'static,
    S: Fn(String) + Send + Sync + 'static,
{
    let fmt_exclude = unsafe {
        let w: Vec<u16> = "ExcludeClipboardContentFromMonitorProcessing\0"
            .encode_utf16()
            .collect();
        RegisterClipboardFormatW(PCWSTR(w.as_ptr()))
    };
    let fmt_history = unsafe {
        let w: Vec<u16> = "CanIncludeInClipboardHistory\0".encode_utf16().collect();
        RegisterClipboardFormatW(PCWSTR(w.as_ptr()))
    };
    let _ = WATCHER_CTX.set(WatcherCtx {
        store,
        on_change: Box::new(on_change),
        on_snip: Box::new(on_snip),
        fmt_exclude,
        fmt_history,
    });

    std::thread::Builder::new()
        .name("kuro-clipboard".into())
        .spawn(move || unsafe {
            let cls: Vec<u16> = "KuroClipWatcher\0".encode_utf16().collect();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(clip_wnd_proc),
                lpszClassName: PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let Ok(hwnd) = CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR::null(),
                Default::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                None,
                None,
            ) else {
                return;
            };
            let _ = AddClipboardFormatListener(hwnd);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = RemoveClipboardFormatListener(hwnd);
        })
        .ok();
}

pub fn write_clipboard_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            let _ = CloseClipboard();
            return false;
        };
        let dst = GlobalLock(hmem) as *mut u16;
        if !dst.is_null() {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
            let _ = GlobalUnlock(hmem);
            let _ = SetClipboardData(CF_UNICODETEXT_FMT, HANDLE(hmem.0));
        }
        let _ = CloseClipboard();
    }
    true
}

pub fn send_ctrl_v() {
    std::thread::sleep(std::time::Duration::from_millis(45));
    let key = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                ..Default::default()
            },
        },
    };
    let inputs = [
        key(VK_CONTROL.0, false),
        key(0x56, false), // 'V'
        key(0x56, true),
        key(VK_CONTROL.0, true),
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}
