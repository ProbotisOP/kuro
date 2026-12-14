use crate::system::{self, BatteryInfo, WifiInfo};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{Networks, System};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    wlan_intf_opcode_current_connection, WlanCloseHandle, WlanEnumInterfaces, WlanFreeMemory,
    WlanOpenHandle, WlanQueryInterface, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PulseSeverity {
    Info,
    Good,
    Warn,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbientMood {
    Calm,
    Active,
    Good,
    Warn,
    Critical,
}

#[derive(Debug, Clone)]
pub enum PulseAction {
    OpenHealth,
    OpenLimits,
    OpenWifi,
    MuteMic,
    EndApp(String),
    RevealFile(String),
    OpenUrl(String),
    OpenHome,
}

#[derive(Debug, Clone)]
pub struct PulseAlert {
    pub severity: PulseSeverity,
    pub badge: String,
    pub title: String,
    pub detail: String,
    pub action_label: Option<String>,
    pub action: Option<PulseAction>,
    pub duration_ms: u64,
    pub also_notify: bool,
}

#[derive(Debug, Clone)]
pub enum PulseUpdate {
    Alert(PulseAlert),
    Mood(AmbientMood),
    WifiLive(WifiInfo),
    BatteryLive(BatteryInfo),
}

/// Zero-subprocess native Win32 WLAN signal query (<0.3ms, no netsh spawn!)
pub fn query_wifi_native() -> Option<WifiInfo> {
    unsafe {
        let mut neg_ver = 0u32;
        let mut handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut neg_ver, &mut handle) != 0 {
            return None;
        }
        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let rc = WlanEnumInterfaces(handle, None, &mut list_ptr);
        if rc != 0 || list_ptr.is_null() {
            let _ = WlanCloseHandle(handle, None);
            return None;
        }
        let count = (*list_ptr).dwNumberOfItems as usize;
        let ifaces = std::slice::from_raw_parts((*list_ptr).InterfaceInfo.as_ptr(), count);
        let mut result = WifiInfo {
            connected: false,
            ssid: String::new(),
            signal_pct: 0,
        };
        for iface in ifaces {
            let mut data_size = 0u32;
            let mut data_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
            let qrc = WlanQueryInterface(
                handle,
                &iface.InterfaceGuid,
                wlan_intf_opcode_current_connection,
                None,
                &mut data_size,
                &mut data_ptr,
                None,
            );
            if qrc == 0 && !data_ptr.is_null() {
                let attrs = &*(data_ptr as *const WLAN_CONNECTION_ATTRIBUTES);
                let assoc = &attrs.wlanAssociationAttributes;
                let slen = (assoc.dot11Ssid.uSSIDLength as usize).min(32);
                let ssid = String::from_utf8_lossy(&assoc.dot11Ssid.ucSSID[..slen]).to_string();
                let sig = assoc.wlanSignalQuality.min(100) as u8;
                WlanFreeMemory(data_ptr);
                if !ssid.is_empty() || sig > 0 {
                    result = WifiInfo {
                        connected: true,
                        ssid,
                        signal_pct: sig,
                    };
                    break;
                }
            }
        }
        WlanFreeMemory(list_ptr as *const _);
        let _ = WlanCloseHandle(handle, None);
        Some(result)
    }
}

fn wifi_tier(w: &WifiInfo) -> i8 {
    if !w.connected {
        -1
    } else if w.signal_pct < 20 {
        0
    } else if w.signal_pct < 50 {
        1
    } else if w.signal_pct < 80 {
        2
    } else {
        3
    }
}

