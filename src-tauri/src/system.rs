use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDevicePropertyW, DIGCF_ALLCLASSES, DIGCF_PRESENT, SP_DEVINFO_DATA,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_NAME, DEVPROPTYPE, DEVPROPKEY,
};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED,
    ES_SYSTEM_REQUIRED, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, REG_VALUE_TYPE,
};

#[derive(Debug, Clone, Serialize)]
pub struct PrivacyStatus {
    pub mic_active: bool,
    pub mic_app: Option<String>,
    pub cam_active: bool,
    pub cam_app: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BluetoothBattery {
    pub name: String,
    pub battery: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct TopCulprit {
    pub name: String,
    pub pid: u32,
    pub cpu_pct: f32,
    pub mem_mb: f32,
    pub proc_count: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthReport {
    pub status: String, // "healthy" | "elevated" | "high"
    pub headline: String,
    pub suggestion: String,
    pub disk_c_free_gb: f32,
    pub disk_c_total_gb: f32,
    pub top_cpu: Vec<TopCulprit>,
    pub top_mem: Vec<TopCulprit>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemVitals {
    pub cpu_pct: f32,
    pub mem_used_gb: f32,
    pub mem_total_gb: f32,
    pub mem_pct: f32,
    pub net_rx_kbps: f32,
    pub net_tx_kbps: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct CaffeineState {
    pub mode: String,
    pub remaining_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatteryInfo {
    pub percent: u8,
    pub charging: bool,
    pub has_battery: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct WifiInfo {
    pub connected: bool,
    pub ssid: String,
    pub signal_pct: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct DevServer {
    pub port: u16,
    pub pid: u32,
    pub process: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub name: String,
    pub path: String,
    pub kind: String, // "app" | "file" | "folder" | "image"
}

pub struct SystemEngine {
    sys: Mutex<System>,
    nets: Mutex<Networks>,
    caffeine_mode: Mutex<(String, Option<Instant>)>,
}

impl SystemEngine {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_memory();
        sys.refresh_cpu_usage();
        let nets = Networks::new_with_refreshed_list();
        Self {
            sys: Mutex::new(sys),
            nets: Mutex::new(nets),
            caffeine_mode: Mutex::new(("off".into(), None)),
        }
    }

    pub fn sample_vitals(&self) -> SystemVitals {
        let (cpu_pct, mem_used_gb, mem_total_gb, mem_pct) = {
            let mut s = self.sys.lock().unwrap();
            s.refresh_cpu_usage();
            s.refresh_memory();
            let used = s.used_memory() as f32 / (1024.0 * 1024.0 * 1024.0);
            let total = (s.total_memory() as f32 / (1024.0 * 1024.0 * 1024.0)).max(1.0);
            (s.global_cpu_usage(), used, total, (used / total) * 100.0)
        };
        let (rx_kb, tx_kb) = {
            let mut n = self.nets.lock().unwrap();
            n.refresh();
            let mut rx = 0u64;
            let mut tx = 0u64;
            for (_, data) in n.iter() {
                rx += data.received();
                tx += data.transmitted();
            }
            (rx as f32 / 1024.0, tx as f32 / 1024.0)
        };
        SystemVitals {
            cpu_pct,
            mem_used_gb,
            mem_total_gb,
            mem_pct,
            net_rx_kbps: rx_kb,
            net_tx_kbps: tx_kb,
        }
    }

    pub fn explain_health(&self) -> HealthReport {
        use std::collections::HashMap;
        let (cpu_pct, mem_pct, top_cpu, top_mem) = {
            let mut s = self.sys.lock().unwrap();
            s.refresh_cpu_usage();
            s.refresh_memory();
            s.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

            let cores = (s.cpus().len() as f32).max(1.0);
            let mut by_app: HashMap<String, TopCulprit> = HashMap::new();
            for (pid, p) in s.processes() {
                let raw = p.name().to_string_lossy().to_string();
                let name = raw.trim_end_matches(".exe").to_string();
                if matches!(name.to_lowercase().as_str(), "idle" | "system" | "memory compression" | "kuro") {
                    continue;
                }
                let cpu = p.cpu_usage() / cores;
                let mem_mb = p.memory() as f32 / (1024.0 * 1024.0);
                let entry = by_app.entry(name.clone()).or_insert(TopCulprit {
                    name,
                    pid: pid.as_u32(),
                    cpu_pct: 0.0,
                    mem_mb: 0.0,
                    proc_count: 0,
                });
                if mem_mb > entry.mem_mb / entry.proc_count.max(1) as f32 {
                    entry.pid = pid.as_u32();
                }
                entry.cpu_pct += cpu;
                entry.mem_mb += mem_mb;
                entry.proc_count += 1;
            }
            let mut list_cpu: Vec<TopCulprit> = by_app.values().cloned().collect();
            list_cpu.sort_by(|a, b| b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(std::cmp::Ordering::Equal));
            list_cpu.truncate(3);

            let mut list_mem: Vec<TopCulprit> = by_app.into_values().collect();
            list_mem.sort_by(|a, b| b.mem_mb.partial_cmp(&a.mem_mb).unwrap_or(std::cmp::Ordering::Equal));
            list_mem.truncate(4);

            let used = s.used_memory() as f32;
            let total = (s.total_memory() as f32).max(1.0);
            (s.global_cpu_usage(), (used / total) * 100.0, list_cpu, list_mem)
        };

        let disks = Disks::new_with_refreshed_list();
        let (disk_c_free_gb, disk_c_total_gb) = disks
            .iter()
            .find(|d| d.mount_point().to_string_lossy().to_uppercase().starts_with("C:"))
            .map(|d| {
                (
                    d.available_space() as f32 / (1024.0 * 1024.0 * 1024.0),
                    d.total_space() as f32 / (1024.0 * 1024.0 * 1024.0),
                )
            })
            .unwrap_or((0.0, 0.0));

        let (status, headline, suggestion) = if cpu_pct >= 75.0 {
            let lead = top_cpu.first().map(|c| format!("{} ({:.0}% CPU)", c.name, c.cpu_pct)).unwrap_or_else(|| "a background task".into());
            (
                "high".into(),
                format!("High CPU load ({:.0}%) driven by {}", cpu_pct, lead),
                "End the heavy process below or wait for builds/renders to finish.".into(),
            )
        } else if mem_pct >= 80.0 {
            let lead = top_mem.first().map(|c| format!("{} ({:.1} GB)", c.name, c.mem_mb / 1024.0)).unwrap_or_else(|| "open apps".into());
            (
                "high".into(),
                format!("Memory tight ({:.0}%) — {} is top consumer", mem_pct, lead),
                "Close idle browser tabs or end unused apps below.".into(),
            )
        } else if disk_c_total_gb > 0.0 && disk_c_free_gb < 20.0 {
            (
                "elevated".into(),
                format!("Low C: storage — {:.1} GB free", disk_c_free_gb),
                "Clear Downloads, temp files, or old Rust target/ build folders.".into(),
            )
        } else if cpu_pct >= 50.0 || mem_pct >= 68.0 {
            let lead = top_mem.first().map(|c| format!("{} ({:.1} GB)", c.name, c.mem_mb / 1024.0)).unwrap_or_default();
            (
                "elevated".into(),
                format!("Moderate load · Top RAM: {}", lead),
                "Everything is responsive — end any background app below if needed.".into(),
            )
        } else {
            (
                "healthy".into(),
                format!("PC healthy · {:.0}% CPU · {:.0}% RAM · {:.0} GB free", cpu_pct, mem_pct, disk_c_free_gb),
                "No bottlenecks detected.".into(),
            )
        };

        HealthReport {
            status,
            headline,
            suggestion,
            disk_c_free_gb,
            disk_c_total_gb,
            top_cpu,
            top_mem,
        }
    }

    pub fn set_caffeine(&self, mode: &str) -> CaffeineState {
        let expiry = match mode {
            "30m" => Some(Instant::now() + Duration::from_secs(30 * 60)),
            "2h" => Some(Instant::now() + Duration::from_secs(2 * 60 * 60)),
            "indefinite" => None,
            _ => None,
        };
        let active = matches!(mode, "30m" | "2h" | "indefinite");
        unsafe {
            if active {
                SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
            } else {
                SetThreadExecutionState(ES_CONTINUOUS);
            }
        }
        let clean = if active { mode } else { "off" }.to_string();
        if let Ok(mut g) = self.caffeine_mode.lock() {
            *g = (clean.clone(), expiry);
        }
        self.caffeine_state()
    }

    pub fn caffeine_state(&self) -> CaffeineState {
        let mut g = self.caffeine_mode.lock().unwrap();
        if g.0 != "off" {
            if let Some(exp) = g.1 {
                if Instant::now() >= exp {
                    unsafe {
                        SetThreadExecutionState(ES_CONTINUOUS);
                    }
                    *g = ("off".into(), None);
                    return CaffeineState {
                        mode: "off".into(),
                        remaining_secs: None,
                    };
                }
                return CaffeineState {
                    mode: g.0.clone(),
                    remaining_secs: Some(exp.saturating_duration_since(Instant::now()).as_secs()),
                };
            }
        }
        CaffeineState {
            mode: g.0.clone(),
            remaining_secs: None,
        }
    }
}

fn read_reg_u64(hkey: HKEY, name: &str) -> Option<u64> {
    let wname: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut val = 0u64;
    let mut size = std::mem::size_of::<u64>() as u32;
    let mut ty = REG_VALUE_TYPE::default();
    unsafe {
        if RegQueryValueExW(
            hkey,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut ty),
            Some(&mut val as *mut u64 as *mut u8),
            Some(&mut size),
        )
        .is_ok()
        {
            Some(val)
        } else {
            None
        }
    }
}

fn check_consent_branch(subpath: &str) -> Option<String> {
    let wpath: Vec<u16> = subpath.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wpath.as_ptr()),
            0,
            KEY_READ,
            &mut root,
        )
        .is_err()
        {
            return None;
        }
        let mut idx = 0u32;
        let mut name_buf = [0u16; 260];
        let mut found: Option<String> = None;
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
            let key_name = String::from_utf16_lossy(&name_buf[..len as usize]);
            if key_name.eq_ignore_ascii_case("NonPackaged") {
                if let Some(inner) = check_consent_branch(&format!("{}\\NonPackaged", subpath)) {
                    found = Some(inner);
                    break;
                }
                continue;
            }
            let child_path: Vec<u16> = format!("{}\\{}", subpath, key_name)
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let mut child = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(child_path.as_ptr()),
                0,
                KEY_READ,
                &mut child,
            )
            .is_ok()
            {
                let start = read_reg_u64(child, "LastUsedTimeStart").unwrap_or(0);
                let stop = read_reg_u64(child, "LastUsedTimeStop").unwrap_or(1);
                let _ = RegCloseKey(child);
                if start > 0 && stop == 0 {
                    let pretty = key_name
                        .split(['#', '\\', '_'])
                        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("exe"))
                        .last()
                        .unwrap_or(&key_name)
                        .to_string();
                    found = Some(pretty);
                    break;
                }
            }
        }
        let _ = RegCloseKey(root);
        found
    }
}

