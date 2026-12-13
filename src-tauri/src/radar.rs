use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::System;
use windows::core::PCWSTR;
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, HKEY,
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE,
};
#[link(name = "shell32")]
extern "system" {
    fn ILCreateFromPathW(psz_path: *const u16) -> *mut std::ffi::c_void;
    fn SHOpenFolderAndSelectItems(
        pidl_folder: *const std::ffi::c_void,
        cidl: u32,
        apidl: *const *const std::ffi::c_void,
        dw_flags: u32,
    ) -> i32;
}

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone)]
pub struct FolderStat {
    pub name: String,
    pub path: String,
    pub size_mb: f64,
    pub file_count: u32,
}

#[derive(Debug, Clone)]
pub struct LargeFile {
    pub name: String,
    pub path: String,
    pub folder: String,
    pub ext: String,
    pub size_mb: f64,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub name: String,
    pub count: usize,
    pub size_mb: f64,
    pub reclaim_mb: f64,
    pub sample_path: String,
}

#[derive(Debug, Clone, Default)]
pub struct StorageRadarReport {
    pub scanned_gb: f64,
    pub reclaimable_mb: f64,
    pub folders: Vec<FolderStat>,
    pub large_files: Vec<LargeFile>,
    pub duplicates: Vec<DuplicateGroup>,
}

#[derive(Debug, Clone)]
pub struct DeviceAccessEvent {
    pub device: String, // "Mic" | "Cam"
    pub app: String,
    pub active_now: bool,
    pub ago_text: String,
    pub sort_ts: u64,
}

#[derive(Debug, Clone)]
pub struct StartupEntry {
    pub name: String,
    pub scope: String, // "User" | "System" | "Folder"
    pub target: String,
}

#[derive(Debug, Clone)]
pub struct NetTalker {
    pub app: String,
    pub pid: u32,
    pub conns: u32,
    pub sample_remote: String,
}

#[derive(Debug, Clone)]
pub struct WakeBlocker {
    pub kind: String, // "DISPLAY" | "SYSTEM" | "KURO"
    pub app: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default)]
pub struct BehindBackReport {
    pub timeline: Vec<DeviceAccessEvent>,
    pub startup_apps: Vec<StartupEntry>,
    pub net_talkers: Vec<NetTalker>,
    pub wake_blockers: Vec<WakeBlocker>,
}

fn quick_file_hash(path: &Path, len: u64) -> Option<u64> {
    let mut f = File::open(path).ok()?;
    let mut buf = [0u8; 32768];
    let mut h: u64 = 0xcbf29ce484222325 ^ len;
    let n1 = f.read(&mut buf).ok()?;
    for &b in &buf[..n1] {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    if len > 65536 {
        let _ = f.seek(SeekFrom::End(-32768));
        if let Ok(n2) = f.read(&mut buf) {
            for &b in &buf[..n2] {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        }
    }
    Some(h)
}

fn walk_dir_bounded(
    dir: &Path,
    depth: u8,
    budget: &mut usize,
    total_bytes: &mut u64,
    file_count: &mut u32,
    large: &mut Vec<LargeFile>,
    by_size: &mut HashMap<u64, Vec<PathBuf>>,
) {
    if depth > 4 || *budget == 0 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let p = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_lowercase();
            if matches!(
                name.as_str(),
                "node_modules" | ".git" | "target" | ".venv" | "venv" | "__pycache__" | "$recycle.bin"
            ) {
                continue;
            }
            walk_dir_bounded(&p, depth + 1, budget, total_bytes, file_count, large, by_size);
        } else if ft.is_file() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let sz = meta.len();
            *total_bytes += sz;
            *file_count += 1;
            if sz >= 20 * 1024 * 1024 {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
                    .to_string();
                let folder = p
                    .parent()
                    .and_then(|d| d.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("bin")
                    .to_uppercase();
                large.push(LargeFile {
                    name,
                    path: p.to_string_lossy().to_string(),
                    folder,
                    ext,
                    size_mb: sz as f64 / (1024.0 * 1024.0),
                });
            }
            if sz >= 1024 * 1024 && by_size.len() < 4000 {
                by_size.entry(sz).or_default().push(p);
            }
        }
    }
}

