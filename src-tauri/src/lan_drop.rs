use crate::clipboard;
use qrcodegen::{QrCode, QrCodeEcc};
use rand::Rng;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Response, Server, StatusCode};

const MAX_UPLOAD_BYTES: u64 = 256 * 1024 * 1024;
const MAX_TEXT_BYTES: u64 = 64 * 1024;
const PREFERRED_PORT: u16 = 47830;

#[derive(Debug, Clone)]
pub struct DropItemSummary {
    pub id: String,
    pub name: String,
    pub size_label: String,
    pub ext_badge: String,
    pub downloads: u32,
    pub is_text: bool,
    pub is_incoming: bool,
    pub path: Option<String>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LanDropSnapshot {
    pub running: bool,
    pub url: String,
    pub qr_size: usize,
    pub qr_modules: Vec<bool>,
    pub items: Vec<DropItemSummary>,
    pub total_received: u32,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum DropReceivedEvent {
    File { name: String, path: String, size_label: String },
    Text { preview: String },
}

#[derive(Debug, Clone)]
enum DropPayload {
    File { path: PathBuf, size: u64 },
    Text { content: String },
}

#[derive(Debug, Clone)]
struct DropEntry {
    id: String,
    name: String,
    payload: DropPayload,
    downloads: u32,
    incoming: bool,
}

struct DropInner {
    running: bool,
    token: String,
    lan_ip: String,
    port: u16,
    url: String,
    qr_size: usize,
    qr_modules: Vec<bool>,
    items: Vec<DropEntry>,
    total_received: u32,
    error: Option<String>,
    server: Option<Arc<Server>>,
    stop_flag: Option<Arc<AtomicBool>>,
}

pub struct LanDropHub {
    received_dir: PathBuf,
    inner: Mutex<DropInner>,
}

impl LanDropHub {
    pub fn new() -> Arc<Self> {
        let received_dir = default_received_dir();
        Arc::new(Self {
            received_dir,
            inner: Mutex::new(DropInner {
                running: false,
                token: String::new(),
                lan_ip: detect_lan_ip(),
                port: PREFERRED_PORT,
                url: String::new(),
                qr_size: 0,
                qr_modules: Vec::new(),
                items: Vec::new(),
                total_received: 0,
                error: None,
                server: None,
                stop_flag: None,
            }),
        })
    }

    pub fn received_dir_str(&self) -> String {
        self.received_dir.to_string_lossy().to_string()
    }

    pub fn snapshot(&self) -> LanDropSnapshot {
        let Ok(g) = self.inner.lock() else {
            return LanDropSnapshot::default();
        };
        let items = g
            .items
            .iter()
            .map(|e| {
                let (size_label, ext_badge, is_text, path, text) = match &e.payload {
                    DropPayload::File { path, size } => {
                        let ext = path
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("FILE")
                            .to_uppercase();
                        let badge: String = ext.chars().take(4).collect();
                        (
                            fmt_bytes(*size),
                            if badge.is_empty() { "FILE".into() } else { badge },
                            false,
                            Some(path.to_string_lossy().to_string()),
                            None,
                        )
                    }
                    DropPayload::Text { content } => (
                        format!("{} ch", content.chars().count()),
                        "TXT".into(),
                        true,
                        None,
                        Some(content.clone()),
                    ),
                };
                DropItemSummary {
                    id: e.id.clone(),
                    name: e.name.clone(),
                    size_label,
                    ext_badge,
                    downloads: e.downloads,
                    is_text,
                    is_incoming: e.incoming,
                    path,
                    text,
                }
            })
            .collect();
        LanDropSnapshot {
            running: g.running,
            url: g.url.clone(),
            qr_size: g.qr_size,
            qr_modules: g.qr_modules.clone(),
            items,
            total_received: g.total_received,
            error: g.error.clone(),
        }
    }

    pub fn is_running(&self) -> bool {
        self.inner.lock().map(|g| g.running).unwrap_or(false)
    }

    pub fn add_files(&self, paths: Vec<PathBuf>) -> usize {
        let mut added = 0usize;
        if let Ok(mut g) = self.inner.lock() {
            for p in paths {
                let Ok(meta) = fs::metadata(&p) else { continue };
                if !meta.is_file() {
                    continue;
                }
                let canonical = p.canonicalize().unwrap_or(p);
                let already = g.items.iter().any(|it| match &it.payload {
                    DropPayload::File { path, .. } => path == &canonical && !it.incoming,
                    _ => false,
                });
                if already {
                    continue;
                }
                let name = canonical
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("file")
                    .to_string();
                g.items.insert(
                    0,
                    DropEntry {
                        id: rand_token(8),
                        name,
                        payload: DropPayload::File {
                            path: canonical,
                            size: meta.len(),
                        },
                        downloads: 0,
                        incoming: false,
                    },
                );
                added += 1;
            }
            if g.items.len() > 30 {
                g.items.truncate(30);
            }
        }
        added
    }

    pub fn add_text(&self, text: String) -> bool {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return false;
        }
        let content: String = trimmed.chars().take(16_384).collect();
        let preview = first_line_preview(&content, 44);
        if let Ok(mut g) = self.inner.lock() {
            g.items.insert(
                0,
                DropEntry {
                    id: rand_token(8),
                    name: preview,
                    payload: DropPayload::Text { content },
                    downloads: 0,
                    incoming: false,
                },
            );
            if g.items.len() > 30 {
                g.items.truncate(30);
            }
            return true;
        }
        false
    }

    pub fn remove_item(&self, id: &str) {
        if let Ok(mut g) = self.inner.lock() {
            g.items.retain(|i| i.id != id);
        }
    }

    pub fn clear_items(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.items.clear();
        }
    }

