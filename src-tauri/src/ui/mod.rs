pub mod backdrop;
pub mod d2d;
pub mod glyphs;
pub mod liquid_glass;
pub mod motion;
pub mod palette;
pub mod render;

pub use motion::{Animated, ClickRipple, Motion, MotionSpeed, MotionStyle};
pub use palette::{sample_wallpaper_accent, Palette, DEFAULT_ACCENT_RGB};

use crate::ai_usage::AiUsageSnapshot;
use crate::audio::{AppAudioSession, AudioDevice, MicState, VolumeState};
use crate::clipboard::{ClipCaptureEvent, ClipItem};
use crate::lan_drop::LanDropSnapshot;
use crate::media::MediaSnapshot;
use crate::notifications::{NotificationItem, NotificationsSnapshot};
use crate::pulse::{AmbientMood, PulseAction, PulseAlert};
use crate::radar::{BehindBackReport, StorageRadarReport};
use crate::system::{
    BatteryInfo, BluetoothBattery, CaffeineState, DevServer, HealthReport, PrivacyStatus,
    SearchHit, SystemVitals, WifiInfo,
};
use crate::updater::UpdateState;
use crate::workspaces::WorkspacePreset;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const CANVAS_W: f32 = 840.0;
pub const CANVAS_H: f32 = 580.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceTheme {
    Obsidian,
    Glass,
    Light,
}