pub fn scan_storage_radar() -> StorageRadarReport {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut roots: Vec<(&str, PathBuf)> = vec![
        ("Downloads", home.join("Downloads")),
        ("Desktop", home.join("Desktop")),
        ("Documents", home.join("Documents")),
        ("Videos", home.join("Videos")),
        ("Pictures", home.join("Pictures")),
    ];
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        roots.push(("Temp Cache", local.join("Temp")));
    }

    let mut folders = Vec::new();
    let mut large_files = Vec::new();
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut total_scanned = 0u64;

    for (label, root) in roots {
        if !root.exists() {
            continue;
        }
        let mut budget = 3500usize;
        let mut bytes = 0u64;
        let mut count = 0u32;
        walk_dir_bounded(
            &root,
            0,
            &mut budget,
            &mut bytes,
            &mut count,
            &mut large_files,
            &mut by_size,
        );
        total_scanned += bytes;
        if bytes > 0 {
            folders.push(FolderStat {
                name: label.to_string(),
                path: root.to_string_lossy().to_string(),
                size_mb: bytes as f64 / (1024.0 * 1024.0),
                file_count: count,
            });
        }
    }

    folders.sort_by(|a, b| b.size_mb.partial_cmp(&a.size_mb).unwrap_or(std::cmp::Ordering::Equal));
    large_files.sort_by(|a, b| b.size_mb.partial_cmp(&a.size_mb).unwrap_or(std::cmp::Ordering::Equal));
    large_files.truncate(8);

    // 2-pass duplicate detection (only hash files that share an exact byte size >= 1 MB)
    let mut duplicates = Vec::new();
    let mut reclaimable_mb = 0.0f64;
    let mut size_buckets: Vec<(u64, Vec<PathBuf>)> = by_size
        .into_iter()
        .filter(|(_, v)| v.len() >= 2)
        .collect();
    size_buckets.sort_by(|a, b| (b.0 * b.1.len() as u64).cmp(&(a.0 * a.1.len() as u64)));

    for (sz, paths) in size_buckets.into_iter().take(40) {
        let mut by_hash: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        for p in paths {
            if let Some(h) = quick_file_hash(&p, sz) {
                by_hash.entry(h).or_default().push(p);
            }
        }
        for (_, group) in by_hash {
            if group.len() >= 2 {
                let sz_mb = sz as f64 / (1024.0 * 1024.0);
                let rec = sz_mb * (group.len() - 1) as f64;
                reclaimable_mb += rec;
                let name = group[0]
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("duplicate")
                    .to_string();
                duplicates.push(DuplicateGroup {
                    name,
                    count: group.len(),
                    size_mb: sz_mb,
                    reclaim_mb: rec,
                    sample_path: group[0].to_string_lossy().to_string(),
                });
            }
        }
    }
    duplicates.sort_by(|a, b| b.reclaim_mb.partial_cmp(&a.reclaim_mb).unwrap_or(std::cmp::Ordering::Equal));
    duplicates.truncate(6);

    StorageRadarReport {
        scanned_gb: total_scanned as f64 / (1024.0 * 1024.0 * 1024.0),
        reclaimable_mb,
        folders,
        large_files,
        duplicates,
    }
}

/// Bulletproof Windows Shell file reveal: opens parent folder and selects exact item
/// (handles spaces, commas, unicode, and long paths cleanly via SHOpenFolderAndSelectItems).
pub fn reveal_in_explorer(path: &str) {
    let clean = path.trim().replace('/', "\\");
    if clean.is_empty() {
        return;
    }
    let p = Path::new(&clean);
    if p.is_dir() {
        let _ = Command::new("explorer.exe")
            .raw_arg(format!("\"{}\"", clean.replace('"', "")))
            .spawn();
        return;
    }
    let wide: Vec<u16> = clean.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let pidl = ILCreateFromPathW(wide.as_ptr());
        let ok = if !pidl.is_null() {
            let res = SHOpenFolderAndSelectItems(pidl, 0, std::ptr::null(), 0) == 0;
            CoTaskMemFree(Some(pidl as *const _));
            res
        } else {
            false
        };
        if hr.is_ok() {
            CoUninitialize();
        }
        if !ok {
            let _ = Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{}\"", clean.replace('"', "")))
                .spawn();
        }
    }
}

// --- Behind My Back: Real Windows Activity Timeline ---

fn filetime_to_unix_secs(ft: u64) -> u64 {
    // FILETIME is 100ns intervals since 1601-01-01; Unix epoch offset is 11644473600s
    let secs = ft / 10_000_000;
    secs.saturating_sub(11_644_473_600)
}

