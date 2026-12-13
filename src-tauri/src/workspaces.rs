use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use windows::core::PWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, SetWindowPos,
    ShowWindow, GWL_EXSTYLE, HWND_TOP, SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE,
    WS_EX_TOOLWINDOW,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedWindow {
    pub app: String,
    pub exe_path: String,
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspacePreset {
    pub id: String,
    pub name: String,
    pub windows: Vec<SavedWindow>,
    pub saved_at: u64,
}

pub struct WorkspaceStore {
    file: PathBuf,
    presets: Mutex<Vec<WorkspacePreset>>,
}

unsafe fn query_exe_path(pid: u32) -> Option<String> {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(
        h,
        PROCESS_NAME_FORMAT(0),
        PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .is_ok();
    let _ = windows::Win32::Foundation::CloseHandle(h);
    if ok {
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    } else {
        None
    }
}

unsafe extern "system" fn enum_capture_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<SavedWindow>);
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW.0) != 0 {
        return BOOL(1);
    }
    let tlen = GetWindowTextLengthW(hwnd);
    if tlen <= 0 {
        return BOOL(1);
    }
    let mut tbuf = vec![0u16; (tlen + 1) as usize];
    let n = GetWindowTextW(hwnd, &mut tbuf) as usize;
    let title = String::from_utf16_lossy(&tbuf[..n]);
    if matches!(title.as_str(), "Kuro" | "Program Manager" | "Windows Input Experience") {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || pid == std::process::id() {
        return BOOL(1);
    }
    let Some(exe_path) = query_exe_path(pid) else {
        return BOOL(1);
    };
    let low = exe_path.to_lowercase();
    if low.ends_with("applicationframehost.exe") || low.ends_with("textinputhost.exe") {
        return BOOL(1);
    }
    let mut r = RECT::default();
    if GetWindowRect(hwnd, &mut r).is_err() {
        return BOOL(1);
    }
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    if w < 180 || h < 120 {
        return BOOL(1);
    }
    let app = std::path::Path::new(&exe_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "App".into());
    out.push(SavedWindow {
        app,
        exe_path,
        title,
        x: r.left,
        y: r.top,
        w,
        h,
        maximized: IsZoomed(hwnd).as_bool(),
    });
    BOOL(1)
}

unsafe extern "system" fn enum_open_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let map = &mut *(lparam.0 as *mut HashMap<String, Vec<HWND>>);
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW.0) != 0 || GetWindowTextLengthW(hwnd) <= 0 {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if let Some(exe) = query_exe_path(pid) {
        map.entry(exe.to_lowercase()).or_default().push(hwnd);
    }
    BOOL(1)
}

impl WorkspaceStore {
    pub fn open(data_dir: &PathBuf) -> Arc<Self> {
        let _ = std::fs::create_dir_all(data_dir);
        let file = data_dir.join("workspaces.json");
        let presets = std::fs::read_to_string(&file)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<WorkspacePreset>>(&s).ok())
            .unwrap_or_default();
        Arc::new(Self {
            file,
            presets: Mutex::new(presets),
        })
    }

    fn persist(&self, list: &[WorkspacePreset]) {
        if let Ok(json) = serde_json::to_string_pretty(list) {
            let _ = std::fs::write(&self.file, json);
        }
    }

    pub fn list(&self) -> Vec<WorkspacePreset> {
        self.presets.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn capture_current(&self, name: &str) -> Vec<WorkspacePreset> {
        let mut windows = Vec::<SavedWindow>::new();
        unsafe {
            let _ = EnumWindows(
                Some(enum_capture_cb),
                LPARAM(&mut windows as *mut Vec<SavedWindow> as isize),
            );
        }
        windows.truncate(10);
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let clean = name.trim();
        let preset = WorkspacePreset {
            id: format!("ws-{}", ts),
            name: if clean.is_empty() {
                "Workspace".into()
            } else {
                clean.to_string()
            },
            windows,
            saved_at: ts,
        };
        if let Ok(mut g) = self.presets.lock() {
            g.insert(0, preset);
            g.truncate(12);
            self.persist(&g);
            return g.clone();
        }
        vec![]
    }

    pub fn delete(&self, id: &str) -> Vec<WorkspacePreset> {
        if let Ok(mut g) = self.presets.lock() {
            g.retain(|p| p.id != id);
            self.persist(&g);
            return g.clone();
        }
        vec![]
    }

    pub fn restore(&self, id: &str) -> Result<String, String> {
        let preset = self
            .presets
            .lock()
            .ok()
            .and_then(|g| g.iter().find(|p| p.id == id).cloned())
            .ok_or_else(|| "Workspace not found".to_string())?;

        let mut open_map: HashMap<String, Vec<HWND>> = HashMap::new();
        unsafe {
            let _ = EnumWindows(
                Some(enum_open_cb),
                LPARAM(&mut open_map as *mut HashMap<String, Vec<HWND>> as isize),
            );
        }

        let mut positioned = 0usize;
        let mut launched = 0usize;
        for w in &preset.windows {
            let key = w.exe_path.to_lowercase();
            if let Some(list) = open_map.get_mut(&key) {
                if let Some(hwnd) = list.pop() {
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                        let _ = SetWindowPos(hwnd, HWND_TOP, w.x, w.y, w.w, w.h, SWP_NOZORDER);
                        if w.maximized {
                            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                        }
                    }
                    positioned += 1;
                    continue;
                }
            }
            if std::path::Path::new(&w.exe_path).exists() {
                if std::process::Command::new(&w.exe_path).spawn().is_ok() {
                    launched += 1;
                }
            }
        }
        Ok(format!(
            "Restored {} ({} placed, {} launched)",
            preset.name, positioned, launched
        ))
    }
}

