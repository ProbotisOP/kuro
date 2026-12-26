mod ai_usage;
mod audio;
mod brightness;
mod clipboard;
mod hooks;
mod lan_drop;
mod media;
mod notifications;
mod pulse;
mod radar;
mod system;
mod ui;
mod updater;
mod win32_window;
mod workspaces;

use ai_usage::AiUsageSnapshot;
use audio::{AppAudioSession, AudioDevice, VolumeState};
use clipboard::{ClipCaptureEvent, ClipItem, ClipboardStore};
use crossbeam_channel::{unbounded, Receiver, Sender};
use hooks::HookEvent;
use lan_drop::{DropReceivedEvent, LanDropHub, LanDropSnapshot};
use media::MediaSnapshot;
use notifications::{NotificationHub, NotificationItem, NotificationsSnapshot};
use pulse::{AmbientMood, PulseAction, PulseAlert, PulseSeverity, PulseUpdate};
use radar::{BehindBackReport, StorageRadarReport};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use system::{
    BatteryInfo, BluetoothBattery, DevServer, HealthReport, PrivacyStatus, SearchHit,
    SystemEngine, SystemVitals, WifiInfo,
};
use ui::d2d::D2dRenderer;
use ui::render::{render_frame, slider_kind_for};
use ui::{
    current_local_clock_full, sample_wallpaper_accent, Action, BarPosition, FocusInput,
    HealthMode, IdleStyle, RectF, ScreenshotPill, ShellMode, SliderKind, SubView, SurfaceTheme,
    Tab, UiState, UserPrefs, CANVAS_H, CANVAS_W,
};
use updater::{ReleaseInfo, UpdateState};
use win32_window::WindowController;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
    POINT, RECT, WAIT_ABANDONED, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, K32EmptyWorkingSet, PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW,
    ReleaseMutex, TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE,
    VK_RETURN, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, Shell_NotifyIconW, HDROP, NIF_ICON, NIF_MESSAGE,
    NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, FindWindowExW, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowRect,
    GetWindowThreadProcessId, KillTimer, LoadCursorW, LoadIconW, LoadImageW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
    TrackPopupMenu, TranslateMessage, CS_HREDRAW, CS_VREDRAW, HICON, HWND_TOPMOST, IDC_ARROW,
    IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, MF_SEPARATOR, MF_STRING, MSG, SM_CXICON,
    SM_CXSMICON, SWP_NOACTIVATE, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP,
    WM_CHAR, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DEVICECHANGE, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_DROPFILES, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use workspaces::{WorkspacePreset, WorkspaceStore};

const WM_APP_WAKE: u32 = WM_APP + 1;
const WM_APP_TRAY: u32 = WM_APP + 2;
const WM_APP_SHOW_PANEL: u32 = WM_APP + 3;
const KURO_WINDOW_CLASS: &str = "KuroNativeNotchClass";
const SINGLE_INSTANCE_MUTEX: &str = "Local\\KuroDynamicNotchSingleInstance";
const TIMER_ANIM: usize = 1;
const TIMER_CLOCK: usize = 2;

const MENU_TOGGLE: usize = 1001;
const MENU_THEME_OBS: usize = 1002;
const MENU_THEME_GLASS: usize = 1003;
const MENU_THEME_LIGHT: usize = 1004;
const MENU_STYLE_SLIM: usize = 1005;
const MENU_STYLE_NOTCH: usize = 1006;
const MENU_STYLE_ISLAND: usize = 1007;
const MENU_POS_CENTER: usize = 1008;
const MENU_POS_RIGHT: usize = 1009;
const MENU_POS_LEFT: usize = 1010;
const MENU_TOGGLE_HOVER: usize = 1011;
const MENU_TOGGLE_RETRACT: usize = 1012;
const MENU_TOGGLE_PULSES: usize = 1013;
const MENU_TOGGLE_STARTUP: usize = 1014;
const MENU_TOGGLE_HIDE_MUSIC: usize = 1015;
const MENU_CHECK_UPDATES: usize = 1016;
const MENU_DOWNLOAD_UPDATE: usize = 1017;
const MENU_QUIT: usize = 1099;

static CURSOR_X: AtomicI32 = AtomicI32::new(-1000);
static CURSOR_Y: AtomicI32 = AtomicI32::new(-1000);
static CURSOR_LBTN: AtomicBool = AtomicBool::new(false);
static CURSOR_DIRTY: AtomicBool = AtomicBool::new(false);
static CURSOR_WAKE_PENDING: AtomicBool = AtomicBool::new(false);

enum BgMsg {
    Media(MediaSnapshot),
    Spectrum([f32; 8]),
    Fullscreen(bool),
    Privacy(PrivacyStatus),
    Volume(VolumeState, bool),
    Brightness(u8, bool),
    LanDrop(LanDropSnapshot),
    Notifs(NotificationsSnapshot, Option<NotificationItem>),
    Clips(Vec<ClipItem>, Option<ClipCaptureEvent>),
    Screenshot(String, u32, u32),
    WallpaperAccent([u8; 3]),
    Vitals(SystemVitals),
    Health(HealthReport),
    StorageRadar(StorageRadarReport),
    BehindBack(BehindBackReport),
    AiUsage(AiUsageSnapshot),
    Outputs(Vec<AudioDevice>),
    Inputs(Vec<AudioDevice>),
    AppSessions(Vec<AppAudioSession>),
    Battery(BatteryInfo),
    Wifi(WifiInfo),
    Bluetooth(Vec<BluetoothBattery>),
    Workspaces(Vec<WorkspacePreset>),
    Servers(Vec<DevServer>),
    SearchHits(Vec<SearchHit>),
    Pulse(PulseUpdate),
    UpdateResult {
        result: Result<Option<ReleaseInfo>, String>,
        manual: bool,
    },
    Feedback(String),
    ToggleDock,
    OpenClipboard,
    OpenQuick,
    OpenSearch,
    ForceCollapse,
    CursorFromHook { x: i32, y: i32, lbutton_down: bool },
}

struct Runtime {
    hwnd: HWND,
    dir: PathBuf,
    win: Arc<WindowController>,
    renderer: D2dRenderer,
    ui: UiState,
    bg_tx: Sender<BgMsg>,
    bg_rx: Receiver<BgMsg>,
    preferred_media_app: Arc<Mutex<Option<String>>>,
    clipboard: Arc<ClipboardStore>,
    lan_drop: Arc<LanDropHub>,
    notifs: Arc<NotificationHub>,
    workspaces: Arc<WorkspaceStore>,
    sys: Arc<SystemEngine>,
    pulses_enabled: Arc<AtomicBool>,
    last_dev_change: Instant,
    last_ram_trim: Instant,
    last_audio_default: String,
    clock_ticks: u32,
    anim_active: bool,
    anim_interval_ms: u32,
    last_frame: Instant,
    dirty: bool,
}

thread_local! {
    static RT: RefCell<Option<Runtime>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct SingleInstanceGuard(HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = ReleaseMutex(self.0);
                let _ = CloseHandle(self.0);
            }
        }
    }
}

fn process_exe_path(pid: u32) -> Option<String> {
    unsafe {
        let proc_h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc_h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(proc_h);
        if ok && len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

fn find_existing_kuro_windows() -> Vec<(HWND, u32)> {
    let cls = wide(KURO_WINDOW_CLASS);
    let my_pid = unsafe { GetCurrentProcessId() };
    let mut out = Vec::new();
    let mut prev = HWND::default();
    unsafe {
        for _ in 0..32 {
            let Ok(h) = FindWindowExW(HWND::default(), prev, PCWSTR(cls.as_ptr()), PCWSTR::null()) else {
                break;
            };
            if h.0.is_null() {
                break;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid != 0 && pid != my_pid {
                out.push((h, pid));
            }
            prev = h;
        }
    }
    out
}

/// Ensures strictly one Kuro instance runs:
/// - Re-launching the exact same executable wakes the existing panel and exits.
/// - Launching from a different path (e.g. a newly downloaded update) or when legacy duplicates exist
///   gracefully closes older instances before acquiring the named single-instance mutex.
fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    let cur_exe = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_lowercase());
    let existing = find_existing_kuro_windows();

    if existing.len() == 1 {
        let (h, pid) = existing[0];
        let same_exe = cur_exe
            .as_deref()
            .zip(process_exe_path(pid).map(|p| p.to_lowercase()))
            .map(|(a, b)| a == b)
            .unwrap_or(false);
        if same_exe {
            unsafe {
                let _ = PostMessageW(h, WM_APP_SHOW_PANEL, WPARAM(0), LPARAM(0));
            }
            return None;
        }
    }

    if !existing.is_empty() {
        let mut wait_handles: Vec<(u32, HANDLE)> = Vec::new();
        for (h, pid) in &existing {
            unsafe {
                let _ = PostMessageW(*h, WM_CLOSE, WPARAM(0), LPARAM(0));
                if let Ok(ph) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, *pid) {
                    wait_handles.push((*pid, ph));
                }
            }
        }
        let deadline = Instant::now() + Duration::from_millis(900);
        for (_, ph) in wait_handles {
            let rem = deadline.saturating_duration_since(Instant::now()).as_millis() as u32;
            unsafe {
                let wr = WaitForSingleObject(ph, rem.min(900));
                if wr != WAIT_OBJECT_0 {
                    let _ = TerminateProcess(ph, 0);
                    let _ = WaitForSingleObject(ph, 300);
                }
                let _ = CloseHandle(ph);
            }
        }
    }

    let name = wide(SINGLE_INSTANCE_MUTEX);
    unsafe {
        let Ok(h) = CreateMutexW(None, true, PCWSTR(name.as_ptr())) else {
            return None;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let wr = WaitForSingleObject(h, 1200);
            if wr != WAIT_OBJECT_0 && wr != WAIT_ABANDONED {
                if let Some((eh, _)) = find_existing_kuro_windows().first() {
                    let _ = PostMessageW(*eh, WM_APP_SHOW_PANEL, WPARAM(0), LPARAM(0));
                }
                let _ = CloseHandle(h);
                return None;
            }
        }
        Some(SingleInstanceGuard(h))
    }
}

fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("kuro")
}

fn self_working_set_mb() -> f32 {
    unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS::default();
        if GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
        .is_ok()
        {
            return pmc.WorkingSetSize as f32 / (1024.0 * 1024.0);
        }
    }
    18.0
}