fn fmt_ago(ts_unix: u64, now_unix: u64) -> String {
    if ts_unix == 0 || ts_unix > now_unix {
        return "recently".into();
    }
    let diff = now_unix - ts_unix;
    if diff < 60 {
        format!("{}s ago", diff.max(1))
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86400 {
        format!("{}h ago", diff / 3600)
    } else {
        format!("{}d ago", diff / 86400)
    }
}

fn friendly_consent_app(raw: &str) -> String {
    let cleaned = raw
        .replace('#', "\\")
        .rsplit('\\')
        .next()
        .unwrap_or(raw)
        .to_string();
    let base = cleaned
        .strip_suffix(".exe")
        .or_else(|| cleaned.strip_suffix(".EXE"))
        .unwrap_or(&cleaned);
    // Packaged store app names like Microsoft.WindowsCamera_8wekyb3d8bbwe
    if let Some((left, _)) = base.split_once('_') {
        left.rsplit('.').next().unwrap_or(left).to_string()
    } else {
        base.to_string()
    }
}

unsafe fn query_reg_u64(hkey: HKEY, name: &str) -> Option<u64> {
    let w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut val = 0u64;
    let mut sz = std::mem::size_of::<u64>() as u32;
    let mut ty = REG_VALUE_TYPE::default();
    if RegQueryValueExW(
        hkey,
        PCWSTR(w.as_ptr()),
        None,
        Some(&mut ty),
        Some(&mut val as *mut u64 as *mut u8),
        Some(&mut sz),
    )
    .is_ok()
    {
        Some(val)
    } else {
        None
    }
}

unsafe fn scan_consent_key(base_path: &str, device_label: &str, now_unix: u64, out: &mut Vec<DeviceAccessEvent>) {
    let w_base: Vec<u16> = base_path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut root = HKEY::default();
    if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(w_base.as_ptr()), 0, KEY_READ, &mut root).is_err() {
        return;
    }
    let mut idx = 0u32;
    let mut name_buf = [0u16; 260];
    loop {
        let mut len = name_buf.len() as u32;
        if RegEnumKeyExW(
            root,
            idx,
            windows::core::PWSTR(name_buf.as_mut_ptr()),
            &mut len,
            None,
            windows::core::PWSTR::null(),
            None,
            None,
        )
        .is_err()
        {
            break;
        }
        idx += 1;
        let sub_name = String::from_utf16_lossy(&name_buf[..len as usize]);
        if sub_name.eq_ignore_ascii_case("NonPackaged") {
            continue;
        }
        let full = format!("{}\\{}", base_path, sub_name);
        let w_full: Vec<u16> = full.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hk = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(w_full.as_ptr()), 0, KEY_READ, &mut hk).is_ok() {
            let start = query_reg_u64(hk, "LastUsedTimeStart").unwrap_or(0);
            let stop = query_reg_u64(hk, "LastUsedTimeStop").unwrap_or(0);
            let _ = RegCloseKey(hk);
            if start > 0 {
                let active_now = stop == 0;
                let ts = filetime_to_unix_secs(if stop > 0 { stop } else { start });
                // Only show entries from the last 14 days (or live right now)
                if active_now || now_unix.saturating_sub(ts) <= 14 * 86400 {
                    out.push(DeviceAccessEvent {
                        device: device_label.into(),
                        app: friendly_consent_app(&sub_name),
                        active_now,
                        ago_text: if active_now {
                            "LIVE NOW".into()
                        } else {
                            fmt_ago(ts, now_unix)
                        },
                        sort_ts: if active_now { u64::MAX } else { ts },
                    });
                }
            }
        }
    }
    let _ = RegCloseKey(root);
}

unsafe fn scan_run_key(hive: HKEY, path: &str, scope: &str, out: &mut Vec<StartupEntry>) {
    let w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut hk = HKEY::default();
    if RegOpenKeyExW(hive, PCWSTR(w.as_ptr()), 0, KEY_READ, &mut hk).is_err() {
        return;
    }
    let mut idx = 0u32;
    let mut name_buf = [0u16; 256];
    let mut val_buf = [0u8; 1024];
    loop {
        let mut nlen = name_buf.len() as u32;
        let mut vlen = val_buf.len() as u32;
        let mut ty = 0u32;
        if RegEnumValueW(
            hk,
            idx,
            windows::core::PWSTR(name_buf.as_mut_ptr()),
            &mut nlen,
            None,
            Some(&mut ty),
            Some(val_buf.as_mut_ptr()),
            Some(&mut vlen),
        )
        .is_err()
        {
            break;
        }
        idx += 1;
        let name = String::from_utf16_lossy(&name_buf[..nlen as usize]);
        let target = if vlen >= 2 {
            let u16s: Vec<u16> = val_buf[..(vlen as usize & !1)]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&x| x != 0)
                .collect();
            String::from_utf16_lossy(&u16s)
        } else {
            String::new()
        };
        if !name.is_empty() {
            out.push(StartupEntry {
                name,
                scope: scope.into(),
                target,
            });
        }
    }
    let _ = RegCloseKey(hk);
}