    pub fn stop(&self) {
        if let Ok(mut g) = self.inner.lock() {
            if let Some(flag) = g.stop_flag.take() {
                flag.store(true, Ordering::SeqCst);
            }
            if let Some(srv) = g.server.take() {
                srv.unblock();
            }
            g.running = false;
            g.token.clear();
            g.url.clear();
            g.qr_size = 0;
            g.qr_modules.clear();
            g.error = None;
        }
    }

    pub fn start<F, R>(self: &Arc<Self>, on_change: F, on_received: R) -> LanDropSnapshot
    where
        F: Fn() + Send + Sync + 'static,
        R: Fn(DropReceivedEvent) + Send + Sync + 'static,
    {
        {
            if let Ok(g) = self.inner.lock() {
                if g.running {
                    drop(g);
                    return self.snapshot();
                }
            }
        }

        let lan_ip = detect_lan_ip();
        let bind_res = Server::http(format!("0.0.0.0:{}", PREFERRED_PORT))
            .or_else(|_| Server::http("0.0.0.0:0"));
        let server = match bind_res {
            Ok(s) => Arc::new(s),
            Err(e) => {
                if let Ok(mut g) = self.inner.lock() {
                    g.error = Some(format!("Port bind failed: {}", e));
                }
                return self.snapshot();
            }
        };

        let port = server
            .server_addr()
            .to_ip()
            .map(|a| a.port())
            .unwrap_or(PREFERRED_PORT);
        let token = rand_token(6);
        let url = format!("http://{}:{}/d/{}", lan_ip, port, token);
        let (qr_size, qr_modules) = encode_qr(&url);
        let stop_flag = Arc::new(AtomicBool::new(false));

        if let Ok(mut g) = self.inner.lock() {
            g.running = true;
            g.token = token.clone();
            g.lan_ip = lan_ip;
            g.port = port;
            g.url = url;
            g.qr_size = qr_size;
            g.qr_modules = qr_modules;
            g.error = None;
            g.server = Some(Arc::clone(&server));
            g.stop_flag = Some(Arc::clone(&stop_flag));
        }

        let hub = Arc::clone(self);
        let on_change = Arc::new(on_change);
        let on_received = Arc::new(on_received);
        std::thread::Builder::new()
            .name("kuro-lan-drop".into())
            .spawn(move || {
                for req in server.incoming_requests() {
                    if stop_flag.load(Ordering::SeqCst) {
                        break;
                    }
                    let hub_c = Arc::clone(&hub);
                    let tok_c = token.clone();
                    let ch_c = Arc::clone(&on_change);
                    let rx_c = Arc::clone(&on_received);
                    std::thread::spawn(move || {
                        handle_request(req, &hub_c, &tok_c, ch_c.as_ref(), rx_c.as_ref());
                    });
                }
            })
            .ok();

        self.snapshot()
    }
}