fn send_bg(tx: &Sender<BgMsg>, hwnd_raw: isize, msg: BgMsg) {
    let _ = tx.send(msg);
    if hwnd_raw != 0 {
        unsafe {
            let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_APP_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

fn emit_drop_received(tx: &Sender<BgMsg>, hwnd_raw: isize, ev: DropReceivedEvent) {
    let alert = match ev {
        DropReceivedEvent::File {
            name,
            path,
            size_label,
        } => PulseAlert {
            severity: PulseSeverity::Good,
            badge: "DROP".into(),
            title: format!("Received: {}", name),
            detail: format!("{}  •  Saved to Downloads\\KuroDrop", size_label),
            action_label: Some("Reveal".into()),
            action: Some(PulseAction::RevealFile(path)),
            duration_ms: 7000,
            also_notify: true,
        },
        DropReceivedEvent::Text { preview } => PulseAlert {
            severity: PulseSeverity::Good,
            badge: "DROP".into(),
            title: "Text received from Phone".into(),
            detail: format!("Copied to clipboard: {}", preview),
            action_label: None,
            action: None,
            duration_ms: 5000,
            also_notify: true,
        },
    };
    send_bg(tx, hwnd_raw, BgMsg::Pulse(PulseUpdate::Alert(alert)));
}

impl Runtime {
    fn start_lan_drop_now(&mut self) {
        let tx_ch = self.bg_tx.clone();
        let tx_rx = self.bg_tx.clone();
        let h = self.hwnd.0 as isize;
        let hub_cb = Arc::clone(&self.lan_drop);
        self.ui.lan_drop = self.lan_drop.start(
            move || send_bg(&tx_ch, h, BgMsg::LanDrop(hub_cb.snapshot())),
            move |ev| emit_drop_received(&tx_rx, h, ev),
        );
    }
    fn sync_hit_rect(&self) {
        if self.ui.fullscreen_hidden
            && self.ui.prefs.auto_hide_fullscreen
            && self.ui.mode == ShellMode::Dormant
        {
            self.win.set_hit_rect(0, 0, 0, 0);
            return;
        }
        // Use target_dims so SetWindowRgn only fires once per state change (zero DWM clip stutter during spring animation!)
        let (tw, th, ty, _) = self.ui.target_dims();
        let tx = (CANVAS_W - tw) * 0.5;
        let pad_x = if self.ui.mode == ShellMode::Dormant { 0 } else { 14 };
        let pad_y = if self.ui.mode == ShellMode::Dormant { 0 } else { 12 };
        self.win.set_hit_rect(
            (tx as i32 - pad_x).max(0),
            (ty as i32).max(0),
            tw.round() as i32 + pad_x * 2,
            th.round() as i32 + pad_y,
        );
    }

    fn set_anim_rate(&mut self, interval_ms: u32) {
        if !self.anim_active || self.anim_interval_ms != interval_ms {
            self.anim_active = true;
            self.anim_interval_ms = interval_ms;
            self.last_frame = Instant::now();
            unsafe {
                let _ = SetTimer(self.hwnd, TIMER_ANIM, interval_ms, None);
            }
        }
    }

    fn ensure_anim(&mut self) {
        self.set_anim_rate(8);
    }

    fn trim_working_set_if_due(&mut self) {
        if self.ui.mode == ShellMode::Dormant
            && Instant::now().duration_since(self.last_ram_trim) >= Duration::from_secs(45)
        {
            self.last_ram_trim = Instant::now();
            self.renderer.trim_gpu();
            unsafe {
                let _ = K32EmptyWorkingSet(GetCurrentProcess());
            }
            self.ui.self_ram_mb = self_working_set_mb();
        }
    }

    fn stop_anim_if_idle(&mut self) {
        let now = Instant::now();
        let tuck_anim = self
            .ui
            .tuck_anim_start
            .map(|t| now.saturating_duration_since(t) < Duration::from_millis(750))
            .unwrap_or(false);
        let tab_moving = self.ui.tab_x_spring.is_moving()
            || self.ui.tab_w_spring.is_moving()
            || !self.ui.ripples.is_empty()
            || self.ui.tab_wipe > 0.005
            || self.ui.tab_slide_x.abs() > 0.25
            || self.ui.active_slider.is_some();
        let fast_anim = self.ui.media.is_playing
            || tuck_anim
            || tab_moving
            || self.ui.hover_since.is_some()
            || self.ui.leave_since.is_some()
            || self.ui.hud_until.map(|t| t > now).unwrap_or(false)
            || self.ui.toast_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
            || self.ui.clip_toast.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
            || self.ui.screenshot_pill.as_ref().map(|s| s.until > now).unwrap_or(false)
            || self.ui.pulse_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
            || self.ui.music_toast.map(|t| t > now).unwrap_or(false)
            || self.ui.feedback_msg.as_ref().map(|(_, t)| *t > now).unwrap_or(false);
        if fast_anim {
            self.set_anim_rate(8);
            return;
        }
        // Keep the tucked idle hairline, live Liquid Glass backdrop, or live Drop radar gently alive at 30fps
        if self.ui.is_tucked()
            || self.ui.prefs.theme.is_glass()
            || (self.ui.mode == ShellMode::Panel && self.ui.lan_drop.running)
        {
            self.set_anim_rate(33);
            return;
        }
        if self.anim_active {
            self.anim_active = false;
            self.anim_interval_ms = 0;
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_ANIM);
            }
        }
    }

    fn render_now(&mut self) {
        render_frame(&mut self.renderer, &mut self.ui);
        self.sync_hit_rect();
        self.dirty = false;
    }

    fn trigger_panel_data_load(&self) {
        let tx = self.bg_tx.clone();
        let h = self.hwnd.0 as isize;
        let clips = Arc::clone(&self.clipboard);
        let ws = Arc::clone(&self.workspaces);
        let sys = Arc::clone(&self.sys);
        let q = self.ui.clip_query.clone();
        std::thread::spawn(move || {
            send_bg(&tx, h, BgMsg::Battery(system::get_battery_info()));
            send_bg(&tx, h, BgMsg::Vitals(sys.sample_vitals()));
            send_bg(&tx, h, BgMsg::Clips(clips.list(&q), None));
            send_bg(&tx, h, BgMsg::Workspaces(ws.list()));
            send_bg(&tx, h, BgMsg::Volume(audio::get_master_volume(), false));
        });
    }

    fn trigger_tab_data(&self, tab: Tab) {
        let tx = self.bg_tx.clone();
        let h = self.hwnd.0 as isize;
        match tab {
            Tab::Limits => {
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::AiUsage(ai_usage::scan_all_ai_usage()));
                });
            }
            Tab::Health => match self.ui.health_mode {
                HealthMode::Vitals => {
                    let sys = Arc::clone(&self.sys);
                    std::thread::spawn(move || {
                        send_bg(&tx, h, BgMsg::Vitals(sys.sample_vitals()));
                        send_bg(&tx, h, BgMsg::Health(sys.explain_health()));
                    });
                }
                HealthMode::Storage => {
                    std::thread::spawn(move || {
                        send_bg(&tx, h, BgMsg::StorageRadar(radar::scan_storage_radar()));
                    });
                }
                HealthMode::BehindBack => {
                    let caf = self.ui.caffeine.mode.clone();
                    std::thread::spawn(move || {
                        send_bg(&tx, h, BgMsg::BehindBack(radar::scan_behind_my_back(&caf)));
                    });
                }
            },
            Tab::Clipboard => {
                let clips = Arc::clone(&self.clipboard);
                let q = self.ui.clip_query.clone();
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::Clips(clips.list(&q), None));
                });
            }
            Tab::Workspaces => {
                let ws = Arc::clone(&self.workspaces);
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::Workspaces(ws.list()));
                    send_bg(&tx, h, BgMsg::Servers(system::list_dev_servers()));
                });
            }
            _ => {}
        }
    }

    fn trigger_sub_data(&self, sub: SubView) {
        let tx = self.bg_tx.clone();
        let h = self.hwnd.0 as isize;
        match sub {
            SubView::Quick => {
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::Battery(system::get_battery_info()));
                    send_bg(&tx, h, BgMsg::Volume(audio::get_master_volume(), false));
                    send_bg(&tx, h, BgMsg::Brightness(brightness::get_brightness(), false));
                    send_bg(&tx, h, BgMsg::Outputs(audio::list_output_devices()));
                    let info = pulse::query_wifi_native().unwrap_or_else(system::get_wifi_info);
                    send_bg(&tx, h, BgMsg::Wifi(info));
                    send_bg(&tx, h, BgMsg::Bluetooth(system::query_bluetooth_batteries()));
                });
            }
            SubView::Volume => {
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::Volume(audio::get_master_volume(), false));
                    send_bg(&tx, h, BgMsg::Brightness(brightness::get_brightness(), false));
                    send_bg(&tx, h, BgMsg::Outputs(audio::list_output_devices()));
                    send_bg(&tx, h, BgMsg::Inputs(audio::list_input_devices()));
                    send_bg(&tx, h, BgMsg::AppSessions(audio::list_app_audio_sessions()));
                });
            }
            SubView::Wifi => {
                std::thread::spawn(move || {
                    let info = pulse::query_wifi_native().unwrap_or_else(system::get_wifi_info);
                    send_bg(&tx, h, BgMsg::Wifi(info));
                });
            }
            SubView::Bluetooth => {
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::Bluetooth(system::query_bluetooth_batteries()));
                });
            }
            SubView::Search => {
                let q = self.ui.search_query.clone();
                let f = self.ui.search_filter.clone();
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::SearchHits(system::quick_search(&q, &f)));
                });
            }
            _ => {}
        }
    }

    fn set_mode(&mut self, mode: ShellMode) {
        if self.ui.mode == mode {
            return;
        }
        self.ui.touch_interaction();
        if mode == ShellMode::Panel {
            self.win.capture_foreground_if_other();
            self.trigger_panel_data_load();
            self.trigger_tab_data(self.ui.tab);
            if self.ui.sub != SubView::None {
                self.trigger_sub_data(self.ui.sub);
            }
        }
        if mode == ShellMode::Dormant {
            self.ui.focus = FocusInput::None;
            self.ui.sub = SubView::None;
            self.ui.scroll_y = 0.0;
            self.win.set_typing_focus(false);
            self.trim_working_set_if_due();
        }
        self.ui.mode = mode;
        self.ui.hover_since = None;
        self.ui.leave_since = None;
        self.dirty = true;
        self.ensure_anim();
    }

    fn apply_slider(&mut self, rect: RectF, kind: SliderKind, lx: f32) {
        let pct = (((lx - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0) * 100.0).round() as u8;
        match kind {
            SliderKind::MasterVolume => {
                self.ui.volume.level = pct;
                self.ui.volume.muted = false;
                let tx = self.bg_tx.clone();
                let h = self.hwnd.0 as isize;
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::Volume(audio::set_master_volume(pct), false));
                });
            }
            SliderKind::Brightness => {
                self.ui.brightness = brightness::set_brightness(pct);
            }
            SliderKind::MediaSeek => {
                if self.ui.media.duration_secs > 1.0 {
                    let target = (pct as f64 / 100.0) * self.ui.media.duration_secs;
                    self.ui.media.position_secs = target;
                    let pref = self.preferred_media_app.lock().ok().and_then(|g| g.clone());
                    std::thread::spawn(move || {
                        media::media_action(pref.as_deref(), "seek", Some(target));
                    });
                }
            }
            SliderKind::AppVolume(pid) => {
                for s in &mut self.ui.app_sessions {
                    if s.pid == pid {
                        s.level = pct;
                    }
                }
                let tx = self.bg_tx.clone();
                let h = self.hwnd.0 as isize;
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::AppSessions(audio::set_app_session_volume(pid, pct)));
                });
            }
            SliderKind::GlassTint => {
                self.ui.prefs.glass_tint = (pct as f32 / 100.0).clamp(0.0, 1.0);
                self.ui.prefs.save(&self.dir);
            }
        }
        self.dirty = true;
    }

    fn handle_action(&mut self, action: Action) {
        let tx = self.bg_tx.clone();
        let h = self.hwnd.0 as isize;
        match action {
            Action::ExpandPanel => self.set_mode(ShellMode::Panel),
            Action::CollapseDormant => self.set_mode(ShellMode::Dormant),
            Action::SelectTab(tab) => {
                let prev_tab = self.ui.tab;
                let was_sub = self.ui.sub != SubView::None;
                self.ui.sub = SubView::None;
                self.ui.tab = tab;
                self.ui.clip_toast = None;
                self.ui.focus = FocusInput::None;
                self.ui.scroll_y = 0.0;
                self.win.set_typing_focus(false);
                if self.ui.mode == ShellMode::Panel && (prev_tab != tab || was_sub) {
                    let dir = if was_sub {
                        -1.0
                    } else if tab.index() >= prev_tab.index() {
                        1.0
                    } else {
                        -1.0
                    };
                    self.ui.trigger_tab_transition(dir);
                }
                if self.ui.mode != ShellMode::Panel {
                    self.set_mode(ShellMode::Panel);
                } else {
                    self.trigger_tab_data(tab);
                    self.ensure_anim();
                }
                self.dirty = true;
            }
            Action::SelectHomeSegment(seg) => {
                self.ui.home_seg = seg;
                self.dirty = true;
            }
            Action::SelectClipFilter(cf) => {
                self.ui.clip_filter = cf;
                self.ui.clip_selected = 0;
                self.ui.scroll_y = 0.0;
                self.dirty = true;
            }
            Action::SelectClipIndex(idx) => {
                self.ui.clip_selected = idx;
                self.dirty = true;
            }
            Action::ToggleSubView(sv) => {
                if self.ui.mode != ShellMode::Panel {
                    self.ui.sub = sv;
                    self.set_mode(ShellMode::Panel);
                    if sv == SubView::Search {
                        self.ui.focus = FocusInput::Search;
                        self.win.set_typing_focus(true);
                    }
                    self.trigger_sub_data(sv);
                    return;
                }
                if self.ui.sub == sv {
                    self.ui.sub = SubView::None;
                    self.ui.focus = FocusInput::None;
                    self.win.set_typing_focus(false);
                    self.ui.trigger_tab_transition(-1.0);
                } else {
                    self.ui.sub = sv;
                    self.ui.scroll_y = 0.0;
                    self.ui.trigger_tab_transition(1.0);
                    if sv == SubView::Search {
                        self.ui.focus = FocusInput::Search;
                        self.win.set_typing_focus(true);
                    } else {
                        self.ui.focus = FocusInput::None;
                        self.win.set_typing_focus(false);
                    }
                    self.trigger_sub_data(sv);
                }
                self.dirty = true;
            }
            Action::FocusInput(fi) => {
                self.ui.focus = fi;
                self.win.set_typing_focus(fi != FocusInput::None);
                self.dirty = true;
            }
            Action::MediaCmd(cmd) => {
                let pref = self.preferred_media_app.lock().ok().and_then(|g| g.clone());
                std::thread::spawn(move || {
                    media::media_action(pref.as_deref(), cmd, None);
                });
            }
            Action::MediaSeek(secs) => {
                let pref = self.preferred_media_app.lock().ok().and_then(|g| g.clone());
                std::thread::spawn(move || {
                    media::media_action(pref.as_deref(), "seek", Some(secs));
                });
            }
            Action::SelectMediaApp(app_id) => {
                if let Ok(mut g) = self.preferred_media_app.lock() {
                    *g = app_id;
                }
            }
            Action::SetTimer(secs) => {
                self.ui.timer_total_secs = secs;
                self.ui.timer_end = Some(Instant::now() + Duration::from_secs(secs));
                self.ui.set_feedback(format!("Timer set for {}m", secs / 60));
                self.ensure_anim();
            }
            Action::StopTimer => {
                self.ui.timer_end = None;
                self.ui.timer_total_secs = 0;
            }
            Action::ToggleLanDrop => {
                if self.lan_drop.is_running() {
                    self.lan_drop.stop();
                    self.ui.lan_drop = self.lan_drop.snapshot();
                    self.ui.set_feedback("LAN Drop stopped");
                } else {
                    self.start_lan_drop_now();
                    self.ui.set_feedback("LAN Drop live on Wi-Fi");
                }
            }
            Action::PickDropFiles => {
                let hub = Arc::clone(&self.lan_drop);
                let tx_c = tx.clone();
                std::thread::spawn(move || {
                    let paths = lan_drop::pick_files_native();
                    if !paths.is_empty() {
                        let added = hub.add_files(paths);
                        if added > 0 {
                            if !hub.is_running() {
                                let hub_cb = Arc::clone(&hub);
                                let tx_ch = tx_c.clone();
                                let tx_rx = tx_c.clone();
                                hub.start(
                                    move || send_bg(&tx_ch, h, BgMsg::LanDrop(hub_cb.snapshot())),
                                    move |ev| emit_drop_received(&tx_rx, h, ev),
                                );
                            }
                            send_bg(&tx_c, h, BgMsg::LanDrop(hub.snapshot()));
                            send_bg(&tx_c, h, BgMsg::Feedback(format!("Shared {} file(s) on LAN Drop", added)));
                        }
                    }
                });
            }
            Action::ShareClipboardDrop => {
                if let Some(first) = self.ui.clips.first().cloned() {
                    let p = PathBuf::from(first.content.trim().trim_matches('"'));
                    let ok = if p.is_file() {
                        self.lan_drop.add_files(vec![p]) > 0
                    } else {
                        self.lan_drop.add_text(first.content)
                    };
                    if ok {
                        if !self.lan_drop.is_running() {
                            self.start_lan_drop_now();
                        } else {
                            self.ui.lan_drop = self.lan_drop.snapshot();
                        }
                        self.ui.set_feedback("Clipboard shared to LAN Drop");
                    } else {
                        self.ui.set_feedback("Clipboard is empty");
                    }
                } else {
                    self.ui.set_feedback("No clipboard item yet");
                }
            }
            Action::RemoveDropItem(id) => {
                self.lan_drop.remove_item(&id);
                self.ui.lan_drop = self.lan_drop.snapshot();
            }
            Action::ClearDropItems => {
                self.lan_drop.clear_items();
                self.ui.lan_drop = self.lan_drop.snapshot();
                self.ui.set_feedback("Cleared LAN Drop items");
            }
            Action::OpenDropFolder => {
                let dir = self.lan_drop.received_dir_str();
                std::thread::spawn(move || {
                    let _ = std::fs::create_dir_all(&dir);
                    system::open_target(&dir);
                });
            }
            Action::PushTestNotif => {
                let item = self.notifs.push(
                    "Auth".into(),
                    "Login verification code".into(),
                    "Your one-time code is 482910 — https://kuro.local/login".into(),
                );
                self.ui.notifs = self.notifs.snapshot();
                self.ui.toast_banner = Some((item, Instant::now() + Duration::from_secs(6)));
                self.ensure_anim();
            }
            Action::ShareFileDrop(path) => {
                let p = PathBuf::from(path);
                if p.is_file() && self.lan_drop.add_files(vec![p]) > 0 {
                    if !self.lan_drop.is_running() {
                        self.start_lan_drop_now();
                    } else {
                        self.ui.lan_drop = self.lan_drop.snapshot();
                    }
                    self.ui.screenshot_pill = None;
                    self.ui.screenshot_expanded = false;
                    self.ui.sub = SubView::None;
                    self.ui.tab = Tab::Drop;
                    self.set_mode(ShellMode::Panel);
                    self.ui.set_feedback("Shared to LAN Drop");
                }
            }
            Action::CopyText(txt) => {
                clipboard::write_clipboard_text(&txt);
                self.ui.set_feedback("Copied to clipboard");
                self.ensure_anim();
            }
            Action::CopyImageFile(path) => {
                if clipboard::write_clipboard_image_file(&path) {
                    self.ui.set_feedback("Image copied");
                } else {
                    self.ui.set_feedback("Could not copy image");
                }
                self.ensure_anim();
            }
            Action::DismissScreenshot => {
                self.ui.screenshot_pill = None;
                self.ui.screenshot_expanded = false;
            }
            Action::TakeScreenshot => {
                self.set_mode(ShellMode::Dormant);
                std::thread::spawn(|| {
                    system::open_target("ms-screenclip:");
                });
            }
            Action::LockWorkstation => {
                self.set_mode(ShellMode::Dormant);
                std::thread::spawn(|| {
                    let _ = system::run_shell_command("rundll32.exe user32.dll,LockWorkStation");
                });
            }
            Action::OpenExternal(target) => {
                std::thread::spawn(move || system::open_target(&target));
                self.set_mode(ShellMode::Dormant);
            }
            Action::RevealInExplorer(path) => {
                std::thread::spawn(move || radar::reveal_in_explorer(&path));
            }
            Action::ToggleNotifExpand(id) => {
                if self.ui.expanded_notif_id.as_deref() == Some(id.as_str()) {
                    self.ui.expanded_notif_id = None;
                } else {
                    self.ui.expanded_notif_id = Some(id);
                }
            }
            Action::OpenToastNotif(id) => {
                self.ui.toast_banner = None;
                self.ui.sub = SubView::None;
                self.ui.tab = Tab::Home;
                self.ui.expanded_notif_id = Some(id);
                self.set_mode(ShellMode::Panel);
            }
            Action::SnoozeNotif { id, mins } => {
                let found = self.notifs.snapshot().items.into_iter().find(|n| n.id == id);
                self.notifs.dismiss(&id);
                self.ui.notifs = self.notifs.snapshot();
                self.ui.set_feedback(format!("Snoozed {}m", mins));
                if let Some(item) = found {
                    let hub = Arc::clone(&self.notifs);
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(mins.clamp(1, 120) * 60));
                        let reborn = hub.push(item.app, format!("Snoozed: {}", item.title), item.body);
                        send_bg(&tx, h, BgMsg::Notifs(hub.snapshot(), Some(reborn)));
                    });
                }
            }
            Action::DismissNotif(id) => {
                self.notifs.dismiss(&id);
                self.ui.notifs = self.notifs.snapshot();
                if self.ui.toast_banner.as_ref().map(|(i, _)| i.id == id).unwrap_or(false) {
                    self.ui.toast_banner = None;
                }
            }
            Action::ClearNotifs => {
                self.notifs.clear_all();
                self.ui.notifs = self.notifs.snapshot();
                self.ui.toast_banner = None;
            }
            Action::RefreshAiUsage => {
                self.ui.set_feedback("Refreshing limits...");
                self.trigger_tab_data(Tab::Limits);
            }
            Action::SelectHealthMode(hm) => {
                self.ui.health_mode = hm;
                self.ui.scroll_y = 0.0;
                match hm {
                    HealthMode::Storage => {
                        if self.ui.storage_radar.is_none() {
                            self.ui.storage_scanning = true;
                            self.trigger_tab_data(Tab::Health);
                        }
                    }
                    HealthMode::BehindBack => {
                        if self.ui.behind_back.is_none() {
                            self.ui.behind_scanning = true;
                            self.trigger_tab_data(Tab::Health);
                        }
                    }
                    HealthMode::Vitals => self.trigger_tab_data(Tab::Health),
                }
            }
            Action::RefreshHealth => self.trigger_tab_data(Tab::Health),
            Action::RefreshStorageRadar => {
                self.ui.storage_scanning = true;
                self.ui.set_feedback("Scanning storage...");
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::StorageRadar(radar::scan_storage_radar()));
                });
            }
            Action::RefreshBehindBack => {
                self.ui.behind_scanning = true;
                self.ui.set_feedback("Scanning background activity...");
                let caf = self.ui.caffeine.mode.clone();
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::BehindBack(radar::scan_behind_my_back(&caf)));
                });
            }
            Action::ApplySmartLayout(layout) => {
                let l = layout.to_string();
                std::thread::spawn(move || {
                    let msg = workspaces::apply_smart_layout(&l);
                    send_bg(&tx, h, BgMsg::Feedback(msg));
                });
            }
            Action::EndAppProcess(name) => {
                let sys = Arc::clone(&self.sys);
                self.ui.set_feedback(format!("Ending {}...", name));
                std::thread::spawn(move || {
                    system::kill_process_name(&name);
                    std::thread::sleep(Duration::from_millis(220));
                    send_bg(&tx, h, BgMsg::Health(sys.explain_health()));
                });
            }
            Action::ToggleMic => {
                self.ui.mic = audio::toggle_mic_mute();
            }
            Action::SetCaffeine(mode) => {
                self.ui.caffeine = self.sys.set_caffeine(&mode);
                self.ui.set_feedback(format!("Keep Awake: {}", mode));
            }
            Action::PasteClip { content, kind, plain } => {
                let ok = if kind == "image" {
                    let p = content.rsplit_once('|').map(|(a, _)| a).unwrap_or(&content);
                    clipboard::write_clipboard_image_file(p)
                } else {
                    let t = if plain { content.replace('\r', "") } else { content };
                    clipboard::write_clipboard_text(&t)
                };
                if ok {
                    self.set_mode(ShellMode::Dormant);
                    self.win.restore_previous_foreground();
                    std::thread::spawn(clipboard::send_ctrl_v);
                }
            }
            Action::TogglePinClip(id) => {
                self.clipboard.toggle_pin(id);
                self.ui.clips = self.clipboard.list(&self.ui.clip_query);
            }
            Action::DeleteClip(id) => {
                self.clipboard.delete(id);
                self.ui.clips = self.clipboard.list(&self.ui.clip_query);
            }
            Action::ClearUnpinnedClips => {
                self.clipboard.clear_unpinned();
                self.ui.clips = self.clipboard.list(&self.ui.clip_query);
            }
            Action::SaveWorkspace => {
                let name = if self.ui.ws_name_input.trim().is_empty() {
                    format!("Workspace {}", self.ui.workspaces.len() + 1)
                } else {
                    self.ui.ws_name_input.trim().to_string()
                };
                self.ui.ws_name_input.clear();
                self.ui.focus = FocusInput::None;
                self.win.set_typing_focus(false);
                self.ui.workspaces = self.workspaces.capture_current(&name);
                self.ui.set_feedback(format!("Saved '{}'", name));
            }
            Action::RestoreWorkspace(id) => {
                let ws = Arc::clone(&self.workspaces);
                std::thread::spawn(move || {
                    let msg = ws.restore(&id).unwrap_or_else(|e| e);
                    send_bg(&tx, h, BgMsg::Feedback(msg));
                });
            }
            Action::DeleteWorkspace(id) => {
                self.ui.workspaces = self.workspaces.delete(&id);
            }
            Action::KillDevServer(pid) => {
                std::thread::spawn(move || {
                    system::kill_process_pid(pid);
                    std::thread::sleep(Duration::from_millis(120));
                    send_bg(&tx, h, BgMsg::Servers(system::list_dev_servers()));
                });
            }
            Action::RunSavedCmd(cmd) => {
                std::thread::spawn(move || {
                    let msg = system::run_shell_command(&cmd).unwrap_or_else(|e| e);
                    send_bg(&tx, h, BgMsg::Feedback(msg));
                });
            }
            Action::RefreshServers => {
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::Servers(system::list_dev_servers()));
                });
            }
            Action::SetVolume(v) => {
                self.ui.volume = audio::set_master_volume(v);
            }
            Action::ToggleMute => {
                self.ui.volume = audio::toggle_master_mute();
            }
            Action::SetBrightness(v) => {
                self.ui.brightness = brightness::set_brightness(v);
            }
            Action::SetAudioOutput(id) => {
                std::thread::spawn(move || {
                    audio::set_default_output_device(&id);
                    send_bg(&tx, h, BgMsg::Outputs(audio::list_output_devices()));
                });
            }
            Action::SetAudioInput(id) => {
                std::thread::spawn(move || {
                    audio::set_default_output_device(&id);
                    send_bg(&tx, h, BgMsg::Inputs(audio::list_input_devices()));
                });
            }
            Action::SetAppVolume { pid, level } => {
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::AppSessions(audio::set_app_session_volume(pid, level)));
                });
            }
            Action::SwitchDisplay(mode) => {
                let m = mode.to_string();
                self.ui.set_feedback(format!("Display: {}", mode));
                std::thread::spawn(move || {
                    system::set_display_mode(&m);
                });
            }
            Action::DisconnectWifi => {
                std::thread::spawn(move || {
                    send_bg(&tx, h, BgMsg::Wifi(system::disconnect_wifi()));
                });
            }
            Action::SetTheme(theme) => {
                self.ui.prefs.theme = theme;
                self.ui.prefs.save(&self.dir);
                if theme.is_glass() {
                    self.renderer.set_capture_excluded(true);
                    let _ = self.renderer.poll_live_backdrop();
                    self.ensure_anim();
                } else {
                    self.renderer.release_live_backdrop();
                    self.renderer.set_capture_excluded(false);
                }
            }
            Action::ToggleDarkLight => {
                let next = if self.ui.prefs.theme == SurfaceTheme::Light {
                    SurfaceTheme::Glass
                } else {
                    SurfaceTheme::Light
                };
                self.handle_action(Action::SetTheme(next));
                return;
            }
            Action::SetAccentOverride(opt) => {
                self.ui.prefs.manual_accent = opt;
                self.ui.prefs.save(&self.dir);
                if opt.is_none() {
                    let tx_w = self.bg_tx.clone();
                    let h_w = self.hwnd.0 as isize;
                    std::thread::spawn(move || {
                        send_bg(&tx_w, h_w, BgMsg::WallpaperAccent(sample_wallpaper_accent()));
                    });
                }
            }
            Action::SetMotionStyle(ms) => {
                self.ui.prefs.motion_style = ms;
                self.ui.prefs.save(&self.dir);
            }
            Action::SetMotionSpeed(ms) => {
                self.ui.prefs.motion_speed = ms;
                self.ui.prefs.save(&self.dir);
            }
            Action::SetGlassTint(pct) => {
                self.ui.prefs.glass_tint = (pct as f32 / 100.0).clamp(0.0, 1.0);
                self.ui.prefs.save(&self.dir);
            }
            Action::SetIdleStyle(style) => {
                self.ui.prefs.idle_style = style;
                self.ui.prefs.save(&self.dir);
                self.ensure_anim();
            }
            Action::SetPosition(pos) => {
                self.ui.prefs.position = pos;
                self.ui.prefs.save(&self.dir);
                self.win.set_align(match pos {
                    BarPosition::Center => 0,
                    BarPosition::Right => 1,
                    BarPosition::Left => 2,
                });
            }
            Action::ToggleHoverPeek => {
                self.ui.prefs.hover_to_peek = !self.ui.prefs.hover_to_peek;
                self.ui.prefs.save(&self.dir);
            }
            Action::ToggleAutoRetract => {
                self.ui.prefs.auto_retract_10s = !self.ui.prefs.auto_retract_10s;
                self.ui.touch_interaction();
                self.ui.prefs.save(&self.dir);
            }
            Action::ToggleLivePulses => {
                self.ui.prefs.live_pulses = !self.ui.prefs.live_pulses;
                self.pulses_enabled.store(self.ui.prefs.live_pulses, Ordering::Relaxed);
                self.ui.prefs.save(&self.dir);
            }
            Action::ToggleHideWhilePlaying => {
                self.ui.prefs.hide_while_playing = !self.ui.prefs.hide_while_playing;
                self.ui.prefs.save(&self.dir);
                if self.ui.prefs.hide_while_playing {
                    self.ui.last_interaction = Instant::now();
                } else if self.ui.media.is_playing {
                    self.ui.retracted = false;
                    self.ui.tuck_anim_start = None;
                }
                self.ui.set_feedback(if self.ui.prefs.hide_while_playing {
                    "Hide While Playing: ON"
                } else {
                    "Hide While Playing: OFF"
                });
            }
            Action::ToggleStartup => {
                let next = !self.ui.startup_enabled;
                self.ui.startup_enabled = system::set_startup_enabled(next);
                self.ui.set_feedback(if self.ui.startup_enabled {
                    "Run on Windows Startup: ON"
                } else {
                    "Run on Windows Startup: OFF"
                });
            }
            Action::DismissPulse => {
                self.ui.pulse_banner = None;
                self.ui.hover_since = None;
                self.ui.cursor_inside = false;
                if self.ui.prefs.auto_retract_10s && self.ui.mode == ShellMode::Dormant {
                    self.ui.retracted = true;
                    self.ui.tuck_anim_start = Some(Instant::now());
                }
            }
            Action::RunPulseAction(pa) => {
                self.ui.pulse_banner = None;
                self.ui.hover_since = None;
                match pa {
                    PulseAction::OpenHealth => {
                        self.ui.sub = SubView::None;
                        self.ui.tab = Tab::Health;
                        self.set_mode(ShellMode::Panel);
                    }
                    PulseAction::OpenLimits => {
                        self.ui.sub = SubView::None;
                        self.ui.tab = Tab::Limits;
                        self.set_mode(ShellMode::Panel);
                    }
                    PulseAction::OpenHome => {
                        self.ui.sub = SubView::None;
                        self.ui.tab = Tab::Home;
                        self.set_mode(ShellMode::Panel);
                    }
                    PulseAction::OpenWifi => {
                        self.ui.sub = SubView::Wifi;
                        self.set_mode(ShellMode::Panel);
                    }
                    PulseAction::MuteMic => {
                        self.ui.mic = audio::toggle_mic_mute();
                        self.ui.set_feedback(if self.ui.mic.muted { "Mic muted" } else { "Mic unmuted" });
                    }
                    PulseAction::EndApp(name) => {
                        self.handle_action(Action::EndAppProcess(name));
                    }
                    PulseAction::RevealFile(path) => {
                        self.ui.cursor_inside = false;
                        if self.ui.prefs.auto_retract_10s && self.ui.mode == ShellMode::Dormant {
                            self.ui.retracted = true;
                            self.ui.tuck_anim_start = Some(Instant::now());
                        }
                        std::thread::spawn(move || radar::reveal_in_explorer(&path));
                    }
                    PulseAction::OpenUrl(url) => {
                        self.ui.cursor_inside = false;
                        if self.ui.prefs.auto_retract_10s && self.ui.mode == ShellMode::Dormant {
                            self.ui.retracted = true;
                            self.ui.tuck_anim_start = Some(Instant::now());
                        }
                        std::thread::spawn(move || updater::open_github_url(&url));
                    }
                }
            }
            Action::CheckForUpdates => {
                if !matches!(self.ui.update_state, UpdateState::Checking) {
                    self.ui.update_state = UpdateState::Checking;
                    self.ui.set_feedback("Checking GitHub releases...");
                    self.ensure_anim();
                    let tx_u = self.bg_tx.clone();
                    let h_u = self.hwnd.0 as isize;
                    std::thread::spawn(move || {
                        let result = updater::check_github_release();
                        send_bg(&tx_u, h_u, BgMsg::UpdateResult { result, manual: true });
                    });
                }
            }
            Action::DownloadUpdate => {
                let url = match &self.ui.update_state {
                    UpdateState::Available(info) => info.download_url.clone(),
                    _ => updater::RELEASES_PAGE.to_string(),
                };
                self.ui.set_feedback("Opening GitHub download...");
                std::thread::spawn(move || updater::open_github_url(&url));
            }
            Action::ToggleAutoHideFs => {
                self.ui.prefs.auto_hide_fullscreen = !self.ui.prefs.auto_hide_fullscreen;
                self.ui.prefs.save(&self.dir);
            }
            Action::SetSearchFilter(f) => {
                self.ui.search_filter = f.into();
                self.trigger_sub_data(SubView::Search);
            }
            Action::QuitApp => {
                self.lan_drop.stop();
                unsafe {
                    PostQuitMessage(0);
                }
            }
        }
        self.dirty = true;
        self.ensure_anim();
    }

    fn on_text_changed(&mut self) {
        match self.ui.focus {
            FocusInput::Search => self.trigger_sub_data(SubView::Search),
            FocusInput::Clipboard => {
                self.ui.clips = self.clipboard.list(&self.ui.clip_query);
                self.ui.scroll_y = 0.0;
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn drain_bg(&mut self) {
        while let Ok(msg) = self.bg_rx.try_recv() {
            match msg {
                BgMsg::Media(m) => {
                    let was_playing = self.ui.media.is_playing;
                    let started_playing = m.is_playing && !was_playing;
                    let stopped_playing = !m.is_playing && was_playing;
                    let track_changed =
                        m.is_playing && !m.title.is_empty() && m.title != self.ui.media.title;
                    if !m.is_playing {
                        self.ui.music_toast = None;
                        if stopped_playing {
                            // Start fresh 10s idle timer after music pauses/stops
                            self.ui.last_interaction = Instant::now();
                        }
                    } else {
                        // Keep visible while music plays unless user enabled hide_while_playing
                        if !self.ui.prefs.hide_while_playing {
                            self.ui.retracted = false;
                            self.ui.tuck_anim_start = None;
                        }
                        if (started_playing || track_changed)
                            && self.ui.mode == ShellMode::Dormant
                            && self.ui.prefs.live_pulses
                        {
                            self.ui.music_toast =
                                Some(Instant::now() + Duration::from_millis(3800));
                            self.ensure_anim();
                        }
                    }
                    self.ui.media = m;
                    self.dirty = true;
                    if self.ui.media.is_playing {
                        self.ensure_anim();
                    }
                }
                BgMsg::Spectrum(s) => {
                    self.ui.spectrum = s;
                    self.dirty = true;
                }
                BgMsg::Fullscreen(fs) => {
                    self.ui.fullscreen_hidden = fs;
                    self.dirty = true;
                }
                BgMsg::Privacy(p) => {
                    self.ui.privacy = p;
                    self.dirty = true;
                }
                BgMsg::Volume(v, show_hud) => {
                    self.ui.volume = v;
                    if show_hud && self.ui.mode == ShellMode::Dormant {
                        self.ui.hud_label = "Vol".into();
                        self.ui.hud_value = if self.ui.volume.muted { 0 } else { self.ui.volume.level };
                        self.ui.hud_until = Some(Instant::now() + Duration::from_millis(1600));
                        self.ensure_anim();
                    }
                    self.dirty = true;
                }
                BgMsg::Brightness(b, show_hud) => {
                    self.ui.brightness = b;
                    if show_hud && self.ui.mode == ShellMode::Dormant {
                        self.ui.hud_label = "Bright".into();
                        self.ui.hud_value = b;
                        self.ui.hud_until = Some(Instant::now() + Duration::from_millis(1600));
                        self.ensure_anim();
                    }
                    self.dirty = true;
                }
                BgMsg::LanDrop(snap) => {
                    self.ui.lan_drop = snap;
                    self.dirty = true;
                    self.ensure_anim();
                }
                BgMsg::Notifs(n, toast) => {
                    self.ui.notifs = n;
                    if let Some(item) = toast {
                        self.ui.touch_interaction();
                        self.ui.toast_banner = Some((item, Instant::now() + Duration::from_secs(6)));
                        self.ensure_anim();
                    }
                    self.dirty = true;
                }
                BgMsg::Clips(c, cap) => {
                    self.ui.clips = c;
                    if let Some(ev) = cap {
                        self.ui.touch_interaction();
                        if !ev.is_screenshot {
                            self.ui.clip_toast = Some((ev, Instant::now() + Duration::from_millis(2400)));
                        }
                        self.ensure_anim();
                    }
                    self.dirty = true;
                }
                BgMsg::Screenshot(path, w, h) => {
                    self.ui.touch_interaction();
                    self.ui.clip_toast = None;
                    self.ui.screenshot_expanded = false;
                    self.ui.screenshot_pill = Some(ScreenshotPill {
                        path,
                        width: w,
                        height: h,
                        until: Instant::now() + Duration::from_secs(9),
                    });
                    self.dirty = true;
                    self.ensure_anim();
                }
                BgMsg::WallpaperAccent(rgb) => {
                    self.ui.wallpaper_rgb = rgb;
                    self.dirty = true;
                }
                BgMsg::Vitals(v) => {
                    self.ui.vitals = v;
                    self.ui.self_ram_mb = self_working_set_mb();
                    self.dirty = true;
                }
                BgMsg::Health(h) => {
                    self.ui.health = Some(h);
                    self.dirty = true;
                }
                BgMsg::StorageRadar(sr) => {
                    self.ui.storage_radar = Some(sr);
                    self.ui.storage_scanning = false;
                    self.dirty = true;
                }
                BgMsg::BehindBack(bb) => {
                    self.ui.behind_back = Some(bb);
                    self.ui.behind_scanning = false;
                    self.dirty = true;
                }
                BgMsg::AiUsage(u) => {
                    self.ui.ai_usage = Some(u);
                    self.dirty = true;
                }
                BgMsg::Outputs(o) => {
                    self.ui.outputs = o;
                    self.dirty = true;
                }
                BgMsg::Inputs(i) => {
                    self.ui.inputs = i;
                    self.dirty = true;
                }
                BgMsg::AppSessions(s) => {
                    self.ui.app_sessions = s;
                    self.dirty = true;
                }
                BgMsg::Battery(b) => {
                    self.ui.battery = b;
                    self.dirty = true;
                }
                BgMsg::Wifi(w) => {
                    self.ui.wifi = w;
                    self.dirty = true;
                }
                BgMsg::Bluetooth(b) => {
                    self.ui.bt_batteries = b;
                    self.dirty = true;
                }
                BgMsg::Workspaces(w) => {
                    self.ui.workspaces = w;
                    self.dirty = true;
                }
                BgMsg::Servers(s) => {
                    self.ui.servers = s;
                    self.dirty = true;
                }
                BgMsg::SearchHits(h) => {
                    self.ui.search_hits = h;
                    self.dirty = true;
                }
                BgMsg::Pulse(upd) => match upd {
                    PulseUpdate::Alert(alert) => {
                        if alert.also_notify {
                            let item = self.notifs.push(
                                alert.badge.clone(),
                                alert.title.clone(),
                                alert.detail.clone(),
                            );
                            self.ui.notifs = self.notifs.snapshot();
                            self.ui.expanded_notif_id = Some(item.id);
                        }
                        self.ui.touch_interaction();
                        self.ui.hover_since = None;
                        let dur = Duration::from_millis(alert.duration_ms.clamp(2200, 12000));
                        self.ui.pulse_banner = Some((alert, Instant::now() + dur));
                        self.dirty = true;
                        self.ensure_anim();
                    }
                    PulseUpdate::Mood(m) => {
                        self.ui.ambient_mood = m;
                        self.dirty = true;
                        if m != AmbientMood::Calm {
                            self.ensure_anim();
                        }
                    }
                    PulseUpdate::WifiLive(w) => {
                        self.ui.wifi = w;
                        self.dirty = true;
                    }
                    PulseUpdate::BatteryLive(b) => {
                        self.ui.battery = b;
                        self.dirty = true;
                    }
                },
                BgMsg::UpdateResult { result, manual } => {
                    match result {
                        Ok(Some(info)) => {
                            let should_alert = manual
                                || self.ui.update_notified_tag.as_deref() != Some(info.tag.as_str());
                            if should_alert {
                                self.ui.update_notified_tag = Some(info.tag.clone());
                                let detail = if info.notes.is_empty() {
                                    format!("New release on GitHub  •  {}", info.release_url)
                                } else {
                                    format!("{}  •  {}", info.notes, info.release_url)
                                };
                                let alert = PulseAlert {
                                    severity: PulseSeverity::Good,
                                    badge: "UPDATE".into(),
                                    title: format!("Kuro {} available", info.tag),
                                    detail,
                                    action_label: Some("Update".into()),
                                    action: Some(PulseAction::OpenUrl(info.download_url.clone())),
                                    duration_ms: 10000,
                                    also_notify: true,
                                };
                                let item = self.notifs.push(
                                    alert.badge.clone(),
                                    alert.title.clone(),
                                    alert.detail.clone(),
                                );
                                self.ui.notifs = self.notifs.snapshot();
                                self.ui.expanded_notif_id = Some(item.id);
                                self.ui.touch_interaction();
                                self.ui.hover_since = None;
                                self.ui.pulse_banner = Some((alert, Instant::now() + Duration::from_secs(10)));
                                self.ensure_anim();
                            }
                            if manual {
                                self.ui.set_feedback(format!("Update {} ready on GitHub", info.tag));
                            }
                            self.ui.update_state = UpdateState::Available(info);
                        }
                        Ok(None) => {
                            self.ui.update_state = UpdateState::UpToDate;
                            if manual {
                                self.ui.set_feedback(format!(
                                    "Kuro v{} is up to date",
                                    updater::CURRENT_VERSION
                                ));
                                self.ensure_anim();
                            }
                        }
                        Err(e) => {
                            if manual {
                                self.ui.update_state = UpdateState::Error(e.clone());
                                self.ui.set_feedback(format!("Update check failed: {}", e));
                                self.ensure_anim();
                            }
                        }
                    }
                    self.dirty = true;
                }
                BgMsg::Feedback(f) => {
                    self.ui.set_feedback(f);
                    self.dirty = true;
                    self.ensure_anim();
                }
                BgMsg::ToggleDock => {
                    if self.ui.mode == ShellMode::Panel {
                        self.set_mode(ShellMode::Dormant);
                    } else {
                        self.set_mode(ShellMode::Panel);
                    }
                }
                BgMsg::OpenClipboard => {
                    self.ui.sub = SubView::None;
                    self.ui.tab = Tab::Clipboard;
                    self.ui.clip_selected = 0;
                    self.ui.scroll_y = 0.0;
                    self.set_mode(ShellMode::Panel);
                    self.ui.focus = FocusInput::Clipboard;
                    self.win.set_typing_focus(true);
                    self.trigger_tab_data(Tab::Clipboard);
                }
                BgMsg::OpenQuick => {
                    if self.ui.mode == ShellMode::Panel && self.ui.sub == SubView::Quick {
                        self.set_mode(ShellMode::Dormant);
                    } else {
                        self.ui.sub = SubView::Quick;
                        self.set_mode(ShellMode::Panel);
                        self.trigger_sub_data(SubView::Quick);
                    }
                }
                BgMsg::OpenSearch => {
                    self.ui.sub = SubView::Search;
                    self.ui.search_selected = 0;
                    self.set_mode(ShellMode::Panel);
                    self.ui.focus = FocusInput::Search;
                    self.win.set_typing_focus(true);
                    self.trigger_sub_data(SubView::Search);
                }
                BgMsg::ForceCollapse => {
                    self.set_mode(ShellMode::Dormant);
                }
                BgMsg::CursorFromHook { .. } => {}
            }
        }
        // Coalesced zero-starvation cursor processing (reads latest atomic mouse coordinates once per wake)
        CURSOR_WAKE_PENDING.store(false, Ordering::Release);
        if CURSOR_DIRTY.swap(false, Ordering::AcqRel) {
            let x = CURSOR_X.load(Ordering::Relaxed);
            let y = CURSOR_Y.load(Ordering::Relaxed);
            let lbutton_down = CURSOR_LBTN.load(Ordering::Relaxed);
            self.process_cursor_screen(x, y, lbutton_down);
        }
    }

    fn process_cursor_screen(&mut self, x: i32, y: i32, lbutton_down: bool) {
        let mut wr = RECT::default();
        if unsafe { GetWindowRect(self.hwnd, &mut wr).is_ok() } {
            let scale = self.renderer.dpi_scale.max(0.5);
            let lx = (x - wr.left) as f32 / scale;
            let ly = (y - wr.top) as f32 / scale;
            self.ui.hover_x = lx;
            self.ui.hover_y = ly;
            let pill = self.ui.pill_rect();
            // Forgiving top-bezel hover zone when tucked so brushing the top hairline wakes effortlessly
            let hover_rect = if self.ui.is_tucked() {
                RectF::new(pill.x - 16.0, 0.0, pill.w + 32.0, 14.0)
            } else {
                pill
            };
            let inside = hover_rect.contains(lx, ly);
            // While a live actionable banner (Download Reveal, OTP toast, Clip toast, Pulse) is up,
            // do NOT auto-expand into Peek on hover — keep it rock-steady solely for its action button!
            let now = Instant::now();
            let has_shot = self.ui.screenshot_pill.as_ref().map(|s| s.until > now).unwrap_or(false);
            let banner_active = has_shot
                || self.ui.pulse_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
                || self.ui.toast_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
                || self.ui.clip_toast.as_ref().map(|(_, t)| *t > now).unwrap_or(false);
            if inside {
                self.ui.cursor_inside = true;
                self.ui.leave_since = None;
                if has_shot && self.ui.mode == ShellMode::Dormant {
                    if !self.ui.screenshot_expanded {
                        self.ui.screenshot_expanded = true;
                        self.dirty = true;
                        self.ensure_anim();
                    }
                    if let Some(sp) = self.ui.screenshot_pill.as_mut() {
                        sp.until = now + Duration::from_secs(7);
                    }
                }
                if self.ui.mode != ShellMode::Dormant {
                    self.ui.touch_interaction();
                }
                if self.ui.prefs.hover_to_peek
                    && self.ui.mode == ShellMode::Dormant
                    && !banner_active
                    && self.ui.hover_since.is_none()
                {
                    self.ui.hover_since = Some(now);
                    self.ensure_anim();
                }
            } else {
                if self.ui.screenshot_expanded {
                    self.ui.screenshot_expanded = false;
                    self.dirty = true;
                    self.ensure_anim();
                }
                if self.ui.cursor_inside {
                    self.ui.cursor_inside = false;
                    self.ui.hover_since = None;
                    if self.ui.mode != ShellMode::Dormant && self.ui.focus == FocusInput::None {
                        self.ui.leave_since = Some(Instant::now());
                        self.ensure_anim();
                    }
                }
                if lbutton_down && self.ui.mode != ShellMode::Dormant && self.ui.active_slider.is_none() {
                    self.set_mode(ShellMode::Dormant);
                }
            }
        }
    }

    fn tick_anim(&mut self) {
        if CURSOR_DIRTY.swap(false, Ordering::AcqRel) {
            let x = CURSOR_X.load(Ordering::Relaxed);
            let y = CURSOR_Y.load(Ordering::Relaxed);
            let lbutton_down = CURSOR_LBTN.load(Ordering::Relaxed);
            self.process_cursor_screen(x, y, lbutton_down);
        }
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.045);
        self.last_frame = now;

        // Snappy Zoom-style hover activation: 40ms dwell opens Peek instantaneously (suppressed on actionable banners)
        let banner_active = self.ui.pulse_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
            || self.ui.toast_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
            || self.ui.clip_toast.as_ref().map(|(_, t)| *t > now).unwrap_or(false);
        if banner_active {
            self.ui.hover_since = None;
        }
        if let Some(hs) = self.ui.hover_since {
            if self.ui.prefs.hover_to_peek
                && self.ui.mode == ShellMode::Dormant
                && !banner_active
                && now.duration_since(hs) >= Duration::from_millis(40)
            {
                self.ui.hover_since = None;
                self.set_mode(ShellMode::Peek);
            }
        }
        if let Some(ls) = self.ui.leave_since {
            let dwell = if self.ui.mode == ShellMode::Peek { 180 } else { 300 };
            if self.ui.focus == FocusInput::None
                && self.ui.active_slider.is_none()
                && now.duration_since(ls) >= Duration::from_millis(dwell)
            {
                self.ui.leave_since = None;
                self.set_mode(ShellMode::Dormant);
            }
        }

        // Auto-tuck into living slim line after 10 seconds idle (keeps music visible unless hide_while_playing is ON)
        if self.ui.prefs.auto_retract_10s
            && self.ui.mode == ShellMode::Dormant
            && !self.ui.retracted
            && (!self.ui.media.is_playing || self.ui.prefs.hide_while_playing)
            && !self.ui.cursor_inside
            && self.ui.toast_banner.is_none()
            && self.ui.clip_toast.is_none()
            && self.ui.pulse_banner.is_none()
            && self.ui.hud_until.is_none()
            && now.saturating_duration_since(self.ui.last_interaction) >= Duration::from_secs(10)
        {
            self.ui.retracted = true;
            self.ui.tuck_anim_start = Some(now);
            self.dirty = true;
        }
        if let Some(ts) = self.ui.tuck_anim_start {
            if now.saturating_duration_since(ts) >= Duration::from_millis(750) {
                self.ui.tuck_anim_start = None;
                self.dirty = true;
            }
        }

        // Expire HUD / toast / clip_toast / pulse_banner / timer
        if self.ui.hud_until.map(|t| t <= now).unwrap_or(false) {
            self.ui.hud_until = None;
            self.dirty = true;
        }
        if self.ui.toast_banner.as_ref().map(|(_, t)| *t <= now).unwrap_or(false) {
            self.ui.toast_banner = None;
            self.dirty = true;
        }
        if self.ui.clip_toast.as_ref().map(|(_, t)| *t <= now).unwrap_or(false) {
            self.ui.clip_toast = None;
            self.dirty = true;
        }
        if self.ui.screenshot_pill.as_ref().map(|s| s.until <= now).unwrap_or(false) {
            self.ui.screenshot_pill = None;
            self.ui.screenshot_expanded = false;
            self.dirty = true;
        }
        if self.ui.pulse_banner.as_ref().map(|(_, t)| *t <= now).unwrap_or(false) {
            self.ui.pulse_banner = None;
            self.ui.hover_since = None;
            self.ui.cursor_inside = false;
            if self.ui.prefs.auto_retract_10s && self.ui.mode == ShellMode::Dormant {
                self.ui.retracted = true;
                self.ui.tuck_anim_start = Some(now);
            }
            self.dirty = true;
        }
        if self.ui.music_toast.map(|t| t <= now).unwrap_or(false) {
            self.ui.music_toast = None;
            self.dirty = true;
        }
        if self.ui.timer_end.map(|t| t <= now).unwrap_or(false) {
            self.ui.timer_end = None;
            self.ui.touch_interaction();
            let item = self.notifs.push("Kuro Timer".into(), "Time's up!".into(), "Focus timer completed.".into());
            self.ui.notifs = self.notifs.snapshot();
            self.ui.toast_banner = Some((item, now + Duration::from_secs(7)));
            self.dirty = true;
        }

        if self.ui.is_tucked() {
            let speed = match self.ui.ambient_mood {
                AmbientMood::Critical => 5.2,
                AmbientMood::Warn | AmbientMood::Active => 2.4,
                _ => 1.35, // Calm living heartbeat + ~4.6s comet shimmer
            };
            self.ui.breath_phase = (self.ui.breath_phase + dt * speed) % std::f32::consts::TAU;
        }

        let glass_updated = if self.ui.prefs.theme.is_glass() {
            self.renderer.poll_live_backdrop()
        } else {
            false
        };

        let moving = self.ui.step_springs(dt);
        let tuck_glow = self.ui.tuck_anim_start.is_some();
        let breathing = self.ui.is_tucked();
        if moving || self.dirty || tuck_glow || breathing || self.ui.media.is_playing || glass_updated {
            self.render_now();
        }
        if !moving {
            self.stop_anim_if_idle();
        }
    }
}

fn load_embedded_icon(small: bool) -> HICON {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let sz = GetSystemMetrics(if small { SM_CXSMICON } else { SM_CXICON }).max(if small { 16 } else { 32 });
        if let Ok(handle) = LoadImageW(hinst, PCWSTR(1 as *const u16), IMAGE_ICON, sz, sz, LR_DEFAULTCOLOR) {
            if !handle.is_invalid() {
                return HICON(handle.0);
            }
        }
        LoadIconW(hinst, PCWSTR(1 as *const u16))
            .or_else(|_| LoadIconW(HINSTANCE::default(), IDI_APPLICATION))
            .unwrap_or_default()
    }
}