pub fn check_privacy_status() -> PrivacyStatus {
    let mic_app = check_consent_branch(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone",
    );
    let cam_app = check_consent_branch(
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\webcam",
    );
    PrivacyStatus {
        mic_active: mic_app.is_some(),
        mic_app,
        cam_active: cam_app.is_some(),
        cam_app,
    }
}

// DEVPKEY_Bluetooth_Battery {104EA319-6EE2-4701-BD47-8DDBF425BBE5}, pid 2
const DEVPKEY_BT_BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5),
    pid: 2,
};

/// Safe PnP query for Bluetooth battery % without opening BLE GATT connections.
pub fn query_bluetooth_batteries() -> Vec<BluetoothBattery> {
    let mut out = Vec::new();
    unsafe {
        let Ok(hdev) = SetupDiGetClassDevsW(None, None, None, DIGCF_ALLCLASSES | DIGCF_PRESENT)
        else {
            return out;
        };
        let mut idx = 0u32;
        loop {
            let mut info = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(hdev, idx, &mut info).is_err() {
                break;
            }
            idx += 1;

            let mut prop_type = DEVPROPTYPE::default();
            let mut batt_buf = [0u8; 4];
            let mut req_size = 0u32;
            if SetupDiGetDevicePropertyW(
                hdev,
                &info,
                &DEVPKEY_BT_BATTERY,
                &mut prop_type,
                Some(&mut batt_buf),
                Some(&mut req_size),
                0,
            )
            .is_ok()
                && req_size >= 1
            {
                let pct = batt_buf[0].min(100);
                let mut name_buf = [0u8; 512];
                let mut ntype = DEVPROPTYPE::default();
                let mut nsize = 0u32;
                let name = if SetupDiGetDevicePropertyW(
                    hdev,
                    &info,
                    &DEVPKEY_NAME,
                    &mut ntype,
                    Some(&mut name_buf),
                    Some(&mut nsize),
                    0,
                )
                .is_ok()
                    && nsize >= 2
                {
                    let u16s = std::slice::from_raw_parts(
                        name_buf.as_ptr() as *const u16,
                        (nsize as usize) / 2,
                    );
                    String::from_utf16_lossy(u16s)
                        .trim_end_matches('\0')
                        .to_string()
                } else {
                    "Bluetooth Device".into()
                };
                if !out.iter().any(|d: &BluetoothBattery| d.name == name) {
                    out.push(BluetoothBattery { name, battery: pct });
                }
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(hdev);
    }
    out
}

pub fn get_battery_info() -> BatteryInfo {
    let mut sps = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut sps).is_ok() {
            let has_battery = sps.BatteryFlag != 128 && sps.BatteryLifePercent <= 100;
            return BatteryInfo {
                percent: if has_battery { sps.BatteryLifePercent } else { 100 },
                charging: sps.ACLineStatus == 1,
                has_battery,
            };
        }
    }
    BatteryInfo {
        percent: 100,
        charging: true,
        has_battery: false,
    }
}