fn handle_request(
    mut req: tiny_http::Request,
    hub: &LanDropHub,
    expected_token: &str,
    on_change: &(dyn Fn() + Send + Sync),
    on_received: &(dyn Fn(DropReceivedEvent) + Send + Sync),
) {
    let raw_url = req.url().to_string();
    let (path, query) = match raw_url.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_url.as_str(), ""),
    };
    let prefix = format!("/d/{}", expected_token);
    if path != prefix && !path.starts_with(&format!("{}/", prefix)) {
        let _ = req.respond(Response::from_string("Not Found").with_status_code(StatusCode(404)));
        return;
    }
    let sub = &path[prefix.len()..];

    match (req.method(), sub) {
        (&Method::Get, "" | "/") => {
            let snap = hub.snapshot();
            let html = render_mobile_html(&snap, expected_token);
            let mut resp = Response::from_string(html);
            add_header(&mut resp, "Content-Type", "text/html; charset=utf-8");
            add_header(&mut resp, "Cache-Control", "no-store");
            add_header(&mut resp, "X-Content-Type-Options", "nosniff");
            let _ = req.respond(resp);
        }
        (&Method::Get, s) if s.starts_with("/f/") => {
            let id = &s[3..];
            let entry = hub.inner.lock().ok().and_then(|mut g| {
                let found = g.items.iter_mut().find(|i| i.id == id)?;
                found.downloads = found.downloads.saturating_add(1);
                Some(found.clone())
            });
            let Some(item) = entry else {
                let _ = req.respond(Response::from_string("Not Found").with_status_code(StatusCode(404)));
                return;
            };
            on_change();
            match item.payload {
                DropPayload::File { path, size } => match File::open(&path) {
                    Ok(file) => {
                        let safe_name = sanitize_header_filename(&item.name);
                        let mut resp = Response::from_file(file);
                        add_header(&mut resp, "Content-Type", "application/octet-stream");
                        add_header(
                            &mut resp,
                            "Content-Disposition",
                            &format!("attachment; filename=\"{}\"", safe_name),
                        );
                        add_header(&mut resp, "Content-Length", &size.to_string());
                        add_header(&mut resp, "X-Content-Type-Options", "nosniff");
                        let _ = req.respond(resp);
                    }
                    Err(_) => {
                        let _ = req.respond(
                            Response::from_string("File unavailable").with_status_code(StatusCode(404)),
                        );
                    }
                },
                DropPayload::Text { content } => {
                    let mut resp = Response::from_string(content);
                    add_header(&mut resp, "Content-Type", "text/plain; charset=utf-8");
                    add_header(&mut resp, "X-Content-Type-Options", "nosniff");
                    let _ = req.respond(resp);
                }
            }
        }
        (&Method::Post, "/upload") => {
            let raw_name = query_param(query, "name").unwrap_or_else(|| "upload.bin".into());
            let clean_name = sanitize_upload_filename(&raw_name);
            if fs::create_dir_all(&hub.received_dir).is_err() {
                let _ = req.respond(
                    Response::from_string("Cannot create KuroDrop folder")
                        .with_status_code(StatusCode(500)),
                );
                return;
            }
            let dest = unique_dest_path(&hub.received_dir, &clean_name);
            let mut out = match File::create(&dest) {
                Ok(f) => f,
                Err(_) => {
                    let _ = req.respond(
                        Response::from_string("Write error").with_status_code(StatusCode(500)),
                    );
                    return;
                }
            };
            let mut limited = req.as_reader().take(MAX_UPLOAD_BYTES + 1);
            let copied = io::copy(&mut limited, &mut out);
            let _ = out.flush();
            drop(out);
            match copied {
                Ok(n) if n > MAX_UPLOAD_BYTES => {
                    let _ = fs::remove_file(&dest);
                    let _ = req.respond(
                        Response::from_string("File exceeds 256 MB limit")
                            .with_status_code(StatusCode(413)),
                    );
                }
                Ok(n) => {
                    let final_name = dest
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&clean_name)
                        .to_string();
                    let dest_str = dest.to_string_lossy().to_string();
                    if let Ok(mut g) = hub.inner.lock() {
                        g.total_received = g.total_received.saturating_add(1);
                        g.items.insert(
                            0,
                            DropEntry {
                                id: rand_token(8),
                                name: final_name.clone(),
                                payload: DropPayload::File {
                                    path: dest,
                                    size: n,
                                },
                                downloads: 0,
                                incoming: true,
                            },
                        );
                        if g.items.len() > 30 {
                            g.items.truncate(30);
                        }
                    }
                    on_change();
                    on_received(DropReceivedEvent::File {
                        name: final_name,
                        path: dest_str,
                        size_label: fmt_bytes(n),
                    });
                    let _ = req.respond(Response::from_string("OK").with_status_code(StatusCode(200)));
                }
                Err(_) => {
                    let _ = fs::remove_file(&dest);
                    let _ = req.respond(
                        Response::from_string("Upload interrupted").with_status_code(StatusCode(400)),
                    );
                }
            }
        }
        (&Method::Post, "/text") => {
            let mut buf = Vec::new();
            let _ = req.as_reader().take(MAX_TEXT_BYTES + 1).read_to_end(&mut buf);
            if buf.len() as u64 > MAX_TEXT_BYTES {
                let _ = req.respond(
                    Response::from_string("Text too large").with_status_code(StatusCode(413)),
                );
                return;
            }
            let txt = String::from_utf8_lossy(&buf).trim().to_string();
            if txt.is_empty() {
                let _ = req.respond(
                    Response::from_string("Empty text").with_status_code(StatusCode(400)),
                );
                return;
            }
            let preview = first_line_preview(&txt, 48);
            clipboard::write_clipboard_text(&txt);
            if let Ok(mut g) = hub.inner.lock() {
                g.total_received = g.total_received.saturating_add(1);
                g.items.insert(
                    0,
                    DropEntry {
                        id: rand_token(8),
                        name: preview.clone(),
                        payload: DropPayload::Text { content: txt },
                        downloads: 0,
                        incoming: true,
                    },
                );
                if g.items.len() > 30 {
                    g.items.truncate(30);
                }
            }
            on_change();
            on_received(DropReceivedEvent::Text { preview });
            let _ = req.respond(Response::from_string("OK").with_status_code(StatusCode(200)));
        }
        _ => {
            let _ = req.respond(Response::from_string("Not Found").with_status_code(StatusCode(404)));
        }
    }
}

