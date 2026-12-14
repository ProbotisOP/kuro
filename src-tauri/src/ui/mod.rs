pub mod backdrop;
pub mod d2d;
pub mod glyphs;
pub mod liquid_glass;
pub mod render;

use crate::lan_drop::LanDropSnapshot;
use crate::updater::UpdateState;
use crate::ai_usage::AiUsageSnapshot;
use crate::audio::{AppAudioSession, AudioDevice, MicState, VolumeState};
use crate::clipboard::{ClipCaptureEvent, ClipItem};
use crate::media::MediaSnapshot;
use crate::notifications::{NotificationItem, NotificationsSnapshot};
use crate::pulse::{AmbientMood, PulseAction, PulseAlert};
use crate::radar::{BehindBackReport, StorageRadarReport};
use crate::system::{
    BatteryInfo, BluetoothBattery, CaffeineState, DevServer, HealthReport, PrivacyStatus,
    SearchHit, SystemVitals, WifiInfo,
};
use crate::workspaces::WorkspacePreset;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const CANVAS_W: f32 = 720.0;
pub const CANVAS_H: f32 = 420.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfaceTheme {
    Obsidian,
    Glass,
    Light,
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
    Drop,
    Limits,
    Health,
    Clipboard,
    Workspaces,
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
    pub saved_commands: Vec<(String, String)>,
}

impl Default for UserPrefs {
    fn default() -> Self {
        Self {
            theme: SurfaceTheme::Obsidian,
            idle_style: IdleStyle::Notch,
            auto_hide_fullscreen: true,
            hover_to_peek: true,
            auto_retract_10s: true,
            live_pulses: true,
            hide_while_playing: false,
            position: BarPosition::Center,
            saved_commands: vec![
                ("Flush DNS".into(), "ipconfig /flushdns".into()),
                ("Git Status".into(), "git status -sb".into()),
                ("Open Terminal".into(), "wt.exe".into()),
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

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Rgba,
    pub bg_card: Rgba,
    pub bg_card_hover: Rgba,
    pub bg_chip: Rgba,
    pub border: Rgba,
    pub rim_top: Rgba,
    pub ink: Rgba,
    pub ink_muted: Rgba,
    pub ink_dim: Rgba,
    pub accent: Rgba,
    pub green: Rgba,
    pub amber: Rgba,
    pub red: Rgba,
    pub blue: Rgba,
    pub purple: Rgba,
    pub is_light: bool,
    pub is_glass: bool,
}

impl Palette {
    pub fn for_theme(theme: SurfaceTheme, media_rgb: [u8; 3]) -> Self {
        let accent = if media_rgb[0] as u16 + media_rgb[1] as u16 + media_rgb[2] as u16 > 60 {
            Rgba::from_rgb(
                media_rgb[0].max(70),
                media_rgb[1].max(70),
                media_rgb[2].max(70),
                1.0,
            )
        } else {
            Rgba::from_rgb(56, 189, 248, 1.0)
        };
        match theme {
            SurfaceTheme::Obsidian => Self {
                // Pure neutral Smoked Obsidian glass (adapted from ChalzDock aesthetic)
                bg: Rgba::new(0.055, 0.058, 0.064, 0.94),
                bg_card: Rgba::new(0.095, 0.100, 0.115, 0.86),
                bg_card_hover: Rgba::new(0.145, 0.152, 0.172, 0.94),
                bg_chip: Rgba::new(0.16, 0.17, 0.20, 0.84),
                border: Rgba::new(1.0, 1.0, 1.0, 0.14),
                rim_top: Rgba::new(1.0, 1.0, 1.0, 0.28),
                ink: Rgba::from_rgb(246, 248, 252, 1.0),
                ink_muted: Rgba::from_rgb(168, 174, 188, 1.0),
                ink_dim: Rgba::from_rgb(118, 124, 138, 1.0),
                accent,
                green: Rgba::from_rgb(52, 211, 153, 1.0),
                amber: Rgba::from_rgb(251, 191, 36, 1.0),
                red: Rgba::from_rgb(248, 113, 113, 1.0),
                blue: Rgba::from_rgb(96, 165, 250, 1.0),
                purple: Rgba::from_rgb(167, 139, 250, 1.0),
                is_light: false,
                is_glass: false,
            },
            SurfaceTheme::Glass => Self {
                // Optical Liquid Glass (HLSL Snell refraction + frosted inner bento cards)
                bg: Rgba::new(0.06, 0.085, 0.135, 0.44),
                bg_card: Rgba::new(0.05, 0.07, 0.11, 0.34),
                bg_card_hover: Rgba::new(1.0, 1.0, 1.0, 0.15),
                bg_chip: Rgba::new(1.0, 1.0, 1.0, 0.14),
                border: Rgba::new(1.0, 1.0, 1.0, 0.30),
                rim_top: Rgba::new(1.0, 1.0, 1.0, 0.62),
                ink: Rgba::from_rgb(252, 253, 255, 1.0),
                ink_muted: Rgba::from_rgb(212, 222, 238, 0.96),
                ink_dim: Rgba::from_rgb(166, 180, 202, 0.88),
                accent,
                green: Rgba::from_rgb(52, 211, 153, 1.0),
                amber: Rgba::from_rgb(251, 191, 36, 1.0),
                red: Rgba::from_rgb(251, 113, 133, 1.0),
                blue: Rgba::from_rgb(108, 180, 255, 1.0),
                purple: Rgba::from_rgb(192, 160, 255, 1.0),
                is_light: false,
                is_glass: true,
            },
            SurfaceTheme::Light => Self {
                bg: Rgba::from_rgb(245, 246, 250, 0.95),
                bg_card: Rgba::from_rgb(255, 255, 255, 0.96),
                bg_card_hover: Rgba::from_rgb(236, 239, 246, 0.98),
                bg_chip: Rgba::from_rgb(228, 232, 241, 0.95),
                border: Rgba::new(0.06, 0.08, 0.14, 0.12),
                rim_top: Rgba::new(1.0, 1.0, 1.0, 0.9),
                ink: Rgba::from_rgb(17, 20, 28, 1.0),
                ink_muted: Rgba::from_rgb(86, 94, 110, 1.0),
                ink_dim: Rgba::from_rgb(128, 136, 152, 1.0),
                accent: Rgba::from_rgb(14, 132, 212, 1.0),
                green: Rgba::from_rgb(16, 163, 110, 1.0),
                amber: Rgba::from_rgb(217, 130, 16, 1.0),
                red: Rgba::from_rgb(220, 53, 69, 1.0),
                blue: Rgba::from_rgb(37, 99, 235, 1.0),
                purple: Rgba::from_rgb(124, 58, 237, 1.0),
                is_light: true,
                is_glass: false,
            },
        }
    }
}

/// Critically damped spring (zero bounce overshoot, smooth 120Hz settle)
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub vel: f32,
}

impl Spring {
    pub fn new(initial: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            vel: 0.0,
        }
    }

    pub fn set(&mut self, target: f32) {
        self.target = target;
    }

    pub fn snap(&mut self, v: f32) {
        self.value = v;
        self.target = v;
        self.vel = 0.0;
    }

    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.001, 0.033);
        let k = 580.0f32;
        let d = 48.2f32; // >= 2*sqrt(k) -> snappy critically damped 120Hz settle
        let force = (self.target - self.value) * k - self.vel * d;
        self.vel += force * dt;
        self.value += self.vel * dt;
        if (self.target - self.value).abs() < 0.25 && self.vel.abs() < 1.5 {
            self.value = self.target;
            self.vel = 0.0;
            false
        } else {
            true
        }
    }
}