pub fn get_wifi_info() -> WifiInfo {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let out = std::process::Command::new("netsh")
        .args(["wlan", "show", "interfaces"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout);
        let mut ssid = String::new();
        let mut connected = false;
        let mut signal = 0u8;
        for line in s.lines() {
            let trimmed = line.trim();
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim().to_lowercase();
                let val = v.trim();
                if key == "state" {
                    connected = val.eq_ignore_ascii_case("connected");
                } else if key == "ssid" && ssid.is_empty() {
                    ssid = val.to_string();
                } else if key == "signal" {
                    signal = val.trim_end_matches('%').parse::<u8>().unwrap_or(0);
                }
            }
        }
        return WifiInfo {
            connected,
            ssid,
            signal_pct: signal,
        };
    }
    WifiInfo {
        connected: false,
        ssid: String::new(),
        signal_pct: 0,
    }
}

pub fn disconnect_wifi() -> WifiInfo {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let _ = std::process::Command::new("netsh")
        .args(["wlan", "disconnect"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    get_wifi_info()
}

pub fn list_dev_servers() -> Vec<DevServer> {
    use std::collections::{HashMap, HashSet};
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut pid_names: HashMap<u32, String> = HashMap::new();
    for (pid, proc_) in sys.processes() {
        pid_names.insert(pid.as_u32(), proc_.name().to_string_lossy().to_string());
    }

    let Ok(out) = std::process::Command::new("netstat")
        .args(["-ano", "-p", "TCP"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return vec![];
    };

    let dev_bins = [
        "node", "bun", "deno", "python", "uvicorn", "ruby", "go", "cargo", "java", "dotnet",
        "php", "caddy", "nginx", "vite", "next", "esbuild",
    ];
    let mut seen_ports = HashSet::new();
    let mut servers = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 5 && parts[0] == "TCP" && parts[3] == "LISTENING" {
            let local = parts[1];
            let Some((_, port_s)) = local.rsplit_once(':') else {
                continue;
            };
            let Ok(port) = port_s.parse::<u16>() else {
                continue;
            };
            if port < 1024 || port == 47821 || !seen_ports.insert(port) {
                continue;
            }
            let Ok(pid) = parts[4].parse::<u32>() else {
                continue;
            };
            let pname = pid_names.get(&pid).cloned().unwrap_or_default();
            let low = pname.to_lowercase();
            let is_dev = dev_bins.iter().any(|b| low.starts_with(b))
                || matches!(port, 1420 | 3000..=3010 | 4000..=4321 | 5000..=5180 | 8000..=8888 | 31337);
            if is_dev {
                servers.push(DevServer {
                    port,
                    pid,
                    process: pname.trim_end_matches(".exe").to_string(),
                    url: format!("http://localhost:{}", port),
                });
            }
        }
    }
    servers.sort_by_key(|s| s.port);
    servers.truncate(12);
    servers
}

pub fn kill_process_pid(pid: u32) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    std::process::Command::new("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn kill_process_name(name: &str) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let img = if name.to_lowercase().ends_with(".exe") {
        name.to_string()
    } else {
        format!("{}.exe", name)
    };
    std::process::Command::new("taskkill")
        .args(["/F", "/IM", &img])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn set_display_mode(mode: &str) -> bool {
    let arg = match mode {
        "internal" => "/internal",
        "clone" => "/clone",
        "extend" => "/extend",
        "external" => "/external",
        _ => return false,
    };
    std::process::Command::new("DisplaySwitch.exe")
        .arg(arg)
        .spawn()
        .is_ok()
}

pub fn open_target(target: &str) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", target])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub fn run_shell_command(cmd_line: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", cmd_line])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(if stdout.is_empty() { "Done".into() } else { stdout.chars().take(120).collect() })
    } else {
        Err(if stderr.is_empty() { "Command failed".into() } else { stderr.chars().take(120).collect() })
    }
}