unsafe extern "system" fn enum_top_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HWND>);
    if out.len() >= 4 {
        return BOOL(0);
    }
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW.0) != 0 {
        return BOOL(1);
    }
    let tlen = GetWindowTextLengthW(hwnd);
    if tlen <= 0 {
        return BOOL(1);
    }
    let mut tbuf = vec![0u16; (tlen + 1) as usize];
    let n = GetWindowTextW(hwnd, &mut tbuf) as usize;
    let title = String::from_utf16_lossy(&tbuf[..n]);
    if matches!(
        title.as_str(),
        "Kuro" | "Program Manager" | "Windows Input Experience"
    ) {
        return BOOL(1);
    }
    let mut r = RECT::default();
    if GetWindowRect(hwnd, &mut r).is_ok() && (r.right - r.left) >= 200 && (r.bottom - r.top) >= 150
    {
        out.push(hwnd);
    }
    BOOL(1)
}

/// One-click Smart Window Layouts on the active monitor's work area (respecting taskbar)
pub fn apply_smart_layout(layout: &str) -> String {
    unsafe {
        let mut wins: Vec<HWND> = Vec::new();
        let _ = EnumWindows(
            Some(enum_top_windows_cb),
            LPARAM(&mut wins as *mut _ as isize),
        );
        if wins.is_empty() {
            return "No open windows to arrange".into();
        }
        let anchor = {
            let fg = GetForegroundWindow();
            if !fg.0.is_null() { fg } else { wins[0] }
        };
        let mon = MonitorFromWindow(anchor, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            return "Could not read monitor bounds".into();
        }
        let w = mi.rcWork;
        let ww = w.right - w.left;
        let wh = w.bottom - w.top;
        let gap = 8;

        let slots: Vec<(i32, i32, i32, i32)> = match layout {
            "split50" => {
                let hw = (ww - gap * 3) / 2;
                vec![
                    (w.left + gap, w.top + gap, hw, wh - gap * 2),
                    (w.left + gap * 2 + hw, w.top + gap, hw, wh - gap * 2),
                ]
            }
            "code65" => {
                let lw = ((ww - gap * 3) as f32 * 0.65) as i32;
                let rw = ww - gap * 3 - lw;
                vec![
                    (w.left + gap, w.top + gap, lw, wh - gap * 2),
                    (w.left + gap * 2 + lw, w.top + gap, rw, wh - gap * 2),
                ]
            }
            "focus" => {
                let fw = (ww as f32 * 0.76) as i32;
                let fh = (wh as f32 * 0.90) as i32;
                vec![(w.left + (ww - fw) / 2, w.top + (wh - fh) / 2, fw, fh)]
            }
            "tri" => {
                let lw = (ww - gap * 3) / 2;
                let rw = ww - gap * 3 - lw;
                let hh = (wh - gap * 3) / 2;
                vec![
                    (w.left + gap, w.top + gap, lw, wh - gap * 2),
                    (w.left + gap * 2 + lw, w.top + gap, rw, hh),
                    (w.left + gap * 2 + lw, w.top + gap * 2 + hh, rw, hh),
                ]
            }
            "grid2x2" => {
                let hw = (ww - gap * 3) / 2;
                let hh = (wh - gap * 3) / 2;
                vec![
                    (w.left + gap, w.top + gap, hw, hh),
                    (w.left + gap * 2 + hw, w.top + gap, hw, hh),
                    (w.left + gap, w.top + gap * 2 + hh, hw, hh),
                    (w.left + gap * 2 + hw, w.top + gap * 2 + hh, hw, hh),
                ]
            }
            _ => return "Unknown layout".into(),
        };

        let mut moved = 0usize;
        for (hwnd, (x, y, rw, rh)) in wins.into_iter().zip(slots.into_iter()) {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetWindowPos(hwnd, HWND_TOP, x, y, rw, rh, SWP_NOZORDER | SWP_NOACTIVATE);
            moved += 1;
        }
        format!("Layout '{}' applied to {} window(s)", layout, moved)
    }
}