fn scan_net_talkers() -> Vec<NetTalker> {
    let Ok(out) = Command::new("netstat")
        .args(["-ano", "-p", "TCP"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut by_pid: HashMap<u32, (u32, String)> = HashMap::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 || parts[3] != "ESTABLISHED" {
            continue;
        }
        let remote = parts[2];
        if remote.starts_with("127.0.0.1:") || remote.starts_with("[::1]:") {
            continue;
        }
        let Ok(pid) = parts[4].parse::<u32>() else {
            continue;
        };
        if pid <= 4 {
            continue;
        }
        let e = by_pid.entry(pid).or_insert_with(|| (0, remote.to_string()));
        e.0 += 1;
    }
    if by_pid.is_empty() {
        return Vec::new();
    }
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut by_app: HashMap<String, NetTalker> = HashMap::new();
    for (pid, (conns, remote)) in by_pid {
        let app = sys
            .process(sysinfo::Pid::from_u32(pid))
            .map(|p| {
                let s = p.name().to_string_lossy().to_string();
                s.strip_suffix(".exe").unwrap_or(&s).to_string()
            })
            .unwrap_or_else(|| format!("PID {}", pid));
        let entry = by_app.entry(app.clone()).or_insert(NetTalker {
            app,
            pid,
            conns: 0,
            sample_remote: remote,
        });
        entry.conns += conns;
    }
    let mut list: Vec<NetTalker> = by_app.into_values().collect();
    list.sort_by(|a, b| b.conns.cmp(&a.conns));
    list.truncate(6);
    list
}

fn scan_wake_blockers(kuro_caffeine: &str) -> Vec<WakeBlocker> {
    let mut out = Vec::new();
    if kuro_caffeine != "off" {
        out.push(WakeBlocker {
            kind: "KURO".into(),
            app: "Kuro Keep Awake".into(),
            reason: format!("Mode: {}", kuro_caffeine),
        });
    }
    if let Ok(res) = Command::new("powercfg")
        .arg("/requests")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let text = String::from_utf8_lossy(&res.stdout);
        let mut section = String::new();
        let mut pending_app = String::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.ends_with(':') && line.chars().all(|c| c.is_ascii_uppercase() || c == ':' || c == ' ') {
                section = line.trim_end_matches(':').to_string();
                pending_app.clear();
                continue;
            }
            if line.is_empty() || line.eq_ignore_ascii_case("None.") || line.contains("administrator") {
                continue;
            }
            if line.starts_with('[') {
                let app = line
                    .rsplit('\\')
                    .next()
                    .unwrap_or(line)
                    .trim_matches(|c| c == '[' || c == ']')
                    .to_string();
                pending_app = app;
            } else if !pending_app.is_empty() {
                out.push(WakeBlocker {
                    kind: if section.is_empty() { "WAKE".into() } else { section.clone() },
                    app: std::mem::take(&mut pending_app),
                    reason: line.to_string(),
                });
            }
        }
        if !pending_app.is_empty() {
            out.push(WakeBlocker {
                kind: section,
                app: pending_app,
                reason: "Active wake lock".into(),
            });
        }
    }
    out.truncate(6);
    out
}

pub fn scan_behind_my_back(kuro_caffeine: &str) -> BehindBackReport {
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut timeline = Vec::new();
    let mut startup_apps = Vec::new();
    unsafe {
        let base = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";
        scan_consent_key(&format!("{}\\microphone", base), "Mic", now_unix, &mut timeline);
        scan_consent_key(&format!("{}\\microphone\\NonPackaged", base), "Mic", now_unix, &mut timeline);
        scan_consent_key(&format!("{}\\webcam", base), "Cam", now_unix, &mut timeline);
        scan_consent_key(&format!("{}\\webcam\\NonPackaged", base), "Cam", now_unix, &mut timeline);

        let run_path = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run";
        scan_run_key(HKEY_CURRENT_USER, run_path, "User", &mut startup_apps);
        scan_run_key(HKEY_LOCAL_MACHINE, run_path, "System", &mut startup_apps);
    }
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        let sdir = appdata.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        if let Ok(rd) = std::fs::read_dir(sdir) {
            for e in rd.flatten() {
                let p = e.path();
                if let Some(name) = p.file_stem().and_then(|s| s.to_str()) {
                    if !name.eq_ignore_ascii_case("desktop") {
                        startup_apps.push(StartupEntry {
                            name: name.to_string(),
                            scope: "Folder".into(),
                            target: p.to_string_lossy().to_string(),
                        });
                    }
                }
            }
        }
    }
    timeline.sort_by(|a, b| b.sort_ts.cmp(&a.sort_ts));
    timeline.truncate(10);
    startup_apps.truncate(12);

    let net_talkers = scan_net_talkers();
    let wake_blockers = scan_wake_blockers(kuro_caffeine);

    BehindBackReport {
        timeline,
        startup_apps,
        net_talkers,
        wake_blockers,
    }
}