fn newest_agy_transcript(home: &Path) -> Option<PathBuf> {
    let brain = home.join(".gemini").join("antigravity-cli").join("brain");
    let rd = std::fs::read_dir(brain).ok()?;
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for entry in rd.flatten() {
        let cand = entry
            .path()
            .join(".system_generated")
            .join("logs")
            .join("transcript.jsonl");
        if let Ok(meta) = std::fs::metadata(&cand) {
            if let Ok(mt) = meta.modified() {
                if best.as_ref().map(|(t, _)| mt > *t).unwrap_or(true) {
                    best = Some((mt, cand));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn extract_ask_question_text(v: &serde_json::Value) -> Option<String> {
    let calls = v.get("tool_calls")?.as_array()?;
    for c in calls {
        if c.get("name").and_then(|x| x.as_str()) == Some("ask_question") {
            let qraw = c.pointer("/args/questions");
            if let Some(s) = qraw.and_then(|x| x.as_str()) {
                if let Ok(arr) = serde_json::from_str::<serde_json::Value>(s) {
                    if let Some(q) = arr.pointer("/0/question").and_then(|x| x.as_str()) {
                        return Some(q.to_string());
                    }
                }
            } else if let Some(q) = qraw.and_then(|x| x.pointer("/0/question")).and_then(|x| x.as_str()) {
                return Some(q.to_string());
            }
            return Some("Waiting for your choice in Antigravity".into());
        }
    }
    None
}

fn read_agy_5h_quota(home: &Path) -> Option<f64> {
    let p = home
        .join(".gemini")
        .join("antigravity-cli")
        .join("agy-hud-data")
        .join("kuro-quota.json");
    let raw = std::fs::read_to_string(p).ok()?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let reset_ms = v.pointer("/short/resetAt").and_then(|x| x.as_i64()).unwrap_or(0);
    if reset_ms > 0 && reset_ms <= now_ms {
        return Some(0.0);
    }
    v.pointer("/short/used").and_then(|x| x.as_f64())
}

fn fmt_mb_gb(mb: f32) -> String {
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{:.0} MB", mb)
    }
}

pub fn spawn_pulse_engine<F>(enabled: Arc<AtomicBool>, on_update: F)
where
    F: Fn(PulseUpdate) + Send + Sync + 'static,
{
    std::thread::Builder::new()
        .name("kuro-pulse-engine".into())
        .spawn(move || {
            let home = std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let downloads_dir = home.join("Downloads");

            let mut sys = System::new();
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let mut nets = Networks::new_with_refreshed_list();

            let mut cooldowns: HashMap<&'static str, Instant> = HashMap::new();
            let mut can_fire = |key: &'static str, secs: u64| -> bool {
                let now = Instant::now();
                if let Some(last) = cooldowns.get(key) {
                    if now.duration_since(*last) < Duration::from_secs(secs) {
                        return false;
                    }
                }
                cooldowns.insert(key, now);
                true
            };

            // Initial baselines (don't spam alerts on startup!)
            let init_wifi = query_wifi_native().unwrap_or_else(system::get_wifi_info);
            let mut last_wifi_tier = wifi_tier(&init_wifi);
            let mut last_wifi_sig = init_wifi.signal_pct;
            let mut last_bat = system::get_battery_info();
            let mut last_priv = system::check_privacy_status();
            let mut last_browser_gb: u32 = 0;
            let mut last_browser_mb: f32 = 0.0;
            let mut high_cpu_ticks: u8 = 0;
            let mut high_ram_tier: u8 = 0;
            let mut dl_burst_ticks: u8 = 0;
            let mut last_mood = AmbientMood::Calm;
            let mut last_bt_devs: HashMap<String, u8> = HashMap::new();
            let mut last_quota_pct: Option<f64> = read_agy_5h_quota(&home);
            let mut known_downloads: HashSet<String> = std::fs::read_dir(&downloads_dir)
                .ok()
                .map(|rd| {
                    rd.flatten()
                        .filter_map(|e| e.file_name().into_string().ok())
                        .collect()
                })
                .unwrap_or_default();

            // AGY transcript tail state (start at current EOF so historical prompts don't fire)
            let mut agy_path = newest_agy_transcript(&home);
            let mut agy_offset: u64 = agy_path
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok())
                .map(|m| m.len())
                .unwrap_or(0);

            let mut tick: u64 = 0;
            loop {
                std::thread::sleep(Duration::from_millis(1000));
                tick = tick.wrapping_add(1);
                let live = enabled.load(Ordering::Relaxed);

                // 1. Antigravity live prompt & reply tail (every 1s, seeks to EOF -> ~0% CPU)
                if tick % 3 == 0 {
                    if let Some(newest) = newest_agy_transcript(&home) {
                        if agy_path.as_ref() != Some(&newest) {
                            agy_offset = std::fs::metadata(&newest).map(|m| m.len()).unwrap_or(0);
                            agy_path = Some(newest);
                        }
                    }
                }
                if let Some(p) = &agy_path {
                    if let Ok(meta) = std::fs::metadata(p) {
                        let len = meta.len();
                        if len < agy_offset {
                            agy_offset = len;
                        } else if len > agy_offset {
                            if let Ok(mut f) = File::open(p) {
                                if f.seek(SeekFrom::Start(agy_offset)).is_ok() {
                                    let mut reader = BufReader::new(f);
                                    let mut line = String::new();
                                    while let Ok(n) = reader.read_line(&mut line) {
                                        if n == 0 {
                                            break;
                                        }
                                        agy_offset += n as u64;
                                        if line.contains("PLANNER_RESPONSE") {
                                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                                                if v.get("type").and_then(|x| x.as_str()) == Some("PLANNER_RESPONSE") {
                                                    if let Some(q) = extract_ask_question_text(&v) {
                                                        on_update(PulseUpdate::Alert(PulseAlert {
                                                            severity: PulseSeverity::Good,
                                                            badge: "AGY".into(),
                                                            title: "Antigravity is asking you".into(),
                                                            detail: q,
                                                            action_label: Some("Inbox".into()),
                                                            action: Some(PulseAction::OpenHome),
                                                            duration_ms: 9000,
                                                            also_notify: true,
                                                        }));
                                                    } else if v.get("tool_calls").is_none()
                                                        && v.get("content").is_some()
                                                        && live
                                                        && can_fire("agy_done", 8)
                                                    {
                                                        let snippet = v
                                                            .get("content")
                                                            .and_then(|x| x.as_str())
                                                            .unwrap_or("Response ready")
                                                            .lines()
                                                            .next()
                                                            .unwrap_or("Response ready")
                                                            .chars()
                                                            .take(80)
                                                            .collect::<String>();
                                                        on_update(PulseUpdate::Alert(PulseAlert {
                                                            severity: PulseSeverity::Good,
                                                            badge: "AGY".into(),
                                                            title: "Antigravity replied".into(),
                                                            detail: snippet,
                                                            action_label: None,
                                                            action: Some(PulseAction::OpenHome),
                                                            duration_ms: 4200,
                                                            also_notify: false,
                                                        }));
                                                    }
                                                }
                                            }
                                        }
                                        line.clear();
                                    }
                                }
                            }
                        }
                    }
                }

                if !live {
                    continue;
                }

                // 2. Real-time Native Wi-Fi Signal Tiers (<80%, <50%, <20%, Offline / Back Online) every 2s
                let mut cur_wifi_sig = last_wifi_sig;
                if tick % 2 == 0 {
                    if let Some(w) = query_wifi_native() {
                        cur_wifi_sig = if w.connected { w.signal_pct } else { 0 };
                        let tier = wifi_tier(&w);
                        if (w.signal_pct as i16 - last_wifi_sig as i16).abs() >= 3 || tier != last_wifi_tier {
                            on_update(PulseUpdate::WifiLive(w.clone()));
                        }
                        if tier < last_wifi_tier {
                            match tier {
                                -1 if can_fire("wifi_off", 20) => {
                                    on_update(PulseUpdate::Alert(PulseAlert {
                                        severity: PulseSeverity::Critical,
                                        badge: "WI-FI".into(),
                                        title: "Wi-Fi Disconnected".into(),
                                        detail: "Lost network connection".into(),
                                        action_label: Some("Wi-Fi".into()),
                                        action: Some(PulseAction::OpenWifi),
                                        duration_ms: 5200,
                                        also_notify: false,
                                    }));
                                }
                                0 if can_fire("wifi_20", 35) => {
                                    on_update(PulseUpdate::Alert(PulseAlert {
                                        severity: PulseSeverity::Critical,
                                        badge: "WI-FI".into(),
                                        title: format!("Wi-Fi Critical · {}%", w.signal_pct),
                                        detail: format!("Signal on {} dropped below 20%", w.ssid),
                                        action_label: Some("Wi-Fi".into()),
                                        action: Some(PulseAction::OpenWifi),
                                        duration_ms: 5200,
                                        also_notify: false,
                                    }));
                                }
                                1 if can_fire("wifi_50", 35) => {
                                    on_update(PulseUpdate::Alert(PulseAlert {
                                        severity: PulseSeverity::Warn,
                                        badge: "WI-FI".into(),
                                        title: format!("Wi-Fi Weak · {}%", w.signal_pct),
                                        detail: format!("Signal on {} dropped below 50%", w.ssid),
                                        action_label: Some("Wi-Fi".into()),
                                        action: Some(PulseAction::OpenWifi),
                                        duration_ms: 4500,
                                        also_notify: false,
                                    }));
                                }
                                2 if can_fire("wifi_80", 45) => {
                                    on_update(PulseUpdate::Alert(PulseAlert {
                                        severity: PulseSeverity::Info,
                                        badge: "WI-FI".into(),
                                        title: format!("Wi-Fi Signal · {}%", w.signal_pct),
                                        detail: format!("{} dipped below 80%", w.ssid),
                                        action_label: None,
                                        action: Some(PulseAction::OpenWifi),
                                        duration_ms: 3600,
                                        also_notify: false,
                                    }));
                                }
                                _ => {}
                            }
                            last_wifi_tier = tier;
                        } else if tier > last_wifi_tier {
                            // Require +5% hysteresis to step back up cleanly
                            let threshold_ok = match tier {
                                3 => w.signal_pct >= 84,
                                2 => w.signal_pct >= 55,
                                1 => w.signal_pct >= 25,
                                _ => true,
                            };
                            if last_wifi_tier == -1 && w.connected && can_fire("wifi_back", 15) {
                                on_update(PulseUpdate::Alert(PulseAlert {
                                    severity: PulseSeverity::Good,
                                    badge: "WI-FI".into(),
                                    title: format!("Back Online · {}%", w.signal_pct),
                                    detail: format!("Connected to {}", w.ssid),
                                    action_label: None,
                                    action: Some(PulseAction::OpenWifi),
                                    duration_ms: 3600,
                                    also_notify: false,
                                }));
                                last_wifi_tier = tier;
                            } else if threshold_ok {
                                if last_wifi_tier <= 1 && tier == 3 && can_fire("wifi_rec", 45) {
                                    on_update(PulseUpdate::Alert(PulseAlert {
                                        severity: PulseSeverity::Good,
                                        badge: "WI-FI".into(),
                                        title: format!("Wi-Fi Strong · {}%", w.signal_pct),
                                        detail: format!("{} recovered cleanly", w.ssid),
                                        action_label: None,
                                        action: None,
                                        duration_ms: 3200,
                                        also_notify: false,
                                    }));
                                }
                                last_wifi_tier = tier;
                            }
                        }
                        last_wifi_sig = w.signal_pct;
                    }
                }

                // 3. Mic / Camera Instant Privacy Flash (every 2s)
                if tick % 2 == 1 {
                    let priv_now = system::check_privacy_status();
                    if priv_now.cam_active && !last_priv.cam_active && can_fire("cam_on", 12) {
                        let app = priv_now.cam_app.clone().unwrap_or_else(|| "An app".into());
                        on_update(PulseUpdate::Alert(PulseAlert {
                            severity: PulseSeverity::Good,
                            badge: "CAM".into(),
                            title: format!("Camera Active · {}", app),
                            detail: "Webcam just turned on".into(),
                            action_label: Some("Audit".into()),
                            action: Some(PulseAction::OpenHealth),
                            duration_ms: 4500,
                            also_notify: false,
                        }));
                    }
                    if priv_now.mic_active && !last_priv.mic_active && can_fire("mic_on", 12) {
                        let app = priv_now.mic_app.clone().unwrap_or_else(|| "An app".into());
                        on_update(PulseUpdate::Alert(PulseAlert {
                            severity: PulseSeverity::Warn,
                            badge: "MIC".into(),
                            title: format!("Mic Live · {}", app),
                            detail: "Microphone is recording".into(),
                            action_label: Some("Mute".into()),
                            action: Some(PulseAction::MuteMic),
                            duration_ms: 4800,
                            also_notify: false,
                        }));
                    }
                    last_priv = priv_now;
                }

                // 4. Battery & Charger Live Events (every 2s)
                if tick % 2 == 0 {
                    let bat = system::get_battery_info();
                    if bat.has_battery {
                        if bat.charging != last_bat.charging || bat.percent != last_bat.percent {
                            on_update(PulseUpdate::BatteryLive(bat.clone()));
                        }
                        if bat.charging && !last_bat.charging && can_fire("bat_plug", 5) {
                            on_update(PulseUpdate::Alert(PulseAlert {
                                severity: PulseSeverity::Good,
                                badge: "POWER".into(),
                                title: format!("Charging · {}%", bat.percent),
                                detail: "Power adapter connected".into(),
                                action_label: None,
                                action: None,
                                duration_ms: 3400,
                                also_notify: false,
                            }));
                        } else if !bat.charging && last_bat.charging && can_fire("bat_unplug", 5) {
                            on_update(PulseUpdate::Alert(PulseAlert {
                                severity: PulseSeverity::Info,
                                badge: "POWER".into(),
                                title: format!("On Battery · {}%", bat.percent),
                                detail: "Charger disconnected".into(),
                                action_label: None,
                                action: None,
                                duration_ms: 3400,
                                also_notify: false,
                            }));
                        }
                        if bat.charging && bat.percent == 100 && last_bat.percent < 100 && can_fire("bat_full", 300) {
                            on_update(PulseUpdate::Alert(PulseAlert {
                                severity: PulseSeverity::Good,
                                badge: "POWER".into(),
                                title: "Battery 100% Full".into(),
                                detail: "Ready to unplug".into(),
                                action_label: None,
                                action: None,
                                duration_ms: 4200,
                                also_notify: false,
                            }));
                        }
                        if !bat.charging {
                            if bat.percent <= 10 && last_bat.percent > 10 && can_fire("bat_10", 120) {
                                on_update(PulseUpdate::Alert(PulseAlert {
                                    severity: PulseSeverity::Critical,
                                    badge: "BATTERY".into(),
                                    title: format!("Critical Battery · {}%", bat.percent),
                                    detail: "Plug in charger soon".into(),
                                    action_label: None,
                                    action: None,
                                    duration_ms: 6000,
                                    also_notify: true,
                                }));
                            } else if bat.percent <= 20 && last_bat.percent > 20 && can_fire("bat_20", 180) {
                                on_update(PulseUpdate::Alert(PulseAlert {
                                    severity: PulseSeverity::Warn,
                                    badge: "BATTERY".into(),
                                    title: format!("Low Battery · {}%", bat.percent),
                                    detail: "20% remaining".into(),
                                    action_label: None,
                                    action: None,
                                    duration_ms: 4800,
                                    also_notify: false,
                                }));
                            }
                        }
                        last_bat = bat;
                    }
                }

                // 5. CPU / RAM / Chrome Surge + Network Burst (every 2s)
                let mut cur_cpu = 0.0f32;
                let mut cur_mem_pct = 0.0f32;
                let mut cur_dl_mbs = 0.0f32;
                if tick % 2 == 0 {
                    sys.refresh_cpu_usage();
                    sys.refresh_memory();
                    cur_cpu = sys.global_cpu_usage();
                    let used = sys.used_memory() as f32;
                    let total = (sys.total_memory() as f32).max(1.0);
                    cur_mem_pct = (used / total) * 100.0;

                    nets.refresh();
                    let rx_bytes: u64 = nets.iter().map(|(_, d)| d.received()).sum();
                    cur_dl_mbs = (rx_bytes as f32) / (1024.0 * 1024.0 * 2.0);
                    if cur_dl_mbs >= 8.0 {
                        dl_burst_ticks = dl_burst_ticks.saturating_add(1);
                        if dl_burst_ticks == 2 && can_fire("net_burst", 60) {
                            on_update(PulseUpdate::Alert(PulseAlert {
                                severity: PulseSeverity::Info,
                                badge: "NET".into(),
                                title: format!("Downloading {:.1} MB/s", cur_dl_mbs),
                                detail: "High-speed transfer active".into(),
                                action_label: Some("Inspect".into()),
                                action: Some(PulseAction::OpenHealth),
                                duration_ms: 3600,
                                also_notify: false,
                            }));
                        }
                    } else {
                        dl_burst_ticks = 0;
                    }

                    // Sustained CPU >= 85% for 6 seconds (3 ticks)
                    if cur_cpu >= 85.0 {
                        high_cpu_ticks = high_cpu_ticks.saturating_add(1);
                    } else {
                        high_cpu_ticks = 0;
                    }

                    // Inspect process table only when needed (every 6s for Chrome/RAM, or immediately on sustained CPU spike)
                    if high_cpu_ticks == 3 || cur_mem_pct >= 85.0 || tick % 6 == 0 {
                        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
                        let cores = (sys.cpus().len() as f32).max(1.0);
                        let mut chrome_mb = 0.0f32;
                        let mut chrome_procs = 0u32;
                        let mut top_cpu_app = String::new();
                        let mut top_cpu_val = 0.0f32;
                        let mut by_mem: HashMap<String, f32> = HashMap::new();

                        for p in sys.processes().values() {
                            let raw = p.name().to_string_lossy();
                            let name = raw.strip_suffix(".exe").unwrap_or(&raw).to_string();
                            let mb = p.memory() as f32 / (1024.0 * 1024.0);
                            let cp = p.cpu_usage() / cores;
                            if name.eq_ignore_ascii_case("chrome") {
                                chrome_mb += mb;
                                chrome_procs += 1;
                            }
                            if cp > top_cpu_val && !name.eq_ignore_ascii_case("System Idle Process") {
                                top_cpu_val = cp;
                                top_cpu_app = name.clone();
                            }
                            *by_mem.entry(name).or_insert(0.0) += mb;
                        }

                        // Chrome RAM & tab surge detection
                        let chrome_gb = (chrome_mb / 1024.0).floor() as u32;
                        if last_browser_mb > 100.0 && chrome_mb > 1500.0 {
                            let jumped_half_gb = chrome_mb - last_browser_mb >= 500.0;
                            let crossed_gb = chrome_gb >= 3 && chrome_gb > last_browser_gb;
                            if (crossed_gb || jumped_half_gb) && can_fire("chrome_surge", 75) {
                                on_update(PulseUpdate::Alert(PulseAlert {
                                    severity: PulseSeverity::Warn,
                                    badge: "CHROME".into(),
                                    title: format!("Chrome hit {}", fmt_mb_gb(chrome_mb)),
                                    detail: format!("{} browser processes active", chrome_procs),
                                    action_label: Some("Health".into()),
                                    action: Some(PulseAction::OpenHealth),
                                    duration_ms: 4800,
                                    also_notify: false,
                                }));
                            }
                        }
                        if chrome_mb > 100.0 {
                            last_browser_mb = chrome_mb;
                            last_browser_gb = chrome_gb;
                        }

                        if high_cpu_ticks == 3 && can_fire("cpu_spike", 90) {
                            let culprit = if top_cpu_app.is_empty() { "System".into() } else { top_cpu_app };
                            on_update(PulseUpdate::Alert(PulseAlert {
                                severity: PulseSeverity::Critical,
                                badge: "CPU".into(),
                                title: format!("CPU {:.0}% · {}", cur_cpu, culprit),
                                detail: "Sustained high CPU load".into(),
                                action_label: Some("End".into()),
                                action: Some(PulseAction::EndApp(culprit)),
                                duration_ms: 5600,
                                also_notify: false,
                            }));
                        }

                        let ram_tier = if cur_mem_pct >= 92.0 {
                            2
                        } else if cur_mem_pct >= 85.0 {
                            1
                        } else {
                            0
                        };
                        if ram_tier > high_ram_tier && can_fire("ram_high", 120) {
                            let (top_m_app, top_m_mb) = by_mem
                                .into_iter()
                                .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                                .unwrap_or_else(|| ("Apps".into(), 0.0));
                            on_update(PulseUpdate::Alert(PulseAlert {
                                severity: if ram_tier == 2 { PulseSeverity::Critical } else { PulseSeverity::Warn },
                                badge: "RAM".into(),
                                title: format!("Memory {:.0}% · {}", cur_mem_pct, top_m_app),
                                detail: format!("{} using {}", top_m_app, fmt_mb_gb(top_m_mb)),
                                action_label: Some("Health".into()),
                                action: Some(PulseAction::OpenHealth),
                                duration_ms: 5200,
                                also_notify: false,
                            }));
                        }
                        high_ram_tier = ram_tier;
                    }
                }

                // 6. Download Finished Watcher (~/Downloads, every 3s)
                if tick % 3 == 0 {
                    if let Ok(rd) = std::fs::read_dir(&downloads_dir) {
                        for e in rd.flatten() {
                            let Ok(fname) = e.file_name().into_string() else {
                                continue;
                            };
                            let low = fname.to_lowercase();
                            if low.ends_with(".crdownload") || low.ends_with(".tmp") || low.ends_with(".part") {
                                continue;
                            }
                            if known_downloads.insert(fname.clone()) {
                                if let Ok(meta) = e.metadata() {
                                    if meta.is_file() && meta.len() >= 1024 * 1024 && can_fire("dl_done", 8) {
                                        let mb = meta.len() as f32 / (1024.0 * 1024.0);
                                        on_update(PulseUpdate::Alert(PulseAlert {
                                            severity: PulseSeverity::Good,
                                            badge: "DOWNLOAD".into(),
                                            title: format!("Download ready · {}", fmt_mb_gb(mb)),
                                            detail: fname,
                                            action_label: Some("Reveal".into()),
                                            action: Some(PulseAction::RevealFile(
                                                e.path().to_string_lossy().to_string(),
                                            )),
                                            duration_ms: 7000,
                                            also_notify: false,
                                        }));
                                    }
                                }
                            }
                        }
                    }
                }

                // 7. AI Quota Milestones & Fresh Window Reset (every 12s)
                if tick % 12 == 0 {
                    if let Some(q) = read_agy_5h_quota(&home) {
                        if let Some(prev) = last_quota_pct {
                            if prev >= 20.0 && q <= 5.0 && can_fire("quota_reset", 300) {
                                on_update(PulseUpdate::Alert(PulseAlert {
                                    severity: PulseSeverity::Good,
                                    badge: "QUOTA".into(),
                                    title: "AI Quota Reset!".into(),
                                    detail: "Fresh 5-hour Antigravity window ready".into(),
                                    action_label: Some("Limits".into()),
                                    action: Some(PulseAction::OpenLimits),
                                    duration_ms: 5000,
                                    also_notify: false,
                                }));
                            } else if prev < 90.0 && q >= 90.0 && can_fire("quota_90", 600) {
                                on_update(PulseUpdate::Alert(PulseAlert {
                                    severity: PulseSeverity::Critical,
                                    badge: "QUOTA".into(),
                                    title: format!("AI Quota {:.0}% Used", q),
                                    detail: "Antigravity 5h window nearly full".into(),
                                    action_label: Some("Limits".into()),
                                    action: Some(PulseAction::OpenLimits),
                                    duration_ms: 5200,
                                    also_notify: false,
                                }));
                            } else if prev < 75.0 && q >= 75.0 && can_fire("quota_75", 600) {
                                on_update(PulseUpdate::Alert(PulseAlert {
                                    severity: PulseSeverity::Warn,
                                    badge: "QUOTA".into(),
                                    title: format!("AI Quota {:.0}% Used", q),
                                    detail: "Antigravity 5h window crossed 75%".into(),
                                    action_label: Some("Limits".into()),
                                    action: Some(PulseAction::OpenLimits),
                                    duration_ms: 4600,
                                    also_notify: false,
                                }));
                            }
                        }
                        last_quota_pct = Some(q);
                    }
                }

                // 8. Bluetooth Connect & Low BT Battery (<20%) (every 20s)
                if tick % 20 == 5 {
                    let bts = system::query_bluetooth_batteries();
                    let mut next_map = HashMap::new();
                    for b in bts {
                        if !last_bt_devs.is_empty() && !last_bt_devs.contains_key(&b.name) && can_fire("bt_conn", 10) {
                            on_update(PulseUpdate::Alert(PulseAlert {
                                severity: PulseSeverity::Good,
                                badge: "BT".into(),
                                title: format!("{} Connected", b.name),
                                detail: format!("Battery at {}%", b.battery),
                                action_label: None,
                                action: None,
                                duration_ms: 4200,
                                also_notify: false,
                            }));
                        } else if b.battery <= 20
                            && last_bt_devs.get(&b.name).copied().unwrap_or(100) > 20
                            && can_fire("bt_low", 600)
                        {
                            on_update(PulseUpdate::Alert(PulseAlert {
                                severity: PulseSeverity::Warn,
                                badge: "BT".into(),
                                title: format!("{} Low · {}%", b.name, b.battery),
                                detail: "Bluetooth accessory needs charging".into(),
                                action_label: None,
                                action: None,
                                duration_ms: 4800,
                                also_notify: false,
                            }));
                        }
                        next_map.insert(b.name, b.battery);
                    }
                    last_bt_devs = next_map;
                }

                // 9. Update Ambient Breathing Slim-Line Mood
                let mood = if cur_cpu >= 85.0
                    || cur_wifi_sig < 20
                    || (last_bat.has_battery && !last_bat.charging && last_bat.percent <= 10)
                {
                    AmbientMood::Critical
                } else if cur_mem_pct >= 85.0
                    || cur_wifi_sig < 50
                    || last_priv.mic_active
                    || (last_bat.has_battery && !last_bat.charging && last_bat.percent <= 20)
                {
                    AmbientMood::Warn
                } else if cur_dl_mbs >= 4.0 {
                    AmbientMood::Active
                } else if last_priv.cam_active {
                    AmbientMood::Good
                } else {
                    AmbientMood::Calm
                };
                if mood != last_mood {
                    last_mood = mood;
                    on_update(PulseUpdate::Mood(mood));
                }
            }
        })
        .ok();
}