fn add_header<R: Read>(resp: &mut Response<R>, k: &str, v: &str) {
    if let Ok(h) = Header::from_bytes(k.as_bytes(), v.as_bytes()) {
        resp.add_header(h);
    }
}

fn encode_qr(text: &str) -> (usize, Vec<bool>) {
    let Ok(qr) = QrCode::encode_text(text, QrCodeEcc::Medium) else {
        return (0, Vec::new());
    };
    let sz = qr.size().max(0) as usize;
    let mut mods = Vec::with_capacity(sz * sz);
    for y in 0..sz {
        for x in 0..sz {
            mods.push(qr.get_module(x as i32, y as i32));
        }
    }
    (sz, mods)
}

fn detect_lan_ip() -> String {
    for target in ["8.8.8.8:80", "1.1.1.1:80"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(target).is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    let ip = addr.ip();
                    if ip.is_ipv4() && !ip.is_loopback() {
                        return ip.to_string();
                    }
                }
            }
        }
    }
    "127.0.0.1".into()
}

fn rand_token(len: usize) -> String {
    const CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char)
        .collect()
}

fn default_received_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Downloads").join("KuroDrop")
}

fn fmt_bytes(b: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let f = b as f64;
    if f >= GB {
        format!("{:.2} GB", f / GB)
    } else if f >= MB {
        format!("{:.1} MB", f / MB)
    } else if f >= KB {
        format!("{:.0} KB", f / KB)
    } else {
        format!("{} B", b)
    }
}

fn first_line_preview(s: &str, max_chars: usize) -> String {
    let line = s.lines().find(|l| !l.trim().is_empty()).unwrap_or(s).trim();
    let mut out: String = line.chars().take(max_chars).collect();
    if line.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(percent_decode(v));
            }
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn sanitize_upload_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("upload.bin");
    let mut clean: String = base
        .chars()
        .filter(|&c| !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    clean = clean.trim_matches(|c| c == '.' || c == ' ').to_string();
    if clean.is_empty() {
        return "upload.bin".into();
    }
    let stem_upper = clean.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(
        stem_upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    );
    if reserved {
        clean.insert_str(0, "file_");
    }
    clean.chars().take(120).collect()
}

fn sanitize_header_filename(name: &str) -> String {
    name.chars()
        .filter(|&c| c.is_ascii() && !c.is_control() && c != '"' && c != '\\' && c != ';')
        .take(120)
        .collect()
}