#[derive(Debug, Clone, Copy)]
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
}

#[derive(Debug, Clone)]
pub enum Action {
    ExpandPanel,
    CollapseDormant,
    SelectTab(Tab),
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
    RemoveDropItem(String),
    ClearDropItems,
    OpenDropFolder,
    PushTestNotif,
    CopyText(String),
    OpenExternal(String),
    RevealInExplorer(String),
    ToggleNotifExpand(String),
    OpenToastNotif(String),
    SnoozeNotif { id: String, mins: u64 },
    DismissNotif(String),
    ClearNotifs,
    RefreshAiUsage,
    SelectHealthMode(HealthMode),
    RefreshHealth,
    RefreshStorageRadar,
    RefreshBehindBack,
    EndAppProcess(String),
    ToggleMic,
    SetCaffeine(String),
    PasteClip { content: String, plain: bool },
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
}

pub struct UiState {
    pub mode: ShellMode,
    pub tab: Tab,
    pub health_mode: HealthMode,
    pub sub: SubView,
    pub focus: FocusInput,
    pub prefs: UserPrefs,

    pub w_spring: Spring,
    pub h_spring: Spring,
    pub y_spring: Spring,
    pub r_spring: Spring,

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
    pub pulse_banner: Option<(PulseAlert, Instant)>,
    pub music_toast: Option<Instant>,
    pub ambient_mood: AmbientMood,
    pub breath_phase: f32,
    pub expanded_notif_id: Option<String>,
    pub feedback_msg: Option<(String, Instant)>,

