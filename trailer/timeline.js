// timeline.js — Kuro New UI Showcase Demo (42.0s, 124 BPM, 1920x1080)
export const BPM = 124;
export const BEAT = 60 / BPM; // 0.48387s
export const BAR = BEAT * 4;  // 1.9355s
export const DUR = 42.0;

export const T = {
  introStart: 0.0,
  islandAppear: 1.95,
  mediaWake: 3.10,
  peekHover: 4.35,

  homeClick: 5.80,
  otpIn: 9.20,
  otpCopy: 10.35,

  quickOpen: 11.60,
  brightDrag0: 13.00,
  brightDrag1: 14.35,
  volDrag0: 14.85,
  volDrag1: 15.95,
  shotClick: 16.75,

  shotFlyIn: 17.30,
  shotHover: 18.65,
  clipsOpen: 20.30,
  clipsDown: 22.15,

  dropOpen: 24.20,
  limitsOpen: 26.60,
  healthOpen: 28.80,
  workOpen: 31.00,
  workSnap: 32.00,
  searchOpen: 33.25,

  themeViolet: 34.80,
  themeEmerald: 35.95,
  themeLight: 37.10,
  retract: 38.65,
  finale: 39.25,
  end: DUR,
};

export const CUES = [
  { t0: 2.1,  t1: 5.5,  tag: 'DYNAMIC ISLAND',   key: null,            text: 'Lives quietly at the top of Windows 11. Wakes on hover.' },
  { t0: 6.0,  t1: 8.9,  tag: 'HOME',             key: 'Ctrl+Alt+Space', text: 'Media with live spectrum, focus timer, stash & inbox.' },
  { t0: 9.3,  t1: 11.4, tag: 'LIVE OTP',         key: null,            text: 'Verification codes surface automatically — 1-click copy.' },
  { t0: 11.8, t1: 16.5, tag: 'QUICK SETTINGS',   key: 'Ctrl+Alt+A',    text: 'Instant kernel brightness, volume, Wi-Fi & quick actions.' },
  { t0: 17.4, t1: 20.1, tag: 'SCREENSHOT PILL',  key: null,            text: 'Screenshots fly straight into the island. Hover to inspect.' },
  { t0: 20.5, t1: 24.0, tag: 'CLIPBOARD',        key: 'Ctrl+Alt+V',    text: 'Master-detail history for images, colours, links & files.' },
  { t0: 24.3, t1: 26.4, tag: 'LAN DROP',         key: null,            text: 'PC ↔ Phone QR transfer over local Wi-Fi. Zero cloud.' },
  { t0: 26.7, t1: 28.6, tag: 'AI LIMITS',        key: null,            text: 'Live local quota rings & spend for Claude, Codex & more.' },
  { t0: 28.9, t1: 30.8, tag: 'SYSTEM HEALTH',    key: null,            text: 'CPU, RAM & storage gauges, heavy app killer & privacy audit.' },
  { t0: 31.1, t1: 33.1, tag: 'WORKSPACES',       key: null,            text: '1-click window snaps, saved layouts & local dev servers.' },
  { t0: 33.3, t1: 34.7, tag: 'SEARCH',           key: 'Ctrl+Alt+S',    text: 'Instant app & file search with inline calculator.' },
  { t0: 34.9, t1: 38.4, tag: 'ADAPTIVE GLASS',   key: null,            text: 'Harmonic glass palette adapts automatically to your wallpaper.' },
];

export function buildEvents() {
  return [
    { t: 0.05,          type: 'intro_bloom' },
    { t: T.islandAppear,type: 'pill_pop' },
    { t: T.mediaWake,   type: 'pill_morph' },
    { t: T.peekHover,   type: 'hover_wake' },
    { t: T.homeClick,   type: 'click_open' },
    { t: T.otpIn,       type: 'otp_ping' },
    { t: T.otpCopy,     type: 'click_confirm' },
    { t: T.quickOpen,   type: 'click_open' },
    { t: T.brightDrag0, type: 'slider_sweep', dur: 1.25 },
    { t: T.volDrag0,    type: 'slider_sweep', dur: 1.0 },
    { t: T.shotClick,   type: 'shutter_click' },
    { t: T.shotFlyIn,   type: 'pill_morph' },
    { t: T.shotHover,   type: 'hover_wake' },
    { t: T.clipsOpen,   type: 'click_open' },
    { t: T.clipsDown,   type: 'key_tick' },
    { t: T.dropOpen,    type: 'tab_switch', idx: 0 },
    { t: T.limitsOpen,  type: 'tab_switch', idx: 1 },
    { t: T.healthOpen,  type: 'tab_switch', idx: 2 },
    { t: T.workOpen,    type: 'tab_switch', idx: 3 },
    { t: T.workSnap,    type: 'layout_snap' },
    { t: T.searchOpen,  type: 'key_tick' },
    { t: T.themeEmerald,type: 'theme_shift', idx: 0 },
    { t: T.themeLight,  type: 'theme_shift', idx: 1 },
    { t: T.retract,     type: 'tuck_shimmer' },
    { t: T.finale,      type: 'finale_chime' },
  ];
}