pub fn quick_search(query: &str, filter: &str) -> Vec<SearchHit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return vec![];
    }
    let mut hits = Vec::new();

    // Instant Windows 11 Settings deep links
    if filter == "all" || filter == "settings" {
        let settings_links = [
            ("Display Settings", "ms-settings:display"),
            ("Sound & Audio Settings", "ms-settings:sound"),
            ("Bluetooth & Devices", "ms-settings:bluetooth"),
            ("Wi-Fi & Network", "ms-settings:network-wifi"),
            ("Battery & Power", "ms-settings:powersleep"),
            ("Installed Apps", "ms-settings:appsfeatures"),
            ("Startup Apps", "ms-settings:startupapps"),
            ("Notifications Settings", "ms-settings:notifications"),
            ("Storage & Disk Cleanup", "ms-settings:storagesense"),
            ("Windows Update", "ms-settings:windowsupdate"),
            ("Task Manager", "taskmgr.exe"),
        ];
        for (name, uri) in settings_links {
            if name.to_lowercase().contains(&q) || uri.to_lowercase().contains(&q) {
                hits.push(SearchHit {
                    name: name.into(),
                    path: uri.into(),
                    kind: "setting".into(),
                });
            }
        }
    }

    let mut roots: Vec<(std::path::PathBuf, &str)> = Vec::new();

    if filter == "all" || filter == "apps" {
        if let Some(pd) = std::env::var_os("ProgramData") {
            roots.push((
                std::path::PathBuf::from(pd)
                    .join("Microsoft\\Windows\\Start Menu\\Programs"),
                "app",
            ));
        }
        if let Some(ad) = std::env::var_os("APPDATA") {
            roots.push((
                std::path::PathBuf::from(ad)
                    .join("Microsoft\\Windows\\Start Menu\\Programs"),
                "app",
            ));
        }
    }
    if filter == "all" || filter == "recent" {
        if let Some(ad) = std::env::var_os("APPDATA") {
            roots.push((
                std::path::PathBuf::from(ad).join("Microsoft\\Windows\\Recent"),
                "recent",
            ));
        }
    }
    if filter != "apps" && filter != "settings" && filter != "recent" {
        if let Some(home) = std::env::var_os("USERPROFILE") {
            let h = std::path::PathBuf::from(home);
            roots.push((h.join("Desktop"), "file"));
            roots.push((h.join("Downloads"), "file"));
            roots.push((h.join("Documents"), "file"));
        }
    }

    fn walk(
        dir: &std::path::Path,
        depth: u8,
        q: &str,
        filter: &str,
        default_kind: &str,
        hits: &mut Vec<SearchHit>,
    ) {
        if depth == 0 || hits.len() >= 24 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            if hits.len() >= 24 {
                break;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let is_dir = path.is_dir();
            let low = name.to_lowercase();

            if low.contains(q) {
                let kind = if default_kind == "recent" && low.ends_with(".lnk") {
                    "recent"
                } else if default_kind == "app" && low.ends_with(".lnk") {
                    "app"
                } else if is_dir {
                    "folder"
                } else {
                    "file"
                };
                let matches_filter = match filter {
                    "apps" => kind == "app",
                    "folders" => kind == "folder",
                    "recent" => kind == "recent",
                    "files" => kind == "file" || kind == "recent",
                    _ => true,
                };
                if matches_filter && !low.ends_with(".ini") {
                    hits.push(SearchHit {
                        name: name.trim_end_matches(".lnk").to_string(),
                        path: path.to_string_lossy().to_string(),
                        kind: kind.to_string(),
                    });
                }
            }
            if is_dir && default_kind != "recent" && !low.starts_with('.') && low != "node_modules" && low != "target" {
                walk(&path, depth - 1, q, filter, default_kind, hits);
            }
        }
    }

    for (root, kind) in roots {
        walk(&root, 2, &q, filter, kind, &mut hits);
    }
    hits.sort_by(|a, b| {
        let rank = |k: &str| match k {
            "setting" => 0,
            "app" => 1,
            "recent" => 2,
            _ => 3,
        };
        rank(&a.kind).cmp(&rank(&b.kind)).then(a.name.len().cmp(&b.name.len()))
    });
    hits.truncate(16);
    hits
}

pub fn is_startup_enabled() -> bool {
    let sub: Vec<u16> = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let val: Vec<u16> = "Kuro\0".encode_utf16().collect();
    unsafe {
        let mut hk = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr()), 0, KEY_READ, &mut hk).is_err() {
            return false;
        }
        let mut sz = 0u32;
        let ok = RegQueryValueExW(hk, PCWSTR(val.as_ptr()), None, None, None, Some(&mut sz)).is_ok();
        let _ = RegCloseKey(hk);
        ok
    }
}

pub fn set_startup_enabled(enable: bool) -> bool {
    let sub: Vec<u16> = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let val: Vec<u16> = "Kuro\0".encode_utf16().collect();
    unsafe {
        let mut hk = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hk,
        )
        .is_err()
        {
            return is_startup_enabled();
        }
        if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\"", exe.to_string_lossy());
                let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                let _ = RegSetValueExW(hk, PCWSTR(val.as_ptr()), 0, REG_SZ, Some(bytes));
            }
        } else {
            let _ = RegDeleteValueW(hk, PCWSTR(val.as_ptr()));
        }
        let _ = RegCloseKey(hk);
    }
    is_startup_enabled()
}
