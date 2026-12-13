// timeline.js — Single source of truth for Kuro Dark Tech Keynote trailer (36.0s, 120 BPM, 24 fps)
export const BPM = 120;
export const BEAT = 60 / BPM; // 0.5 s
export const BAR = BEAT * 4;  // 2.0 s
export const DUR = 38.0;
export const ACCENT = '#34D399'; // Kuro Emerald-Mint

export const T = {
  macroStart: 0.0,
  stormStart: 2.0,
  stormPeak: 6.5,
  freezeStart: 10.0,
  jCutShimmer: 10.75,
  bladeDrop: 11.0,
  collapseStart: 11.35,
  collapseEnd: 13.6,
  num1: 14.0,     // 2.0 MB (2.45s hold)
  num2: 16.45,    // 0      (2.30s hold)
  num3: 18.75,    // 44 MB  (2.40s hold)
  mediaStart: 21.15,
  pulsesStart: 24.4,
  pulse1: 24.55,  // WI-FI 48%
  pulse2: 25.55,  // MIC ACTIVE · MUTE
  pulse3: 26.55,  // DOWNLOAD READY · REVEAL
  clarityStart: 27.9,
  layoutSnap: 29.4,
  putAwayStart: 31.9,
  tuckStart: 33.3,
  heroStart: 33.7,
  end: DUR,
};

// Bottom-center keynote caption toasts (never over giant numbers or final hero title)
export const CUES = [
  { t0: 0.4,  t1: 3.4,  text: 'Most desktop utilities embed an entire browser.' },
  { t0: 4.0,  t1: 8.6,  text: 'Eight background processes. Over 600 MB of RAM.' },
  { t0: 11.6, t1: 13.8, text: 'Meet Kuro. Compiled straight to Direct2D.' },
  { t0: 21.2, t1: 24.1, text: 'Wakes on hover. Pulses with your audio.' },
  { t0: 24.6, t1: 27.7, text: 'Real-time Wi-Fi, privacy, and download pulses.' },
  { t0: 28.1, t1: 31.6, text: 'Storage Radar, privacy audit, and 1-click layouts.' },
];

// Deterministic WebView2 process cards for the Bloat Storm (48 items)
const PROC_NAMES = [
  'msedgewebview2.exe (Renderer)',
  'msedgewebview2.exe (GPU)',
  'msedgewebview2.exe (Utility)',
  'msedgewebview2.exe (Network)',
  'msedgewebview2.exe (Audio)',
  'electron_helper.exe (V8)',
  'webview_broker.exe (IPC)',
  'chromium_crashpad.exe',
];
const RAM_MB = [118, 94, 86, 72, 64, 58, 49, 41];

export function buildStormCards() {
  const cards = [];
  // Card 0 is the hero macro card at center
  cards.push({
    id: 0,
    tSpawn: 0.15,
    name: 'msedgewebview2.exe',
    sub: 'Renderer · GPU · Utility',
    mb: 84,
    x: 960,
    y: 540,
    z: 0.0,
    rot: 0,
    badge: '1',
    stream: 0,
  });
  // Cards 1..47 spawn on accelerating grid from 2.0s to 9.4s
  let seed = 1337;
  const rnd = () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 4294967296;
  };
  for (let i = 1; i < 48; i++) {
    const u = (i - 1) / 46;
    const tSpawn = 2.0 + Math.pow(u, 0.72) * 7.25;
    const angle = i * 2.399963 + rnd() * 0.35; // golden angle spiral spread
    const rad = 180 + Math.sqrt(u) * 760;
    const x = 960 + Math.cos(angle) * rad * 1.28;
    const y = 540 + Math.sin(angle) * rad * 0.72;
    const z = (rnd() - 0.42) * 0.42;
    const rot = (rnd() - 0.5) * 0.16;
    const idx = i % PROC_NAMES.length;
    cards.push({
      id: i,
      tSpawn,
      name: PROC_NAMES[idx],
      sub: `PID ${4120 + i * 37} · High Memory`,
      mb: RAM_MB[idx] + Math.floor(rnd() * 24),
      x,
      y,
      z,
      rot,
      badge: i % 3 === 0 ? `${Math.floor(12 + rnd() * 88)}` : null,
      stream: i % 3,
    });
  }
  return cards;
}

export const STORM_CARDS = buildStormCards();

// Event table shared with mix.py for exact frame-locked foley
export function buildEvents() {
  const ev = [];
  ev.push({ t: 0.15, type: 'macro_pop' });
  for (let i = 1; i < STORM_CARDS.length; i++) {
    const c = STORM_CARDS[i];
    const pan = Math.max(-0.85, Math.min(0.85, (c.x - 960) / 960));
    ev.push({ t: c.tSpawn, type: 'bloat_spawn', pan, idx: i });
  }
  ev.push({ t: T.freezeStart, type: 'freeze' });
  ev.push({ t: T.jCutShimmer, type: 'jcut_shimmer' });
  ev.push({ t: T.bladeDrop, type: 'blade_hit' });
  ev.push({ t: T.collapseStart, type: 'collapse_whoosh' });
  for (let i = 0; i < 16; i++) {
    ev.push({ t: T.collapseStart + 0.25 + i * 0.085, type: 'snap_chime', idx: i });
  }
  // Number scrambles + locks
  [T.num1, T.num2, T.num3].forEach((t0, idx) => {
    ev.push({ t: t0, type: 'num_scramble', idx });
    ev.push({ t: t0 + 0.36, type: 'num_lock', idx });
  });
  ev.push({ t: T.mediaStart, type: 'panel_expand' });
  ev.push({ t: T.pulse1, type: 'pulse_pop', pan: -0.45, idx: 0 });
  ev.push({ t: T.pulse2, type: 'pulse_pop', pan: 0.0, idx: 1 });
  ev.push({ t: T.pulse3, type: 'pulse_pop', pan: 0.45, idx: 2 });
  ev.push({ t: T.clarityStart, type: 'panel_expand' });
  ev.push({ t: T.layoutSnap, type: 'layout_snap' });
  ev.push({ t: T.putAwayStart, type: 'retract_tick', idx: 0 });
  ev.push({ t: T.putAwayStart + 0.45, type: 'retract_tick', idx: 1 });
  ev.push({ t: T.putAwayStart + 0.9, type: 'retract_tick', idx: 2 });
  ev.push({ t: T.tuckStart, type: 'tuck_shimmer' });
  ev.push({ t: T.heroStart, type: 'hero_sweep' });
  return ev;
}