    // Countdown timer
    pub timer_total_secs: u64,
    pub timer_end: Option<Instant>,

    // Live data snapshots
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

    // Interactive text inputs
    pub search_query: String,
    pub search_filter: String,
    pub clip_query: String,
    pub ws_name_input: String,
    pub self_ram_mb: f32,
    pub startup_enabled: bool,
    pub clock_time: String,
    pub clock_date: String,
}

#[derive(Debug, Clone, Copy)]
pub enum SliderKind {
    MasterVolume,
    Brightness,
    MediaSeek,
    AppVolume(u32),
}

impl UiState {
    pub fn new(prefs: UserPrefs) -> Self {
        let (dw, dh, dy, dr) = Self::dormant_dims_for(prefs.idle_style, false);
        let (ct, cd) = current_local_clock();
        Self {
            mode: ShellMode::Dormant,
            tab: Tab::Home,
            health_mode: HealthMode::Vitals,
            sub: SubView::None,
            focus: FocusInput::None,
            prefs,
            w_spring: Spring::new(dw),
            h_spring: Spring::new(dh),
            y_spring: Spring::new(dy),
            r_spring: Spring::new(dr),
            hover_x: -100.0,
            hover_y: -100.0,
            cursor_inside: false,
            hover_since: None,
            leave_since: None,
            last_interaction: Instant::now(),
            retracted: false,
            tuck_anim_start: None,
            scroll_y: 0.0,
            hit_regions: Vec::with_capacity(64),
            active_slider: None,
            fullscreen_hidden: false,
            hud_until: None,
            hud_label: String::new(),
            hud_value: 50,
            toast_banner: None,
            clip_toast: None,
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
            volume: VolumeState {
                level: 50,
                muted: false,
            },
            mic: MicState { muted: false },
            brightness: 70,
            battery: BatteryInfo {
                percent: 100,
                charging: true,
                has_battery: false,
            },
            wifi: WifiInfo {
                connected: false,
                ssid: String::new(),
                signal_pct: 0,
            },
            bt_batteries: Vec::new(),
            outputs: Vec::new(),
            inputs: Vec::new(),
            app_sessions: Vec::new(),
            privacy: PrivacyStatus {
                mic_active: false,
                mic_app: None,
                cam_active: false,
                cam_app: None,
            },
            caffeine: CaffeineState {
                mode: "off".into(),
                remaining_secs: None,
            },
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
            clock_date: cd,
        }
    }