impl SurfaceTheme {
    pub fn is_glass(self) -> bool {
        matches!(self, Self::Glass | Self::Light)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IdleStyle {
    SlimBar,
    Notch,
    Island,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BarPosition {
    #[default]
    Center,
    Right,
    Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellMode {
    Dormant,
    Peek,
    Panel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Clipboard,
    Drop,
    Limits,
    Health,
    Workspaces,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Home,
        Tab::Clipboard,
        Tab::Drop,
        Tab::Limits,
        Tab::Health,
        Tab::Workspaces,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&t| t == self).unwrap_or(0)
    }

    pub fn step(self, delta: isize) -> Tab {
        let len = Self::ALL.len() as isize;
        let idx = ((self.index() as isize + delta) % len + len) % len;
        Self::ALL[idx as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeSegment {
    Stash,
    Inbox,
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipFilter {
    All,
    Pictures,
    Texts,
    Files,
}

impl ClipFilter {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Pictures,
            Self::Pictures => Self::Texts,
            Self::Texts => Self::Files,
            Self::Files => Self::All,
        }
    }

    pub fn matches(self, kind: &str) -> bool {
        match self {
            Self::All => true,
            Self::Pictures => kind == "image",
            Self::Texts => !matches!(kind, "image" | "file"),
            Self::Files => kind == "file",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthMode {
    Vitals,
    Storage,
    BehindBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubView {
    None,
    Quick,
    Search,
    Volume,
    Wifi,
    Bluetooth,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusInput {
    None,
    Search,
    Clipboard,
    WorkspaceName,
}

fn default_true() -> bool {
    true
}

fn default_glass_tint() -> f32 {
    0.58
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPrefs {
    pub theme: SurfaceTheme,
    pub idle_style: IdleStyle,
    pub auto_hide_fullscreen: bool,
    #[serde(default = "default_true")]
    pub hover_to_peek: bool,
    #[serde(default = "default_true")]
    pub auto_retract_10s: bool,
    #[serde(default = "default_true")]
    pub live_pulses: bool,
    #[serde(default)]
    pub hide_while_playing: bool,
    #[serde(default)]
    pub position: BarPosition,
    #[serde(default = "default_glass_tint")]
    pub glass_tint: f32,
    #[serde(default)]
    pub manual_accent: Option<[u8; 3]>,
    #[serde(default)]
    pub motion_style: MotionStyle,
    #[serde(default)]
    pub motion_speed: MotionSpeed,
    pub saved_commands: Vec<(String, String)>,
}

impl Default for UserPrefs {
    fn default() -> Self {
        Self {
            theme: SurfaceTheme::Glass,
            idle_style: IdleStyle::Island,
            auto_hide_fullscreen: true,
            hover_to_peek: true,
            auto_retract_10s: true,
            live_pulses: true,
            hide_while_playing: false,
            position: BarPosition::Center,
            glass_tint: 0.58,
            manual_accent: None,
            motion_style: MotionStyle::Springy,
            motion_speed: MotionSpeed::Normal,
            saved_commands: vec![
                ("Flush DNS".into(), "ipconfig /flushdns".into()),
                ("Git Status".into(), "git status -sb".into()),
                ("Terminal".into(), "wt.exe".into()),
            ],
        }
    }
}

impl UserPrefs {
    pub fn load(dir: &PathBuf) -> Self {
        let path = dir.join("prefs.json");
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &PathBuf) {
        let _ = std::fs::create_dir_all(dir);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("prefs.json"), s);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
    pub fn from_rgb(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a,
        }
    }
    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
    pub fn inset(&self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            w: (self.w - dx * 2.0).max(0.0),
            h: (self.h - dy * 2.0).max(0.0),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Action {
    ExpandPanel,
    CollapseDormant,
    SelectTab(Tab),
    SelectHomeSegment(HomeSegment),
    SelectClipFilter(ClipFilter),
    SelectClipIndex(usize),
    ToggleSubView(SubView),
    FocusInput(FocusInput),
    MediaCmd(&'static str),
    MediaSeek(f64),
    SelectMediaApp(Option<String>),
    SetTimer(u64),
    StopTimer,
    ToggleLanDrop,
    PickDropFiles,
    ShareClipboardDrop,
    ShareFileDrop(String),
    RemoveDropItem(String),
    ClearDropItems,
    OpenDropFolder,
    PushTestNotif,
    CopyText(String),
    CopyImageFile(String),
    OpenExternal(String),
    RevealInExplorer(String),
    ToggleNotifExpand(String),
    OpenToastNotif(String),
    SnoozeNotif { id: String, mins: u64 },
    DismissNotif(String),
    ClearNotifs,
    DismissScreenshot,
    TakeScreenshot,
    LockWorkstation,
    RefreshAiUsage,
    SelectHealthMode(HealthMode),
    RefreshHealth,
    RefreshStorageRadar,
    RefreshBehindBack,
    EndAppProcess(String),
    ToggleMic,
    SetCaffeine(String),
    PasteClip { content: String, kind: String, plain: bool },
    TogglePinClip(i64),
    DeleteClip(i64),
    ClearUnpinnedClips,
    ApplySmartLayout(&'static str),
    SaveWorkspace,
    RestoreWorkspace(String),
    DeleteWorkspace(String),
    KillDevServer(u32),
    RunSavedCmd(String),
    RefreshServers,
    SetVolume(u8),
    ToggleMute,
    SetBrightness(u8),
    SetAudioOutput(String),
    SetAudioInput(String),
    SetAppVolume { pid: u32, level: u8 },
    SwitchDisplay(&'static str),
    DisconnectWifi,
    SetTheme(SurfaceTheme),
    ToggleDarkLight,
    SetGlassTint(u8),
    SetAccentOverride(Option<[u8; 3]>),
    SetMotionStyle(MotionStyle),
    SetMotionSpeed(MotionSpeed),
    SetIdleStyle(IdleStyle),
    SetPosition(BarPosition),
    ToggleHoverPeek,
    ToggleAutoRetract,
    ToggleLivePulses,
    ToggleHideWhilePlaying,
    ToggleStartup,
    ToggleAutoHideFs,
    RunPulseAction(PulseAction),
    DismissPulse,
    CheckForUpdates,
    DownloadUpdate,
    SetSearchFilter(&'static str),
    QuitApp,
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub rect: RectF,
    pub action: Action,
    pub is_slider: bool,
    pub slider_track: Option<RectF>,
    pub clip_rad: f32,
}

#[derive(Debug, Clone)]
pub struct ScreenshotPill {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub until: Instant,
}

pub struct UiState {
    pub mode: ShellMode,
    pub tab: Tab,
    pub home_seg: HomeSegment,
    pub clip_filter: ClipFilter,
    pub clip_selected: usize,
    pub search_selected: usize,
    pub health_mode: HealthMode,
    pub sub: SubView,
    pub focus: FocusInput,
    pub prefs: UserPrefs,
    pub wallpaper_rgb: [u8; 3],
    pub user_name: String,

    pub w_spring: Animated,
    pub h_spring: Animated,
    pub y_spring: Animated,
    pub r_spring: Animated,
    pub tab_x_spring: Animated,
    pub tab_w_spring: Animated,
    pub tab_spring_init: bool,
    pub tab_slide_x: f32,
    pub tab_wipe: f32,
    pub tab_wipe_dir: f32,
    pub top_menu_rect: RectF,
    pub pressed_rect: Option<RectF>,
    pub ripples: Vec<ClickRipple>,

    pub hover_x: f32,
    pub hover_y: f32,
    pub cursor_inside: bool,
    pub hover_since: Option<Instant>,
    pub leave_since: Option<Instant>,
    pub last_interaction: Instant,
    pub retracted: bool,
    pub tuck_anim_start: Option<Instant>,
    pub scroll_y: f32,
    pub hit_regions: Vec<HitRegion>,
    pub active_slider: Option<(RectF, SliderKind)>,

    pub fullscreen_hidden: bool,
    pub hud_until: Option<Instant>,
    pub hud_label: String,
    pub hud_value: u8,
    pub toast_banner: Option<(NotificationItem, Instant)>,
    pub clip_toast: Option<(ClipCaptureEvent, Instant)>,
    pub screenshot_pill: Option<ScreenshotPill>,
    pub screenshot_expanded: bool,
    pub pulse_banner: Option<(PulseAlert, Instant)>,
    pub music_toast: Option<Instant>,
    pub ambient_mood: AmbientMood,
    pub breath_phase: f32,
    pub expanded_notif_id: Option<String>,
    pub feedback_msg: Option<(String, Instant)>,

    pub timer_total_secs: u64,
    pub timer_end: Option<Instant>,

    pub media: MediaSnapshot,
    pub spectrum: [f32; 8],
    pub volume: VolumeState,
    pub mic: MicState,
    pub brightness: u8,
    pub battery: BatteryInfo,
    pub wifi: WifiInfo,
    pub bt_batteries: Vec<BluetoothBattery>,
    pub outputs: Vec<AudioDevice>,
    pub inputs: Vec<AudioDevice>,
    pub app_sessions: Vec<AppAudioSession>,
    pub privacy: PrivacyStatus,
    pub caffeine: CaffeineState,
    pub vitals: SystemVitals,
    pub health: Option<HealthReport>,
    pub storage_radar: Option<StorageRadarReport>,
    pub storage_scanning: bool,
    pub behind_back: Option<BehindBackReport>,
    pub behind_scanning: bool,
    pub lan_drop: LanDropSnapshot,
    pub update_state: UpdateState,
    pub update_notified_tag: Option<String>,
    pub notifs: NotificationsSnapshot,
    pub ai_usage: Option<AiUsageSnapshot>,
    pub clips: Vec<ClipItem>,
    pub workspaces: Vec<WorkspacePreset>,
    pub servers: Vec<DevServer>,
    pub search_hits: Vec<SearchHit>,

    pub search_query: String,
    pub search_filter: String,
    pub clip_query: String,
    pub ws_name_input: String,
    pub self_ram_mb: f32,
    pub startup_enabled: bool,
    pub clock_time: String,
    pub clock_24: String,
    pub clock_date: String,
    pub greeting_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderKind {
    MasterVolume,
    Brightness,
    MediaSeek,
    AppVolume(u32),
    GlassTint,
}

fn resolve_user_name() -> String {
    let raw = std::env::var("USERNAME").unwrap_or_else(|_| "there".into());
    let first = raw.split([' ', '.', '_', '-']).next().unwrap_or(&raw);
    let mut chars = first.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => "there".into(),
    }
}

impl UiState {
    pub fn new(prefs: UserPrefs) -> Self {
        let (dw, dh, dy, dr) = Self::dormant_dims_for(prefs.idle_style, false);
        let (ct, c24, cd, greet) = current_local_clock_full();
        let user_name = resolve_user_name();
        Self {
            mode: ShellMode::Dormant,
            tab: Tab::Home,
            home_seg: HomeSegment::Stash,
            clip_filter: ClipFilter::All,
            clip_selected: 0,
            search_selected: 0,
            health_mode: HealthMode::Vitals,
            sub: SubView::None,
            focus: FocusInput::None,
            prefs,
            wallpaper_rgb: DEFAULT_ACCENT_RGB,
            user_name,
            w_spring: Animated::new(dw),
            h_spring: Animated::new(dh),
            y_spring: Animated::new(dy),
            r_spring: Animated::new(dr),
            tab_x_spring: Animated::new(0.0),
            tab_w_spring: Animated::new(96.0),
            tab_spring_init: false,
            tab_slide_x: 0.0,
            tab_wipe: 0.0,
            tab_wipe_dir: 1.0,
            top_menu_rect: RectF::new(0.0, 0.0, 0.0, 0.0),
            pressed_rect: None,
            ripples: Vec::with_capacity(8),
            hover_x: -100.0,
            hover_y: -100.0,
            cursor_inside: false,
            hover_since: None,
            leave_since: None,
            last_interaction: Instant::now(),
            retracted: false,
            tuck_anim_start: None,
            scroll_y: 0.0,
            hit_regions: Vec::with_capacity(80),
            active_slider: None,
            fullscreen_hidden: false,
            hud_until: None,
            hud_label: String::new(),
            hud_value: 50,
            toast_banner: None,
            clip_toast: None,
            screenshot_pill: None,
            screenshot_expanded: false,
            pulse_banner: None,
            music_toast: None,
            ambient_mood: AmbientMood::Calm,
            breath_phase: 0.0,
            expanded_notif_id: None,
            feedback_msg: None,
            timer_total_secs: 0,
            timer_end: None,
            media: MediaSnapshot::default(),
            spectrum: [0.0; 8],
            volume: VolumeState { level: 50, muted: false },
            mic: MicState { muted: false },
            brightness: 70,
            battery: BatteryInfo { percent: 100, charging: true, has_battery: false },
            wifi: WifiInfo { connected: false, ssid: String::new(), signal_pct: 0 },
            bt_batteries: Vec::new(),
            outputs: Vec::new(),
            inputs: Vec::new(),
            app_sessions: Vec::new(),
            privacy: PrivacyStatus { mic_active: false, mic_app: None, cam_active: false, cam_app: None },
            caffeine: CaffeineState { mode: "off".into(), remaining_secs: None },
            vitals: SystemVitals {
                cpu_pct: 0.0,
                mem_used_gb: 0.0,
                mem_total_gb: 16.0,
                mem_pct: 0.0,
                net_rx_kbps: 0.0,
                net_tx_kbps: 0.0,
            },
            health: None,
            storage_radar: None,
            storage_scanning: false,
            behind_back: None,
            behind_scanning: false,
            lan_drop: LanDropSnapshot::default(),
            update_state: UpdateState::Idle,
            update_notified_tag: None,
            notifs: NotificationsSnapshot {
                items: Vec::new(),
                unread: 0,
                win_listener_status: "unspecified".into(),
            },
            ai_usage: None,
            clips: Vec::new(),
            workspaces: Vec::new(),
            servers: Vec::new(),
            search_hits: Vec::new(),
            search_query: String::new(),
            search_filter: "all".into(),
            clip_query: String::new(),
            ws_name_input: String::new(),
            self_ram_mb: 18.0,
            startup_enabled: false,
            clock_time: ct,
            clock_24: c24,
            clock_date: cd,
            greeting_text: greet,
        }
    }

    pub fn motion(&self) -> Motion {
        Motion {
            style: self.prefs.motion_style,
            speed: self.prefs.motion_speed,
        }
    }

    pub fn palette(&self) -> Palette {
        Palette::build(self.prefs.theme, self.wallpaper_rgb, self.prefs.manual_accent)
    }

    pub fn spawn_ripple(&mut self, rect: RectF, clip_rad: f32, x: f32, y: f32, is_light: bool) {
        let dx = (x - rect.x).max(rect.x + rect.w - x);
        let dy = (y - rect.y).max(rect.y + rect.h - y);
        let max_r = (dx * dx + dy * dy).sqrt().max(24.0) * 1.15;
        let color = if is_light {
            Rgba::new(0.0, 0.0, 0.0, 0.14)
        } else {
            Rgba::new(1.0, 1.0, 1.0, 0.24)
        };
        self.ripples.push(ClickRipple {
            clip: rect,
            clip_rad,
            cx: x,
            cy: y,
            max_r,
            start: Instant::now(),
            dur: self.motion().bloom(),
            color,
        });
        if self.ripples.len() > 8 {
            self.ripples.remove(0);
        }
    }

    pub fn filtered_clips(&self) -> Vec<ClipItem> {
        self.clips
            .iter()
            .filter(|c| self.clip_filter.matches(&c.kind))
            .cloned()
            .collect()
    }

    pub fn has_live_activity(&self) -> bool {
        let now = Instant::now();
        self.media.is_playing
            || self.timer_end.map(|e| e > now).unwrap_or(false)
            || self.lan_drop.running
            || self.toast_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
            || self.clip_toast.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
            || self.screenshot_pill.as_ref().map(|s| s.until > now).unwrap_or(false)
            || self.pulse_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
            || self.music_toast.map(|t| t > now).unwrap_or(false)
            || self.hud_until.map(|t| t > now).unwrap_or(false)
            || self.privacy.mic_active
            || self.privacy.cam_active
    }

    pub fn dormant_dims_for(style: IdleStyle, active: bool) -> (f32, f32, f32, f32) {
        match style {
            IdleStyle::SlimBar => {
                if active {
                    (156.0, 7.0, 0.0, 3.5)
                } else {
                    (124.0, 6.0, 0.0, 3.0)
                }
            }
            IdleStyle::Notch => {
                if active {
                    (328.0, 38.0, 0.0, 19.0)
                } else {
                    (188.0, 32.0, 0.0, 16.0)
                }
            }
            IdleStyle::Island => {
                if active {
                    (328.0, 38.0, 8.0, 19.0)
                } else {
                    (188.0, 32.0, 8.0, 16.0)
                }
            }
        }
    }

    pub fn is_tucked(&self) -> bool {
        let now = Instant::now();
        let has_shot = self.screenshot_pill.as_ref().map(|s| s.until > now).unwrap_or(false);
        self.mode == ShellMode::Dormant
            && !has_shot
            && (!self.media.is_playing || self.prefs.hide_while_playing)
            && (self.prefs.idle_style == IdleStyle::SlimBar
                || (self.prefs.auto_retract_10s && self.retracted))
    }

    pub fn touch_interaction(&mut self) {
        self.last_interaction = Instant::now();
        self.retracted = false;
        self.tuck_anim_start = None;
    }

    /// Bespoke per-view Smooth proportions: each panel morphs cleanly into its own natural silhouette!
    pub fn target_dims(&self) -> (f32, f32, f32, f32) {
        let now = Instant::now();
        let has_toast = self.toast_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false);
        let has_clip = self.clip_toast.as_ref().map(|(_, t)| *t > now).unwrap_or(false);
        let has_shot = self.screenshot_pill.as_ref().map(|s| s.until > now).unwrap_or(false);
        let has_pulse = self.pulse_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false);
        let has_music_toast = self.music_toast.map(|t| t > now).unwrap_or(false);
        let has_hud = self.hud_until.map(|t| t > now).unwrap_or(false);
        let island_y: f32 = if self.prefs.idle_style == IdleStyle::Island { 8.0 } else { 0.0 };

        match self.mode {
            ShellMode::Dormant => {
                if has_shot {
                    if self.screenshot_expanded {
                        return (372.0, 268.0, 10.0, 22.0);
                    }
                    return (272.0, 50.0, island_y.max(6.0), 25.0);
                }
                if has_toast {
                    return (392.0, 54.0, island_y, 20.0);
                }
                if has_pulse {
                    return (384.0, 50.0, island_y, 20.0);
                }
                if has_music_toast {
                    return (360.0, 48.0, island_y, 20.0);
                }
                if has_clip {
                    return (320.0, 42.0, island_y, 20.0);
                }
                if has_hud {
                    return (276.0, 38.0, island_y.max(6.0), 19.0);
                }
                if self.media.is_playing && !self.prefs.hide_while_playing {
                    return (312.0, 34.0, island_y, 17.0);
                }
                if self.prefs.auto_retract_10s && self.retracted {
                    return Self::dormant_dims_for(IdleStyle::SlimBar, self.has_live_activity());
                }
                Self::dormant_dims_for(self.prefs.idle_style, self.has_live_activity())
            }
            ShellMode::Peek => (432.0, 112.0, 10.0, 26.0),
            ShellMode::Panel => match self.sub {
                SubView::Quick => (436.0, 506.0, 14.0, 26.0),
                SubView::Search => (640.0, 424.0, 14.0, 24.0),
                SubView::Volume => (560.0, 468.0, 14.0, 26.0),
                SubView::Wifi => (440.0, 286.0, 14.0, 26.0),
                SubView::Bluetooth => (460.0, 340.0, 14.0, 26.0),
                SubView::Settings => (692.0, 446.0, 14.0, 26.0),
                SubView::None => match self.tab {
                    Tab::Home => (668.0, 528.0, 14.0, 26.0),
                    Tab::Clipboard => (784.0, 486.0, 14.0, 26.0),
                    Tab::Drop => (684.0, 464.0, 14.0, 26.0),
                    Tab::Limits => (676.0, 444.0, 14.0, 26.0),
                    Tab::Health => (720.0, 478.0, 14.0, 26.0),
                    Tab::Workspaces => (716.0, 462.0, 14.0, 26.0),
                },
            },
        }
    }

    pub fn update_spring_targets(&mut self, now: Instant) {
        let (w, h, y, r) = self.target_dims();
        let growing = w >= self.w_spring.value - 2.0 && h >= self.h_spring.value - 2.0;
        let m = self.motion();
        let spec = if growing { m.panel() } else { m.retreat() };
        self.w_spring.go(now, w, spec);
        self.h_spring.go(now, h, spec);
        self.y_spring.go(now, y, spec);
        self.r_spring.go(now, r, spec);
    }

    pub fn step_springs(&mut self, dt: f32) -> bool {
        let now = Instant::now();
        self.update_spring_targets(now);
        let a = self.w_spring.tick(now);
        let b = self.h_spring.tick(now);
        let c = self.y_spring.tick(now);
        let d = self.r_spring.tick(now);
        let e = if self.tab_spring_init {
            self.tab_x_spring.tick(now)
        } else {
            false
        };
        let f = if self.tab_spring_init {
            self.tab_w_spring.tick(now)
        } else {
            false
        };
        self.ripples.retain(|rp| rp.progress(now).is_some());
        let has_ripples = !self.ripples.is_empty();
        let h = if self.tab_slide_x.abs() > 0.25 {
            self.tab_slide_x *= (-dt * 20.0).exp();
            true
        } else {
            self.tab_slide_x = 0.0;
            false
        };
        let i = if self.tab_wipe > 0.005 {
            self.tab_wipe = (self.tab_wipe - dt * 4.8).max(0.0);
            true
        } else {
            self.tab_wipe = 0.0;
            false
        };
        a || b || c || d || e || f || has_ripples || h || i
    }

    pub fn trigger_tab_transition(&mut self, dir: f32) {
        let d = if dir < 0.0 { -1.0 } else { 1.0 };
        self.tab_wipe_dir = d;
        self.tab_slide_x = d * 24.0;
        self.tab_wipe = 1.0;
    }

    pub fn pill_rect(&self) -> RectF {
        let w = self.w_spring.value;
        let h = self.h_spring.value;
        let x = (CANVAS_W - w) * 0.5;
        let y = self.y_spring.value;
        RectF::new(x, y, w, h)
    }

    pub fn timer_remaining_secs(&self) -> Option<u64> {
        let end = self.timer_end?;
        let now = Instant::now();
        if end > now {
            Some((end - now).as_secs())
        } else {
            None
        }
    }

    pub fn set_feedback(&mut self, msg: impl Into<String>) {
        self.feedback_msg = Some((msg.into(), Instant::now() + std::time::Duration::from_secs(2)));
    }
}

pub fn current_local_clock() -> (String, String) {
    let (ct, _, cd, _) = current_local_clock_full();
    (ct, cd)
}

pub fn current_local_clock_full() -> (String, String, String, String) {
    unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        let h24 = st.wHour;
        let ampm = if h24 >= 12 { "PM" } else { "AM" };
        let h12 = match h24 % 12 {
            0 => 12,
            v => v,
        };
        let dow = match st.wDayOfWeek {
            0 => "Sunday",
            1 => "Monday",
            2 => "Tuesday",
            3 => "Wednesday",
            4 => "Thursday",
            5 => "Friday",
            _ => "Saturday",
        };
        let mon = match st.wMonth {
            1 => "January",
            2 => "February",
            3 => "March",
            4 => "April",
            5 => "May",
            6 => "June",
            7 => "July",
            8 => "August",
            9 => "September",
            10 => "October",
            11 => "November",
            _ => "December",
        };
        let greet = match h24 {
            5..=11 => "Good morning",
            12..=17 => "Good afternoon",
            _ => "Good evening",
        };
        (
            format!("{:02}:{:02} {}", h12, st.wMinute, ampm),
            format!("{:02}:{:02}", h24, st.wMinute),
            format!("{}, {} {}", dow, mon, st.wDay),
            greet.to_string(),
        )
    }
}

pub fn relative_age(created_at: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(created_at);
    let diff = (now - created_at).max(0);
    if diff < 60 {
        "now".into()
    } else if diff < 3600 {
        format!("{} min", diff / 60)
    } else if diff < 86400 {
        format!("{}h", diff / 3600)
    } else {
        format!("{}d", diff / 86400)
    }
}

pub fn extract_otp(text: &str) -> Option<String> {
    let low = text.to_lowercase();
    let looks_like_otp = [
        "code", "otp", "pin", "verify", "verification", "passcode", "login", "2fa", "auth",
    ]
    .iter()
    .any(|k| low.contains(k));
    if !looks_like_otp {
        return None;
    }
    for tok in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-') {
        let digits: String = tok.chars().filter(|c| c.is_ascii_digit()).collect();
        if (4..=8).contains(&digits.len()) && tok.chars().all(|c| c.is_ascii_digit() || c == '-') {
            return Some(digits);
        }
    }
    None
}

pub fn extract_url(text: &str) -> Option<String> {
    for tok in text.split_whitespace() {
        let cleaned = tok.trim_matches(|c: char| {
            matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | '.' | ',' | '"' | '\'')
        });
        if cleaned.starts_with("https://") || cleaned.starts_with("http://") {
            return Some(cleaned.to_string());
        }
    }
    None
}

pub fn clip_smart_transform(kind: &str, content: &str) -> Option<(&'static str, String)> {
    let t = content.trim();
    match kind {
        "jwt" => {
            use base64::Engine;
            let parts: Vec<&str> = t.split('.').collect();
            if parts.len() == 3 {
                let payload = parts[1].replace('-', "+").replace('_', "/");
                let padded = match payload.len() % 4 {
                    2 => format!("{}==", payload),
                    3 => format!("{}=", payload),
                    _ => payload,
                };
                if let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(padded) {
                    if let Ok(s) = String::from_utf8(raw) {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                            if let Ok(pretty) = serde_json::to_string_pretty(&v) {
                                return Some(("Decode JWT", pretty));
                            }
                        }
                        return Some(("Decode JWT", s));
                    }
                }
            }
            None
        }
        "json" => serde_json::from_str::<serde_json::Value>(t)
            .ok()
            .and_then(|v| serde_json::to_string_pretty(&v).ok())
            .map(|p| ("Format JSON", p)),
        "timestamp" => {
            let n: i64 = t.parse().ok()?;
            let secs = if t.len() == 13 { n / 1000 } else { n };
            let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
            let diff = now - secs;
            let rel = if diff.abs() < 60 {
                format!("{}s ago", diff)
            } else if diff.abs() < 3600 {
                format!("{}m ago", diff / 60)
            } else if diff.abs() < 86400 {
                format!("{}h ago", diff / 3600)
            } else {
                format!("{}d ago", diff / 86400)
            };
            Some(("Unix Time", format!("{} ({})", secs, rel)))
        }
        "url" => {
            if let Some((base, qs)) = t.split_once('?') {
                let kept: Vec<&str> = qs
                    .split('&')
                    .filter(|kv| {
                        let k = kv.split('=').next().unwrap_or("").to_lowercase();
                        !k.starts_with("utm_")
                            && !matches!(k.as_str(), "fbclid" | "gclid" | "si" | "ref" | "mc_cid")
                    })
                    .collect();
                let cleaned = if kept.is_empty() {
                    base.to_string()
                } else {
                    format!("{}?{}", base, kept.join("&"))
                };
                if cleaned != t {
                    return Some(("Clean URL", cleaned));
                }
            }
            None
        }
        _ => None,
    }
}

pub fn eval_quick_calc(input: &str) -> Option<String> {
    let s = input.trim().strip_prefix('=').unwrap_or(input.trim()).trim();
    if s.is_empty() || !s.chars().any(|c| matches!(c, '+' | '-' | '*' | '/')) {
        return None;
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '*' | '/' | '.' | '(' | ')' | ' '))
    {
        return None;
    }
    let tokens = tokenize_expr(s)?;
    let mut pos = 0;
    let val = parse_add(&tokens, &mut pos)?;
    if pos != tokens.len() || !val.is_finite() {
        return None;
    }
    if (val - val.round()).abs() < 1e-9 {
        Some(format!("{}", val.round() as i64))
    } else {
        Some(
            format!("{:.4}", val)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string(),
        )
    }
}

#[derive(Debug, Clone, Copy)]
enum Tok {
    Num(f64),
    Op(char),
}

fn tokenize_expr(s: &str) -> Option<Vec<Tok>> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b' ' {
            i += 1;
            continue;
        }
        if b[i].is_ascii_digit() || b[i] == b'.' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            let v: f64 = s[start..i].parse().ok()?;
            out.push(Tok::Num(v));
        } else {
            out.push(Tok::Op(b[i] as char));
            i += 1;
        }
    }
    Some(out)
}

fn parse_add(toks: &[Tok], pos: &mut usize) -> Option<f64> {
    let mut lhs = parse_mul(toks, pos)?;
    while let Some(Tok::Op(c @ ('+' | '-'))) = toks.get(*pos) {
        *pos += 1;
        let rhs = parse_mul(toks, pos)?;
        lhs = if *c == '+' { lhs + rhs } else { lhs - rhs };
    }
    Some(lhs)
}

fn parse_mul(toks: &[Tok], pos: &mut usize) -> Option<f64> {
    let mut lhs = parse_atom(toks, pos)?;
    while let Some(Tok::Op(c @ ('*' | '/'))) = toks.get(*pos) {
        *pos += 1;
        let rhs = parse_atom(toks, pos)?;
        lhs = if *c == '*' { lhs * rhs } else { lhs / rhs };
    }
    Some(lhs)
}

fn parse_atom(toks: &[Tok], pos: &mut usize) -> Option<f64> {
    match toks.get(*pos)? {
        Tok::Num(v) => {
            *pos += 1;
            Some(*v)
        }
        Tok::Op('-') => {
            *pos += 1;
            Some(-parse_atom(toks, pos)?)
        }
        Tok::Op('(') => {
            *pos += 1;
            let v = parse_add(toks, pos)?;
            if matches!(toks.get(*pos), Some(Tok::Op(')'))) {
                *pos += 1;
                Some(v)
            } else {
                None
            }
        }
        _ => None,
    }
}