fn unique_dest_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = p.extension().and_then(|s| s.to_str());
    for n in 1..10_000 {
        let alt = match ext {
            Some(e) if !e.is_empty() => format!("{} ({}).{}", stem, n, e),
            _ => format!("{} ({})", stem, n),
        };
        let c = dir.join(alt);
        if !c.exists() {
            return c;
        }
    }
    dir.join(format!("{}_{}", rand_token(6), name))
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn render_mobile_html(snap: &LanDropSnapshot, token: &str) -> String {
    let mut rows = String::new();
    let outgoing: Vec<&DropItemSummary> = snap.items.iter().filter(|i| !i.is_incoming).collect();
    if outgoing.is_empty() {
        rows.push_str(
            "<div class='empty'>No files shared from PC yet — drop files into Kuro or send from this device below.</div>",
        );
    } else {
        for it in outgoing {
            let href = format!("/d/{}/f/{}", token, html_escape(&it.id));
            let badge = html_escape(&it.ext_badge);
            let name = html_escape(&it.name);
            let size = html_escape(&it.size_label);
            if it.is_text {
                let raw_text = html_escape(it.text.as_deref().unwrap_or(""));
                rows.push_str(&format!(
                    "<div class='row'><div class='meta'><span class='badge txt'>{}</span><div class='info'><div class='name'>{}</div><div class='sub'>{}</div></div></div><div class='acts'><button class='btn' onclick='copyText(this)' data-text=\"{}\">Copy</button><a class='btn ghost' href='{}'>Raw</a></div></div>",
                    badge, name, size, raw_text, href
                ));
            } else {
                rows.push_str(&format!(
                    "<div class='row'><div class='meta'><span class='badge'>{}</span><div class='info'><div class='name'>{}</div><div class='sub'>{}</div></div></div><a class='btn' href='{}' download>Download</a></div>",
                    badge, name, size, href
                ));
            }
        }
    }

    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>Kuro LAN Drop</title>
<style>
:root{{--bg:#090b10;--card:#12151e;--line:rgba(255,255,255,.1);--ink:#f5f7fb;--muted:#9aa3b5;--acc:#38bdf8;--ok:#34d399}}
*{{box-sizing:border-box}}
body{{margin:0;padding:20px 16px 40px;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;background:var(--bg);color:var(--ink)}}
.wrap{{max-width:560px;margin:0 auto}}
.hdr{{display:flex;align-items:center;justify-content:space-between;margin-bottom:18px}}
.brand{{font-weight:700;font-size:19px;letter-spacing:-.02em}}
.pill{{font-size:12px;color:var(--ok);background:rgba(52,211,153,.14);border:1px solid rgba(52,211,153,.35);padding:4px 10px;border-radius:999px}}
.card{{background:var(--card);border:1px solid var(--line);border-radius:18px;padding:16px;margin-bottom:14px}}
h2{{margin:0 0 12px;font-size:13px;text-transform:uppercase;letter-spacing:.08em;color:var(--muted)}}
.row{{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:10px 0;border-top:1px solid rgba(255,255,255,.06)}}
.row:first-of-type{{border-top:0;padding-top:0}}
.meta{{display:flex;align-items:center;gap:10px;min-width:0;flex:1}}
.badge{{font-size:10px;font-weight:700;padding:4px 7px;border-radius:7px;background:rgba(56,189,248,.16);color:var(--acc);flex-shrink:0}}
.badge.txt{{background:rgba(167,139,250,.18);color:#c4b5fd}}
.info{{min-width:0}}
.name{{font-size:14px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}
.sub{{font-size:12px;color:var(--muted);margin-top:2px}}
.acts{{display:flex;gap:6px;flex-shrink:0}}
.btn{{display:inline-flex;align-items:center;justify-content:center;padding:8px 14px;border-radius:10px;border:0;background:var(--acc);color:#04111a;font-weight:700;font-size:13px;text-decoration:none;cursor:pointer}}
.btn.ghost{{background:rgba(255,255,255,.09);color:var(--ink)}}
.empty{{font-size:13px;color:var(--muted);padding:8px 0}}
.drop{{border:1.5px dashed rgba(56,189,248,.4);border-radius:14px;padding:18px;text-align:center;background:rgba(56,189,248,.05)}}
input[type=file]{{display:none}}
textarea{{width:100%;min-height:74px;background:#0b0e15;color:var(--ink);border:1px solid var(--line);border-radius:12px;padding:10px 12px;font:14px/1.4 inherit;resize:vertical;margin-top:12px}}
.bar{{height:6px;border-radius:99px;background:rgba(255,255,255,.08);overflow:hidden;margin-top:10px;display:none}}
.bar>i{{display:block;height:100%;width:0%;background:var(--ok);transition:width .15s}}
.status{{font-size:12px;color:var(--ok);margin-top:8px;min-height:16px}}
</style>
</head>
<body>
<div class="wrap">
  <div class="hdr">
    <div class="brand">Kuro LAN Drop</div>
    <div class="pill">● Local Wi-Fi Only</div>
  </div>
  <div class="card">
    <h2>From PC</h2>
    {rows}
  </div>
  <div class="card">
    <h2>Send to PC</h2>
    <div class="drop">
      <label class="btn" for="f">Choose Photos or Files</label>
      <input id="f" type="file" multiple>
      <div class="sub" style="margin-top:8px">Saves directly to Downloads\KuroDrop (up to 256 MB)</div>
      <div class="bar" id="bar"><i id="fill"></i></div>
      <div class="status" id="st"></div>
    </div>
    <textarea id="txt" placeholder="Paste a link or note to send straight to your PC clipboard..."></textarea>
    <div style="margin-top:10px;display:flex;justify-content:flex-end">
      <button class="btn" onclick="sendText()">Send to PC Clipboard</button>
    </div>
  </div>
</div>
<script>
const tok = "{tok}";
const st = document.getElementById('st');
const bar = document.getElementById('bar');
const fill = document.getElementById('fill');
document.getElementById('f').addEventListener('change', async (e) => {{
  const files = Array.from(e.target.files || []);
  if (!files.length) return;
  bar.style.display = 'block';
  let ok = 0;
  for (let i = 0; i < files.length; i++) {{
    const f = files[i];
    st.textContent = 'Sending ' + f.name + ' (' + (i + 1) + '/' + files.length + ')...';
    fill.style.width = Math.round(((i + 0.15) / files.length) * 100) + '%';
    const r = await fetch('/d/' + tok + '/upload?name=' + encodeURIComponent(f.name), {{
      method: 'POST',
      body: f
    }});
    if (r.ok) ok++;
    fill.style.width = Math.round(((i + 1) / files.length) * 100) + '%';
  }}
  st.textContent = 'Sent ' + ok + ' file(s) to PC!';
  e.target.value = '';
}});
async function sendText() {{
  const el = document.getElementById('txt');
  const val = el.value.trim();
  if (!val) return;
  const r = await fetch('/d/' + tok + '/text', {{ method: 'POST', body: val }});
  if (r.ok) {{
    el.value = '';
    st.textContent = 'Copied to PC clipboard!';
  }}
}}
function copyText(btn) {{
  const t = btn.getAttribute('data-text') || '';
  if (navigator.clipboard) navigator.clipboard.writeText(t);
  btn.textContent = 'Copied';
  setTimeout(() => btn.textContent = 'Copy', 1400);
}}
</script>
</body>
</html>"#,
        rows = rows,
        tok = html_escape(token),
    )
}

pub fn pick_files_native() -> Vec<PathBuf> {
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, SIGDN_FILESYSPATH,
    };

    let mut out = Vec::new();
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let init_ok = hr.is_ok();
        if let Ok(dlg) = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) {
            if let Ok(opts) = dlg.GetOptions() {
                let _ = dlg.SetOptions(opts | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST);
            }
            if dlg.Show(None).is_ok() {
                if let Ok(arr) = dlg.GetResults() {
                    if let Ok(count) = arr.GetCount() {
                        for i in 0..count {
                            if let Ok(item) = arr.GetItemAt(i) {
                                if let Ok(pw) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                                    if let Ok(s) = pw.to_string() {
                                        out.push(PathBuf::from(s));
                                    }
                                    CoTaskMemFree(Some(pw.0 as *const _));
                                }
                            }
                        }
                    }
                }
            }
        }
        if init_ok {
            CoUninitialize();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_traversal_and_reserved_names() {
        assert_eq!(sanitize_upload_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_upload_filename("C:\\Windows\\CON.txt"), "file_CON.txt");
        assert_eq!(sanitize_upload_filename("..."), "upload.bin");
        let (sz, mods) = encode_qr("http://192.168.1.10:47830/d/abc123");
        assert!(sz >= 21 && mods.len() == sz * sz);
    }
}