    pub fn has_live_activity(&self) -> bool {
        let now = Instant::now();
        self.media.is_playing
            || self.timer_end.map(|e| e > now).unwrap_or(false)
            || self.lan_drop.running
            || self.toast_banner.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
            || self.clip_toast.as_ref().map(|(_, t)| *t > now).unwrap_or(false)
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
                    (152.0, 7.0, 0.0, 3.5)
                } else {
                    (124.0, 6.0, 0.0, 3.0)
                }
            }
            IdleStyle::Notch => {
                if active {
                    (304.0, 32.0, 0.0, 15.0)
                } else {
                    (164.0, 26.0, 0.0, 13.0)
                }
            }
            IdleStyle::Island => {
                if active {
                    (304.0, 32.0, 6.0, 16.0)
                } else {
                    (164.0, 26.0, 6.0, 13.0)
                }
            }
        }
    }

    pub fn is_tucked(&self) -> bool {
        self.mode == ShellMode::Dormant
            && (!self.media.is_playing || self.prefs.hide_while_playing)
            && (self.prefs.idle_style == IdleStyle::SlimBar
                || (self.prefs.auto_retract_10s && self.retracted))
    }

    pub fn touch_interaction(&mut self) {
        self.last_interaction = Instant::now();
        self.retracted = false;
        self.tuck_anim_start = None;
    }

    pub fn target_dims(&self) -> (f32, f32, f32, f32) {
        let now = Instant::now();
        let has_toast = self
            .toast_banner
            .as_ref()
            .map(|(_, t)| *t > now)
            .unwrap_or(false);
        let has_clip = self
            .clip_toast
            .as_ref()
            .map(|(_, t)| *t > now)
            .unwrap_or(false);
        let has_pulse = self
            .pulse_banner
            .as_ref()
            .map(|(_, t)| *t > now)
            .unwrap_or(false);
        let has_music_toast = self.music_toast.map(|t| t > now).unwrap_or(false);
        let has_hud = self.hud_until.map(|t| t > now).unwrap_or(false);
        match self.mode {
            ShellMode::Dormant => {
                if has_toast {
                    let y = if self.prefs.idle_style == IdleStyle::Island { 6.0 } else { 0.0 };
                    return (376.0, 50.0, y, 16.0);
                }
                if has_pulse {
                    let y = if self.prefs.idle_style == IdleStyle::Island { 6.0 } else { 0.0 };
                    return (372.0, 46.0, y, 16.0);
                }
                if has_music_toast {
                    let y = if self.prefs.idle_style == IdleStyle::Island { 6.0 } else { 0.0 };
                    return (356.0, 46.0, y, 16.0);
                }
                if has_clip {
                    let y = if self.prefs.idle_style == IdleStyle::Island { 6.0 } else { 0.0 };
                    return (312.0, 38.0, y, 16.0);
                }
                if has_hud {
                    let y = if self.prefs.idle_style == IdleStyle::Island { 6.0 } else { 0.0 };
                    return (252.0, 32.0, y, 15.0);
                }
                // Keep compact Now Playing Dynamic Island visible while playing unless user enabled hide_while_playing
                if self.media.is_playing && !self.prefs.hide_while_playing {
                    let y = if self.prefs.idle_style == IdleStyle::Island { 6.0 } else { 0.0 };
                    return (304.0, 32.0, y, 15.0);
                }
                if self.prefs.auto_retract_10s && self.retracted {
                    return Self::dormant_dims_for(IdleStyle::SlimBar, self.has_live_activity());
                }
                Self::dormant_dims_for(self.prefs.idle_style, self.has_live_activity())
            }
            ShellMode::Peek => {
                let y = if self.prefs.idle_style == IdleStyle::Island { 6.0 } else { 0.0 };
                (396.0, 94.0, y, 22.0)
            }
            ShellMode::Panel => {
                let y = if self.prefs.idle_style == IdleStyle::Island { 6.0 } else { 0.0 };
                (636.0, 368.0, y, 24.0)
            }
        }
    }

    pub fn update_spring_targets(&mut self) {
        let (w, h, y, r) = self.target_dims();
        self.w_spring.set(w);
        self.h_spring.set(h);
        self.y_spring.set(y);
        self.r_spring.set(r);
    }

    pub fn step_springs(&mut self, dt: f32) -> bool {
        self.update_spring_targets();
        let a = self.w_spring.step(dt);
        let b = self.h_spring.step(dt);
        let c = self.y_spring.step(dt);
        let d = self.r_spring.step(dt);
        a || b || c || d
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
    unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        let h24 = st.wHour;
        let ampm = if h24 >= 12 { "PM" } else { "AM" };
        let h12 = match h24 % 12 {
            0 => 12,
            v => v,
        };
        let dow = match st.wDayOfWeek {
            0 => "Sun",
            1 => "Mon",
            2 => "Tue",
            3 => "Wed",
            4 => "Thu",
            5 => "Fri",
            _ => "Sat",
        };
        let mon = match st.wMonth {
            1 => "Jan",
            2 => "Feb",
            3 => "Mar",
            4 => "Apr",
            5 => "May",
            6 => "Jun",
            7 => "Jul",
            8 => "Aug",
            9 => "Sep",
            10 => "Oct",
            11 => "Nov",
            _ => "Dec",
        };
        (
            format!("{:02}:{:02} {}", h12, st.wMinute, ampm),
            format!("{}, {} {}", dow, st.wDay, mon),
        )
    }
}

pub fn extract_otp(text: &str) -> Option<String> {
    let low = text.to_lowercase();
    let looks_like_otp = ["code", "otp", "pin", "verify", "verification", "passcode", "login", "2fa", "auth"]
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
        let cleaned = tok.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | '.' | ',' | '"' | '\''));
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
                        !k.starts_with("utm_") && !matches!(k.as_str(), "fbclid" | "gclid" | "si" | "ref" | "mc_cid")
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

/// Safe mini arithmetic evaluator for inline Search calculator (e.g. `= 42*1.15` or `1200 / 8`)
pub fn eval_quick_calc(input: &str) -> Option<String> {
    let s = input.trim().strip_prefix('=').unwrap_or(input.trim()).trim();
    if s.is_empty() || !s.chars().any(|c| matches!(c, '+' | '-' | '*' | '/')) {
        return None;
    }
    if !s.chars().all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '*' | '/' | '.' | '(' | ')' | ' ')) {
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
        Some(format!("{:.4}", val).trim_end_matches('0').trim_end_matches('.').to_string())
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