fn add_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_APP_TRAY;
        nid.hIcon = load_embedded_icon(true);
        let tip = wide("Kuro Dynamic Notch (Native Direct2D)");
        let n = tip.len().min(nid.szTip.len());
        nid.szTip[..n].copy_from_slice(&tip[..n]);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_tray_menu(hwnd: HWND) {
    unsafe {
        if let Ok(menu) = CreatePopupMenu() {
            let add = |id: usize, txt: &str| {
                let w = wide(txt);
                let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(w.as_ptr()));
            };
            add(MENU_TOGGLE, "Toggle Kuro Panel");
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            add(MENU_THEME_OBS, "Surface: Obsidian OLED");
            add(MENU_THEME_GLASS, "Surface: Liquid Glass");
            add(MENU_THEME_LIGHT, "Surface: Porcelain Light");
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            add(MENU_STYLE_SLIM, "Idle Style: Slim Bar (6px)");
            add(MENU_STYLE_NOTCH, "Idle Style: MacBook Notch");
            add(MENU_STYLE_ISLAND, "Idle Style: Floating Island");
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            add(MENU_POS_CENTER, "Position: Top-Center");
            add(MENU_POS_RIGHT, "Position: Top-Right (Avoids Tabs)");
            add(MENU_POS_LEFT, "Position: Top-Left");
            add(MENU_TOGGLE_HOVER, "Toggle Hover Zoom");
            add(MENU_TOGGLE_RETRACT, "Toggle 10s Auto-Tuck Line");
            add(MENU_TOGGLE_PULSES, "Toggle Living Pulses");
            add(MENU_TOGGLE_HIDE_MUSIC, "Toggle Hide While Playing Music");
            add(MENU_TOGGLE_STARTUP, "Toggle Start with Windows");
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let avail_tag = RT.with(|cell| {
                cell.borrow().as_ref().and_then(|rt| match &rt.ui.update_state {
                    UpdateState::Available(info) => Some(info.tag.clone()),
                    _ => None,
                })
            });
            if let Some(tag) = avail_tag {
                add(MENU_DOWNLOAD_UPDATE, &format!("Download Update ({})", tag));
            }
            add(MENU_CHECK_UPDATES, "Check for Updates...");
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            add(MENU_QUIT, "Quit Kuro");

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None);
            let _ = DestroyMenu(menu);
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_APP_WAKE => {
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    rt.drain_bg();
                    if rt.dirty {
                        rt.render_now();
                    }
                }
            });
            LRESULT(0)
        }
        WM_TIMER => {
            let tid = wparam.0;
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    if tid == TIMER_ANIM {
                        rt.tick_anim();
                    } else if tid == TIMER_CLOCK {
                        rt.clock_ticks = rt.clock_ticks.wrapping_add(1);
                        let (ct, c24, cd, greet) = current_local_clock_full();
                        let clock_changed = ct != rt.ui.clock_time;
                        rt.ui.clock_time = ct;
                        rt.ui.clock_24 = c24;
                        rt.ui.clock_date = cd;
                        rt.ui.greeting_text = greet;
                        rt.ui.self_ram_mb = self_working_set_mb();

                        let now = Instant::now();
                        let should_retract = rt.ui.prefs.auto_retract_10s
                            && rt.ui.mode == ShellMode::Dormant
                            && !rt.ui.retracted
                            && (!rt.ui.media.is_playing || rt.ui.prefs.hide_while_playing)
                            && !rt.ui.cursor_inside
                            && rt.ui.toast_banner.is_none()
                            && rt.ui.clip_toast.is_none()
                            && rt.ui.pulse_banner.is_none()
                            && rt.ui.music_toast.is_none()
                            && rt.ui.hud_until.is_none()
                            && now.saturating_duration_since(rt.ui.last_interaction)
                                >= Duration::from_secs(10);
                        if should_retract {
                            rt.ui.retracted = true;
                            rt.ui.tuck_anim_start = Some(now);
                            rt.ensure_anim();
                        }
                        if rt.ui.mode == ShellMode::Panel && rt.ui.tab == Tab::Health {
                            rt.ui.vitals = rt.sys.sample_vitals();
                            rt.render_now();
                        } else if rt.ui.mode == ShellMode::Panel
                            && rt.ui.tab == Tab::Limits
                            && rt.clock_ticks % 10 == 0
                        {
                            rt.trigger_tab_data(Tab::Limits);
                        } else if clock_changed || rt.ui.timer_end.is_some() {
                            rt.render_now();
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let px = (lparam.0 & 0xFFFF) as i16 as f32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    let s = rt.renderer.dpi_scale.max(0.5);
                    let lx = px / s;
                    let ly = py / s;
                    rt.ui.hover_x = lx;
                    rt.ui.hover_y = ly;
                    if let Some((rect, kind)) = rt.ui.active_slider {
                        rt.apply_slider(rect, kind, lx);
                    }
                    // Never block WM_MOUSEMOVE on synchronous DXGI Present(); coalesce on TIMER_ANIM
                    rt.dirty = true;
                    rt.ensure_anim();
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let px = (lparam.0 & 0xFFFF) as i16 as f32;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    let s = rt.renderer.dpi_scale.max(0.5);
                    let lx = px / s;
                    let ly = py / s;
                    rt.ui.hover_x = lx;
                    rt.ui.hover_y = ly;

                    let hit = rt
                        .ui
                        .hit_regions
                        .iter()
                        .find(|h| h.rect.contains(lx, ly))
                        .cloned();
                    if let Some(hr) = hit {
                        rt.ui.pressed_rect = Some(hr.rect);
                        if !hr.is_slider {
                            let is_light = rt.ui.prefs.theme == SurfaceTheme::Light;
                            rt.ui.spawn_ripple(hr.rect, hr.clip_rad, lx, ly, is_light);
                        }
                        if hr.is_slider {
                            if let Some(kind) = slider_kind_for(&hr.action) {
                                let track = hr.slider_track.unwrap_or(hr.rect);
                                rt.ui.active_slider = Some((track, kind));
                                unsafe {
                                    SetCapture(hwnd);
                                }
                                rt.apply_slider(track, kind, lx);
                                rt.ensure_anim();
                            }
                        } else {
                            rt.handle_action(hr.action);
                        }
                        rt.render_now();
                    } else if rt.ui.focus != FocusInput::None {
                        rt.ui.focus = FocusInput::None;
                        rt.win.set_typing_focus(false);
                        rt.render_now();
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    let had_press = rt.ui.pressed_rect.take().is_some();
                    if rt.ui.active_slider.take().is_some() {
                        unsafe {
                            let _ = ReleaseCapture();
                        }
                        rt.dirty = true;
                        rt.ensure_anim();
                        rt.render_now();
                    } else if had_press {
                        rt.dirty = true;
                        rt.render_now();
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32;
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    if rt.ui.mode == ShellMode::Panel && delta.abs() > 1.0 {
                        let over_top_menu = rt.ui.top_menu_rect.contains(rt.ui.hover_x, rt.ui.hover_y);
                        let non_scroll_body = rt.ui.sub == SubView::None
                            && !matches!(rt.ui.tab, Tab::Clipboard | Tab::Home | Tab::Drop);
                        if over_top_menu || non_scroll_body {
                            let step: isize = if delta < 0.0 { 1 } else { -1 };
                            let next = rt.ui.tab.step(step);
                            rt.ui.sub = SubView::None;
                            rt.ui.tab = next;
                            rt.ui.focus = FocusInput::None;
                            rt.ui.scroll_y = 0.0;
                            rt.win.set_typing_focus(false);
                            rt.ui.trigger_tab_transition(step as f32);
                            rt.trigger_tab_data(next);
                            rt.dirty = true;
                            rt.ensure_anim();
                            rt.render_now();
                        } else if matches!(rt.ui.tab, Tab::Clipboard | Tab::Home | Tab::Drop) {
                            rt.ui.scroll_y = (rt.ui.scroll_y - delta * 0.35).clamp(0.0, 500.0);
                            rt.render_now();
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_CHAR => {
            let ch = char::from_u32(wparam.0 as u32);
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    if let Some(c) = ch {
                        if !c.is_control() {
                            match rt.ui.focus {
                                FocusInput::Search => {
                                    rt.ui.search_query.push(c);
                                    rt.on_text_changed();
                                }
                                FocusInput::Clipboard => {
                                    rt.ui.clip_query.push(c);
                                    rt.on_text_changed();
                                }
                                FocusInput::WorkspaceName => {
                                    if rt.ui.ws_name_input.len() < 32 {
                                        rt.ui.ws_name_input.push(c);
                                        rt.dirty = true;
                                    }
                                }
                                FocusInput::None => {}
                            }
                            rt.render_now();
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let ctrl = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    if vk == VK_ESCAPE.0 {
                        rt.set_mode(ShellMode::Dormant);
                        rt.render_now();
                    } else if rt.ui.mode == ShellMode::Panel && rt.ui.sub == SubView::None && rt.ui.tab == Tab::Clipboard {
                        let filtered = rt.ui.filtered_clips();
                        if vk == VK_DOWN.0 && !filtered.is_empty() {
                            rt.ui.clip_selected = (rt.ui.clip_selected + 1).min(filtered.len() - 1);
                            rt.render_now();
                        } else if vk == VK_UP.0 {
                            rt.ui.clip_selected = rt.ui.clip_selected.saturating_sub(1);
                            rt.render_now();
                        } else if vk == VK_RETURN.0 {
                            if let Some(sel) = filtered.get(rt.ui.clip_selected).cloned() {
                                if ctrl {
                                    if sel.kind == "image" {
                                        let p = sel.image_info().map(|(p, _)| p.to_string()).unwrap_or_default();
                                        rt.handle_action(Action::CopyImageFile(p));
                                    } else {
                                        rt.handle_action(Action::CopyText(sel.content));
                                    }
                                } else {
                                    rt.handle_action(Action::PasteClip { content: sel.content, kind: sel.kind, plain: false });
                                }
                                rt.render_now();
                            }
                        } else if ctrl && vk == 0x50 {
                            // Ctrl+P -> Keep / Pin
                            if let Some(sel) = filtered.get(rt.ui.clip_selected) {
                                rt.handle_action(Action::TogglePinClip(sel.id));
                                rt.render_now();
                            }
                        } else if vk == VK_DELETE.0 {
                            if let Some(sel) = filtered.get(rt.ui.clip_selected) {
                                rt.handle_action(Action::DeleteClip(sel.id));
                                rt.render_now();
                            }
                        } else if ctrl && vk == VK_TAB.0 {
                            let next = rt.ui.clip_filter.next();
                            rt.handle_action(Action::SelectClipFilter(next));
                            rt.render_now();
                        } else if vk == VK_BACK.0 && rt.ui.focus == FocusInput::Clipboard {
                            rt.ui.clip_query.pop();
                            rt.on_text_changed();
                            rt.render_now();
                        }
                    } else if rt.ui.mode == ShellMode::Panel && rt.ui.sub == SubView::Search {
                        if vk == VK_DOWN.0 && !rt.ui.search_hits.is_empty() {
                            rt.ui.search_selected = (rt.ui.search_selected + 1).min(rt.ui.search_hits.len() - 1);
                            rt.render_now();
                        } else if vk == VK_UP.0 {
                            rt.ui.search_selected = rt.ui.search_selected.saturating_sub(1);
                            rt.render_now();
                        } else if vk == VK_RETURN.0 {
                            if let Some(hit) = rt.ui.search_hits.get(rt.ui.search_selected).cloned() {
                                rt.handle_action(Action::OpenExternal(hit.path));
                                rt.render_now();
                            }
                        } else if vk == VK_BACK.0 && rt.ui.focus == FocusInput::Search {
                            rt.ui.search_query.pop();
                            rt.on_text_changed();
                            rt.render_now();
                        }
                    } else if vk == VK_BACK.0 {
                        if rt.ui.focus == FocusInput::WorkspaceName {
                            rt.ui.ws_name_input.pop();
                            rt.dirty = true;
                            rt.render_now();
                        }
                    } else if vk == VK_RETURN.0 && rt.ui.focus == FocusInput::WorkspaceName {
                        rt.handle_action(Action::SaveWorkspace);
                        rt.render_now();
                    }
                }
            });
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as f32;
            let scale = (dpi / 96.0).max(1.0);
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    let phys_w = (CANVAS_W * scale).round() as i32;
                    let phys_h = (CANVAS_H * scale).round() as i32;
                    let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, phys_w, phys_h, SWP_NOACTIVATE);
                    rt.win.update_scale(scale as f64);
                    rt.renderer.resize_for_dpi(scale);
                    rt.render_now();
                }
            });
            LRESULT(0)
        }
        WM_DEVICECHANGE => {
            let ev = wparam.0;
            if ev == 0x8000 || ev == 0x8004 || ev == 0x0007 {
                RT.with(|cell| {
                    if let Some(rt) = cell.borrow_mut().as_mut() {
                        if rt.ui.prefs.live_pulses
                            && Instant::now().duration_since(rt.last_dev_change) >= Duration::from_secs(4)
                        {
                            rt.last_dev_change = Instant::now();
                            let tx = rt.bg_tx.clone();
                            let h = rt.hwnd.0 as isize;
                            let prev_audio = rt.last_audio_default.clone();
                            std::thread::spawn(move || {
                                std::thread::sleep(Duration::from_millis(350));
                                let devs = audio::list_output_devices();
                                let cur_def = devs
                                    .iter()
                                    .find(|d| d.is_default)
                                    .map(|d| d.name.clone())
                                    .unwrap_or_default();
                                let (title, detail) = if !cur_def.is_empty() && cur_def != prev_audio {
                                    ("Audio Output Switched".into(), cur_def)
                                } else if ev == 0x8000 {
                                    ("Hardware Connected".into(), "USB or peripheral attached".into())
                                } else if ev == 0x8004 {
                                    ("Hardware Removed".into(), "USB or peripheral disconnected".into())
                                } else {
                                    ("Hardware Updated".into(), "Device configuration changed".into())
                                };
                                send_bg(
                                    &tx,
                                    h,
                                    BgMsg::Pulse(PulseUpdate::Alert(PulseAlert {
                                        severity: PulseSeverity::Info,
                                        badge: "DEVICE".into(),
                                        title,
                                        detail,
                                        action_label: None,
                                        action: None,
                                        duration_ms: 3600,
                                        also_notify: false,
                                    })),
                                );
                            });
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    rt.win.recenter_primary();
                    rt.renderer.on_display_changed();
                    let tx = rt.bg_tx.clone();
                    let h = rt.hwnd.0 as isize;
                    std::thread::spawn(move || {
                        send_bg(&tx, h, BgMsg::WallpaperAccent(sample_wallpaper_accent()));
                    });
                    rt.render_now();
                }
            });
            LRESULT(0)
        }
        WM_APP_TRAY => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            } else if ev == WM_LBUTTONUP {
                RT.with(|cell| {
                    if let Some(rt) = cell.borrow_mut().as_mut() {
                        if rt.ui.mode == ShellMode::Panel {
                            rt.set_mode(ShellMode::Dormant);
                        } else {
                            rt.set_mode(ShellMode::Panel);
                        }
                        rt.render_now();
                    }
                });
            }
            LRESULT(0)
        }
        WM_APP_SHOW_PANEL => {
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    rt.set_mode(ShellMode::Panel);
                    rt.render_now();
                }
            });
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    match id {
                        MENU_TOGGLE => {
                            if rt.ui.mode == ShellMode::Panel {
                                rt.set_mode(ShellMode::Dormant);
                            } else {
                                rt.set_mode(ShellMode::Panel);
                            }
                        }
                        MENU_THEME_OBS => rt.handle_action(Action::SetTheme(SurfaceTheme::Obsidian)),
                        MENU_THEME_GLASS => rt.handle_action(Action::SetTheme(SurfaceTheme::Glass)),
                        MENU_THEME_LIGHT => rt.handle_action(Action::SetTheme(SurfaceTheme::Light)),
                        MENU_STYLE_SLIM => rt.handle_action(Action::SetIdleStyle(IdleStyle::SlimBar)),
                        MENU_STYLE_NOTCH => rt.handle_action(Action::SetIdleStyle(IdleStyle::Notch)),
                        MENU_STYLE_ISLAND => rt.handle_action(Action::SetIdleStyle(IdleStyle::Island)),
                        MENU_POS_CENTER => rt.handle_action(Action::SetPosition(BarPosition::Center)),
                        MENU_POS_RIGHT => rt.handle_action(Action::SetPosition(BarPosition::Right)),
                        MENU_POS_LEFT => rt.handle_action(Action::SetPosition(BarPosition::Left)),
                        MENU_TOGGLE_HOVER => rt.handle_action(Action::ToggleHoverPeek),
                        MENU_TOGGLE_RETRACT => rt.handle_action(Action::ToggleAutoRetract),
                        MENU_TOGGLE_PULSES => rt.handle_action(Action::ToggleLivePulses),
                        MENU_TOGGLE_HIDE_MUSIC => rt.handle_action(Action::ToggleHideWhilePlaying),
                        MENU_TOGGLE_STARTUP => rt.handle_action(Action::ToggleStartup),
                        MENU_CHECK_UPDATES => rt.handle_action(Action::CheckForUpdates),
                        MENU_DOWNLOAD_UPDATE => rt.handle_action(Action::DownloadUpdate),
                        MENU_QUIT => {
                            let _ = DestroyWindow(hwnd);
                        }
                        _ => {}
                    }
                    rt.render_now();
                }
            });
            LRESULT(0)
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut _);
            let mut dropped = Vec::new();
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
            for i in 0..count {
                let needed = DragQueryFileW(hdrop, i, None);
                if needed > 0 {
                    let mut buf = vec![0u16; needed as usize + 1];
                    let got = DragQueryFileW(hdrop, i, Some(&mut buf));
                    if got > 0 {
                        dropped.push(PathBuf::from(String::from_utf16_lossy(&buf[..got as usize])));
                    }
                }
            }
            DragFinish(hdrop);
            if !dropped.is_empty() {
                RT.with(|cell| {
                    if let Some(rt) = cell.borrow_mut().as_mut() {
                        let added = rt.lan_drop.add_files(dropped);
                        if added > 0 {
                            if !rt.lan_drop.is_running() {
                                rt.start_lan_drop_now();
                            } else {
                                rt.ui.lan_drop = rt.lan_drop.snapshot();
                            }
                            rt.ui.sub = SubView::None;
                            rt.ui.tab = Tab::Drop;
                            rt.set_mode(ShellMode::Panel);
                            rt.ui.set_feedback(format!("Ready on LAN Drop ({} file(s))", added));
                            rt.render_now();
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            RT.with(|cell| {
                if let Some(rt) = cell.borrow_mut().as_mut() {
                    rt.lan_drop.stop();
                }
            });
            remove_tray_icon(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(idx) = args.iter().position(|a| a == "--shot" || a == "--demo-assets") {
        if let Some(out_dir) = args.get(idx + 1) {
            run_preview_shots(out_dir, args[idx] == "--demo-assets");
            return;
        }
    }
    let Some(_instance_guard) = acquire_single_instance() else {
        return;
    };

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let dir = data_dir();
    let prefs = UserPrefs::load(&dir);
    let win = Arc::new(WindowController::new());
    let media_playing = Arc::new(AtomicBool::new(false));
    let preferred_media_app = Arc::new(Mutex::new(None::<String>));
    let clip_store = ClipboardStore::open(&dir);
    let lan_drop_hub = LanDropHub::new();
    let notif_hub = NotificationHub::new();
    let ws_store = WorkspaceStore::open(&dir);
    let sys_engine = Arc::new(SystemEngine::new());
    brightness::init_brightness_worker();

    // Register & create transparent DirectComposition top-center window
    let class_name = wide(KURO_WINDOW_CLASS);
    let title = wide("Kuro");
    let hwnd = unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            hIcon: load_embedded_icon(false),
            hIconSm: load_embedded_icon(true),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let screen_w = mi.rcMonitor.right - mi.rcMonitor.left;

        let h = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            mi.rcMonitor.left + (screen_w - CANVAS_W as i32) / 2,
            mi.rcMonitor.top,
            CANVAS_W as i32,
            CANVAS_H as i32,
            None,
            None,
            hinst,
            None,
        )
        .expect("create Kuro window");

        let dpi = GetDpiForWindow(h);
        let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
        let phys_w = (CANVAS_W * scale).round() as i32;
        let phys_h = (CANVAS_H * scale).round() as i32;
        let x = mi.rcMonitor.left + (screen_w - phys_w) / 2;
        let _ = SetWindowPos(h, HWND_TOPMOST, x, mi.rcMonitor.top, phys_w, phys_h, SWP_NOACTIVATE);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        DragAcceptFiles(h, true);
        h
    };

    let dpi_scale = unsafe {
        let d = GetDpiForWindow(hwnd);
        if d > 0 { d as f32 / 96.0 } else { 1.0 }
    };
    win.set_align(match prefs.position {
        BarPosition::Center => 0,
        BarPosition::Right => 1,
        BarPosition::Left => 2,
    });
    win.init_hwnd(hwnd.0 as isize, dpi_scale as f64);
    add_tray_icon(hwnd);

    let mut renderer = D2dRenderer::new(hwnd, dpi_scale).expect("init Direct2D + DirectComposition");
    if prefs.theme.is_glass() {
        renderer.set_capture_excluded(true);
        let _ = renderer.poll_live_backdrop();
    }
    let (bg_tx, bg_rx) = unbounded::<BgMsg>();
    let pulses_enabled = Arc::new(AtomicBool::new(prefs.live_pulses));
    let last_audio_default = audio::list_output_devices()
        .into_iter()
        .find(|d| d.is_default)
        .map(|d| d.name)
        .unwrap_or_default();
    let mut ui = UiState::new(prefs);
    ui.lan_drop = lan_drop_hub.snapshot();
    ui.notifs = notif_hub.snapshot();
    ui.clips = clip_store.list("");
    ui.workspaces = ws_store.list();
    ui.self_ram_mb = self_working_set_mb();
    ui.startup_enabled = system::is_startup_enabled();

    let hwnd_raw = hwnd.0 as isize;

    // 1. Non-blocking Win32 Keyboard & Mouse Hooks Worker
    let hook_rx = hooks::spawn_hooks();
    {
        let tx = bg_tx.clone();
        let win_h = Arc::clone(&win);
        std::thread::Builder::new()
            .name("kuro-hook-worker".into())
            .spawn(move || {
                while let Ok(ev) = hook_rx.recv() {
                    match ev {
                        HookEvent::VolumeUp => {
                            let st = audio::step_master_volume(2);
                            send_bg(&tx, hwnd_raw, BgMsg::Volume(st, true));
                        }
                        HookEvent::VolumeDown => {
                            let st = audio::step_master_volume(-2);
                            send_bg(&tx, hwnd_raw, BgMsg::Volume(st, true));
                        }
                        HookEvent::VolumeMute => {
                            let st = audio::toggle_master_mute();
                            send_bg(&tx, hwnd_raw, BgMsg::Volume(st, true));
                        }
                        HookEvent::ToggleDock => {
                            win_h.capture_foreground_if_other();
                            send_bg(&tx, hwnd_raw, BgMsg::ToggleDock);
                        }
                        HookEvent::OpenClipboard => {
                            win_h.capture_foreground_if_other();
                            send_bg(&tx, hwnd_raw, BgMsg::OpenClipboard);
                        }
                        HookEvent::OpenQuick => {
                            win_h.capture_foreground_if_other();
                            send_bg(&tx, hwnd_raw, BgMsg::OpenQuick);
                        }
                        HookEvent::OpenSearch => {
                            win_h.capture_foreground_if_other();
                            send_bg(&tx, hwnd_raw, BgMsg::OpenSearch);
                        }
                        HookEvent::CursorMove { x, y, lbutton_down } => {
                            let inside = win_h.cursor_in_hit_rect(x, y);
                            if !inside {
                                if win_h.typing_active.load(Ordering::SeqCst) && lbutton_down {
                                    win_h.set_typing_focus(false);
                                    send_bg(&tx, hwnd_raw, BgMsg::ForceCollapse);
                                }
                                if !win_h.typing_active.load(Ordering::SeqCst) {
                                    win_h.set_click_through(true);
                                }
                            } else {
                                win_h.set_click_through(false);
                            }
                            // Coalesce high-frequency mouse moves via atomics so WM_APP_WAKE never starves TIMER_ANIM
                            CURSOR_X.store(x, Ordering::Relaxed);
                            CURSOR_Y.store(y, Ordering::Relaxed);
                            CURSOR_LBTN.store(lbutton_down, Ordering::Relaxed);
                            CURSOR_DIRTY.store(true, Ordering::Release);
                            if !CURSOR_WAKE_PENDING.swap(true, Ordering::AcqRel) && hwnd_raw != 0 {
                                unsafe {
                                    let _ = PostMessageW(
                                        HWND(hwnd_raw as *mut _),
                                        WM_APP_WAKE,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                }
                            }
                        }
                    }
                }
            })
            .ok();
    }

    // 2. WinRT SMTC Media Poller + Fullscreen & Privacy Monitor
    {
        let tx = bg_tx.clone();
        let playing_flag = Arc::clone(&media_playing);
        let pref_app = Arc::clone(&preferred_media_app);
        let win_fs = Arc::clone(&win);
        std::thread::Builder::new()
            .name("kuro-media-poll".into())
            .spawn(move || {
                let mut thumb_cache = media::ThumbCache::default();
                let mut last_fs = false;
                let mut tick = 0u64;
                loop {
                    let pref = pref_app.lock().ok().and_then(|g| g.clone());
                    let snap = media::poll_media(pref.as_deref(), &mut thumb_cache);
                    playing_flag.store(snap.is_playing, Ordering::Relaxed);
                    send_bg(&tx, hwnd_raw, BgMsg::Media(snap));

                    let fs = win_fs.is_fullscreen_active();
                    if fs != last_fs {
                        last_fs = fs;
                        send_bg(&tx, hwnd_raw, BgMsg::Fullscreen(fs));
                    }
                    if tick % 5 == 0 {
                        send_bg(&tx, hwnd_raw, BgMsg::Privacy(system::check_privacy_status()));
                    }
                    tick = tick.wrapping_add(1);
                    std::thread::sleep(Duration::from_millis(650));
                }
            })
            .ok();
    }

    // 3. Lazy WASAPI Loopback Visualizer (active ONLY while playing)
    {
        let tx = bg_tx.clone();
        audio::spawn_visualizer(Arc::clone(&media_playing), move |bars| {
            send_bg(&tx, hwnd_raw, BgMsg::Spectrum(bars));
        });
    }

    // 4. Event-Driven Clipboard Watcher + Screenshot Pill
    {
        let tx = bg_tx.clone();
        let tx_s = bg_tx.clone();
        let cs = Arc::clone(&clip_store);
        clipboard::spawn_clipboard_watcher(
            Arc::clone(&clip_store),
            move |ev| {
                send_bg(&tx, hwnd_raw, BgMsg::Clips(cs.list(""), Some(ev)));
            },
            move |path, w, h| {
                send_bg(&tx_s, hwnd_raw, BgMsg::Screenshot(path, w, h));
            },
        );
    }

    // 5. Windows 11 Live Notifications Listener
    {
        let tx = bg_tx.clone();
        let nh = Arc::clone(&notif_hub);
        notifications::spawn_notification_poller(Arc::clone(&notif_hub), move |item| {
            send_bg(&tx, hwnd_raw, BgMsg::Notifs(nh.snapshot(), Some(item)));
        });
    }

    // 6. Unified Real-Time Living Pulse Engine (Wi-Fi tiers, Chrome surge, CPU/RAM, Mic/Cam, Battery, Downloads, AI Quota, AGY prompts)
    {
        let tx = bg_tx.clone();
        pulse::spawn_pulse_engine(Arc::clone(&pulses_enabled), move |upd| {
            send_bg(&tx, hwnd_raw, BgMsg::Pulse(upd));
        });
    }

    // 7. GitHub Releases Update Notification Bridge (checks 12s after boot + every 6h)
    {
        let tx = bg_tx.clone();
        updater::spawn_update_bridge(move |result, manual| {
            send_bg(&tx, hwnd_raw, BgMsg::UpdateResult { result, manual });
        });
    }

    // Initial background snapshot of battery + volume + native Wi-Fi + wallpaper palette
    {
        let tx = bg_tx.clone();
        std::thread::spawn(move || {
            send_bg(&tx, hwnd_raw, BgMsg::WallpaperAccent(sample_wallpaper_accent()));
            send_bg(&tx, hwnd_raw, BgMsg::Battery(system::get_battery_info()));
            send_bg(&tx, hwnd_raw, BgMsg::Volume(audio::get_master_volume(), false));
            send_bg(&tx, hwnd_raw, BgMsg::Brightness(brightness::get_brightness(), false));
            if let Some(w) = pulse::query_wifi_native() {
                send_bg(&tx, hwnd_raw, BgMsg::Wifi(w));
            }
        });
    }

    let mut rt = Runtime {
        hwnd,
        dir,
        win,
        renderer,
        ui,
        bg_tx,
        bg_rx,
        preferred_media_app,
        clipboard: clip_store,
        lan_drop: lan_drop_hub,
        notifs: notif_hub,
        workspaces: ws_store,
        sys: sys_engine,
        pulses_enabled,
        last_dev_change: Instant::now() - Duration::from_secs(10),
        last_ram_trim: Instant::now() - Duration::from_secs(30),
        last_audio_default,
        clock_ticks: 0,
        anim_active: false,
        anim_interval_ms: 0,
        last_frame: Instant::now(),
        dirty: true,
    };
    rt.render_now();
    if rt.ui.is_tucked() || rt.ui.prefs.theme.is_glass() {
        rt.set_anim_rate(33);
    }

    RT.with(|cell| {
        *cell.borrow_mut() = Some(rt);
    });

    unsafe {
        let _ = SetTimer(hwnd, TIMER_CLOCK, 1_000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn preview_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn run_preview_shots(out_dir: &str, transparent: bool) {
    let _ = std::fs::create_dir_all(out_dir);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let class_name = wide("KuroShotPreviewClass");
    let hwnd = unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(preview_wnd_proc),
            hInstance: hinst,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            (CANVAS_W * 1.5) as i32,
            (CANVAS_H * 1.5) as i32,
            None,
            None,
            hinst,
            None,
        )
        .expect("preview hwnd")
    };
    let mut renderer = D2dRenderer::new(hwnd, 1.5).expect("preview renderer");
    let mut ui = UiState::new(UserPrefs::default());
    ui.user_name = "Satnam".into();
    ui.prefs.idle_style = IdleStyle::Island;
    ui.prefs.glass_tint = 0.62;
    ui.wallpaper_rgb = [139, 124, 246];
    ui.media = MediaSnapshot {
        active: true,
        app_id: "Spotify".into(),
        app_label: "Spotify".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        album: "Nightfall".into(),
        is_playing: true,
        position_secs: 83.0,
        duration_secs: 214.0,
        thumbnail_b64: None,
        accent_rgb: [196, 152, 92],
        sessions: vec![],
    };
    ui.spectrum = [0.35, 0.72, 0.55, 0.92, 0.64, 0.80, 0.45, 0.30];
    ui.wifi = WifiInfo { connected: true, ssid: "Studio 5G".into(), signal_pct: 92 };
    ui.battery = BatteryInfo { percent: 84, charging: false, has_battery: true };
    ui.volume = VolumeState { level: 72, muted: false };
    ui.brightness = 78;
    ui.outputs = vec![AudioDevice { id: "1".into(), name: "Studio Headphones".into(), is_default: true }];
    ui.bt_batteries = vec![BluetoothBattery { name: "WH-1000XM5".into(), battery: 82 }];
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let sample_img = std::path::Path::new("docs/assets/win11-bloom.jpg")
        .canonicalize()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    ui.clips = vec![
        ClipItem { id: 1, content: "Meet at the north entrance, 13:00".into(), kind: "text".into(), pinned: true, created_at: now_ts - 20 },
        ClipItem { id: 2, content: "https://github.com/ProbotisOP/kuro".into(), kind: "url".into(), pinned: false, created_at: now_ts - 45 },
        ClipItem { id: 3, content: "C:\\Users\\satna\\Downloads\\demo-reel.mp4".into(), kind: "file".into(), pinned: false, created_at: now_ts - 120 },
        ClipItem { id: 4, content: "#8B7CF6".into(), kind: "color".into(), pinned: false, created_at: now_ts - 360 },
        ClipItem { id: 5, content: "{\"service\":\"kuro\",\"native\":true,\"webview\":0}".into(), kind: "json".into(), pinned: false, created_at: now_ts - 540 },
    ];
    if !sample_img.is_empty() {
        ui.clips.insert(
            1,
            ClipItem {
                id: 9,
                content: format!("{}|1920x1080", sample_img),
                kind: "image".into(),
                pinned: false,
                created_at: now_ts - 30,
            },
        );
    }
    ui.notifs = NotificationsSnapshot {
        items: vec![
            NotificationItem { id: "1".into(), app: "Messages".into(), title: "Login code".into(), body: "Your verification code is 482913".into(), created_at: now_ts as u64, read: false },
            NotificationItem { id: "2".into(), app: "GitHub".into(), title: "Release published".into(), body: "Kuro v0.2.3 native binary uploaded".into(), created_at: (now_ts - 180) as u64, read: false },
        ],
        unread: 2,
        win_listener_status: "allowed".into(),
    };
    ui.vitals = SystemVitals { cpu_pct: 24.0, mem_used_gb: 11.4, mem_total_gb: 32.0, mem_pct: 36.0, net_rx_kbps: 142.0, net_tx_kbps: 24.0 };
    ui.health = Some(HealthReport {
        status: "healthy".into(),
        headline: "System running cool & responsive".into(),
        suggestion: "Memory headroom comfortable · 20.6 GB free".into(),
        disk_c_free_gb: 312.0,
        disk_c_total_gb: 952.0,
        top_cpu: vec![],
        top_mem: vec![
            system::TopCulprit { name: "chrome.exe".into(), pid: 4102, cpu_pct: 6.0, mem_mb: 1420.0, proc_count: 14 },
            system::TopCulprit { name: "Code.exe".into(), pid: 7810, cpu_pct: 4.0, mem_mb: 980.0, proc_count: 8 },
            system::TopCulprit { name: "Discord.exe".into(), pid: 9012, cpu_pct: 1.0, mem_mb: 410.0, proc_count: 4 },
        ],
    });
    ui.ai_usage = Some(AiUsageSnapshot {
        month_spend_usd: 42.80,
        month_forecast_usd: 56.0,
        today_spend_usd: 3.40,
        today_sessions: 12,
        updated_at: now_ts as u64,
        tools: vec![
            ai_usage::ToolQuota {
                id: "claude".into(),
                name: "Claude Code".into(),
                badge: "PRO".into(),
                subtitle: "Resets in 2h 18m".into(),
                primary: ai_usage::QuotaWindow { label: "5h Window".into(), pct: 34.0, detail: "34%".into(), reset_text: "2h 18m".into() },
                secondary: ai_usage::QuotaWindow { label: "7-day quota".into(), pct: 48.0, detail: "48%".into(), reset_text: "4d".into() },
                today_usd: 1.85,
                month_usd: 22.40,
                has_activity: true,
            },
            ai_usage::ToolQuota {
                id: "codex".into(),
                name: "Codex".into(),
                badge: "PLUS".into(),
                subtitle: "Resets in 3h 40m".into(),
                primary: ai_usage::QuotaWindow { label: "5h Window".into(), pct: 22.0, detail: "22%".into(), reset_text: "3h 40m".into() },
                secondary: ai_usage::QuotaWindow { label: "7-day quota".into(), pct: 31.0, detail: "31%".into(), reset_text: "5d".into() },
                today_usd: 0.95,
                month_usd: 12.10,
                has_activity: true,
            },
            ai_usage::ToolQuota {
                id: "antigravity".into(),
                name: "Antigravity".into(),
                badge: "LIVE".into(),
                subtitle: "Active session".into(),
                primary: ai_usage::QuotaWindow { label: "5h Window".into(), pct: 61.0, detail: "61%".into(), reset_text: "1h 12m".into() },
                secondary: ai_usage::QuotaWindow { label: "7-day quota".into(), pct: 54.0, detail: "54%".into(), reset_text: "3d".into() },
                today_usd: 0.60,
                month_usd: 8.30,
                has_activity: true,
            },
        ],
    });
    let qr = qrcodegen::QrCode::encode_text("http://192.168.1.42:47830/kuro", qrcodegen::QrCodeEcc::Low).ok();
    let (qr_size, qr_modules) = if let Some(q) = qr {
        let sz = q.size() as usize;
        let mut mods = Vec::with_capacity(sz * sz);
        for y in 0..sz {
            for x in 0..sz {
                mods.push(q.get_module(x as i32, y as i32));
            }
        }
        (sz, mods)
    } else {
        (0, vec![])
    };
    ui.lan_drop = LanDropSnapshot {
        running: true,
        url: "http://192.168.1.42:47830".into(),
        qr_size,
        qr_modules,
        total_received: 2,
        error: None,
        items: vec![
            lan_drop::DropItemSummary { id: "d1".into(), name: "IMG_4821.jpg".into(), size_label: "4.2 MB".into(), ext_badge: "JPG".into(), downloads: 0, is_text: false, is_incoming: true, path: Some("C:\\Downloads\\KuroDrop\\IMG_4821.jpg".into()), text: None },
            lan_drop::DropItemSummary { id: "d2".into(), name: "Kuro-v0.2.3.exe".into(), size_label: "3.5 MB".into(), ext_badge: "EXE".into(), downloads: 1, is_text: false, is_incoming: false, path: Some("C:\\kuro\\Kuro.exe".into()), text: None },
            lan_drop::DropItemSummary { id: "d3".into(), name: "Wi-Fi staging note".into(), size_label: "128 B".into(), ext_badge: "TXT".into(), downloads: 2, is_text: true, is_incoming: false, path: None, text: Some("Ready on Wi-Fi".into()) },
        ],
    };
    ui.workspaces = vec![
        WorkspacePreset { id: "w1".into(), name: "Deep Coding".into(), windows: vec![workspaces::SavedWindow { app: "Code".into(), exe_path: "".into(), title: "".into(), x: 0, y: 0, w: 1200, h: 1000, maximized: false }; 3], saved_at: now_ts as u64 },
        WorkspacePreset { id: "w2".into(), name: "Design Review".into(), windows: vec![workspaces::SavedWindow { app: "Figma".into(), exe_path: "".into(), title: "".into(), x: 0, y: 0, w: 1200, h: 1000, maximized: false }; 2], saved_at: now_ts as u64 },
    ];
    ui.servers = vec![
        DevServer { port: 5173, pid: 1024, process: "vite (node.exe)".into(), url: "http://localhost:5173".into() },
        DevServer { port: 3000, pid: 2048, process: "next-server".into(), url: "http://localhost:3000".into() },
    ];
    ui.search_query = "14 * 28".into();
    ui.search_hits = vec![
        SearchHit { name: "Visual Studio Code".into(), path: "C:\\Users\\satna\\AppData\\Local\\Programs\\VS Code".into(), kind: "app".into() },
        SearchHit { name: "Windows Terminal".into(), path: "wt.exe".into(), kind: "app".into() },
        SearchHit { name: "Kuro.exe".into(), path: "C:\\Users\\satna\\Desktop\\satnam\\kuro\\Kuro.exe".into(), kind: "file".into() },
    ];

    let snap_view = |r: &mut D2dRenderer, u: &mut UiState, file: &str, light: bool| {
        let (w, h, y, rad) = u.target_dims();
        u.w_spring.snap(w);
        u.h_spring.snap(h);
        u.y_spring.snap(y);
        u.r_spring.snap(rad);
        u.tab_spring_init = false;
        render_frame(r, u);
        render_frame(r, u);
        let p = std::path::Path::new(out_dir).join(file);
        r.save_backbuffer_png(&p.to_string_lossy(), light, transparent);
    };

    // Dormant states
    ui.prefs.theme = SurfaceTheme::Glass;
    ui.mode = ShellMode::Dormant;
    ui.media.is_playing = false;
    ui.lan_drop.running = false;
    snap_view(&mut renderer, &mut ui, "dormant_idle.png", false);

    ui.media.is_playing = true;
    snap_view(&mut renderer, &mut ui, "dormant_media.png", false);

    ui.toast_banner = Some((ui.notifs.items[0].clone(), Instant::now() + Duration::from_secs(60)));
    snap_view(&mut renderer, &mut ui, "dormant_otp.png", false);
    ui.toast_banner = None;

    ui.hud_label = "Brightness".into();
    ui.hud_value = 84;
    ui.hud_until = Some(Instant::now() + Duration::from_secs(60));
    snap_view(&mut renderer, &mut ui, "dormant_hud.png", false);
    ui.hud_until = None;

    if !sample_img.is_empty() {
        ui.screenshot_pill = Some(ScreenshotPill {
            path: sample_img.clone(),
            width: 1920,
            height: 1080,
            until: Instant::now() + Duration::from_secs(60),
        });
        ui.screenshot_expanded = false;
        snap_view(&mut renderer, &mut ui, "dormant_shot.png", false);
        ui.screenshot_expanded = true;
        snap_view(&mut renderer, &mut ui, "dormant_shot_open.png", false);
        ui.screenshot_pill = None;
        ui.screenshot_expanded = false;
    }

    // Peek Media
    ui.mode = ShellMode::Peek;
    snap_view(&mut renderer, &mut ui, "peek_media.png", false);

    // Panel Views (Dark Glass — Violet Wallpaper)
    ui.mode = ShellMode::Panel;
    ui.lan_drop.running = true;
    ui.sub = SubView::None;
    ui.tab = Tab::Home;
    snap_view(&mut renderer, &mut ui, "home_dark.png", false);

    ui.sub = SubView::Quick;
    ui.brightness = 78;
    ui.volume.level = 72;
    snap_view(&mut renderer, &mut ui, "quick_dark.png", false);

    ui.brightness = 42;
    ui.volume.level = 88;
    snap_view(&mut renderer, &mut ui, "quick_dark_drag.png", false);
    ui.brightness = 78;
    ui.volume.level = 72;

    ui.sub = SubView::None;
    ui.tab = Tab::Clipboard;
    ui.clip_selected = 1;
    snap_view(&mut renderer, &mut ui, "clips_dark.png", false);
    ui.clip_selected = 2;
    snap_view(&mut renderer, &mut ui, "clips_dark_2.png", false);

    ui.tab = Tab::Drop;
    snap_view(&mut renderer, &mut ui, "drop_dark.png", false);

    ui.tab = Tab::Limits;
    snap_view(&mut renderer, &mut ui, "limits_dark.png", false);

    ui.tab = Tab::Health;
    snap_view(&mut renderer, &mut ui, "health_dark.png", false);

    ui.tab = Tab::Workspaces;
    snap_view(&mut renderer, &mut ui, "work_dark.png", false);

    ui.sub = SubView::Search;
    snap_view(&mut renderer, &mut ui, "search_dark.png", false);

    ui.sub = SubView::Settings;
    snap_view(&mut renderer, &mut ui, "settings_dark.png", false);

    // Emerald Wallpaper Adaptation
    ui.wallpaper_rgb = [52, 211, 153];
    ui.sub = SubView::None;
    ui.tab = Tab::Home;
    snap_view(&mut renderer, &mut ui, "home_emerald.png", false);

    // Light Glass Theme (Pastel Wallpaper)
    ui.wallpaper_rgb = [139, 124, 246];
    ui.prefs.theme = SurfaceTheme::Light;
    ui.sub = SubView::None;
    ui.tab = Tab::Home;
    snap_view(&mut renderer, &mut ui, "home_light.png", true);

    ui.sub = SubView::Quick;
    snap_view(&mut renderer, &mut ui, "quick_light.png", true);

    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}
