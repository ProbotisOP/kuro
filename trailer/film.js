// film.js — Jaw-dropping 1920x1080 motion-graphics showcase using REAL GPU-rendered Kuro UI assets
import { T, CUES, DUR } from './timeline.js';

const W = 1920;
const H = 1080;
const CANVAS_W = 840;
const CANVAS_H = 580;
const TAU = Math.PI * 2;

let A = {};
export function setAssets(assets) { A = { ...A, ...assets }; }

// ─── Math & Spring Easing Helpers ───
const clamp = (v, lo = 0, hi = 1) => (v < lo ? lo : v > hi ? hi : v);
const lerp = (a, b, t) => a + (b - a) * t;
const seg = (t, a, b) => clamp((t - a) / (b - a));
const eo = (u) => 1 - Math.pow(1 - clamp(u), 3);
const eio = (u) => { u = clamp(u); return u < 0.5 ? 4 * u * u * u : 1 - Math.pow(-2 * u + 2, 3) / 2; };
const springOut = (u, w = 13.5, z = 0.72) => {
  u = clamp(u);
  if (u <= 0) return 0;
  if (u >= 1) return 1;
  const wd = w * Math.sqrt(1 - z * z);
  const e = Math.exp(-z * w * u);
  return 1 - e * (Math.cos(wd * u) + (z * w / wd) * Math.sin(wd * u));
};
const mixRgb = (a, b, t) => [
  Math.round(lerp(a[0], b[0], t)),
  Math.round(lerp(a[1], b[1], t)),
  Math.round(lerp(a[2], b[2], t)),
];
const rgbStr = (c, alpha = 1) => `rgba(${c[0]},${c[1]},${c[2]},${alpha})`;

function fnt(size, weight = 500, fam = 'sans') {
  const family = fam === 'tight' ? "'InterTight', 'Inter', sans-serif"
    : fam === 'mono' ? "'JBMono', monospace"
    : "'Inter', sans-serif";
  return `${weight} ${size}px ${family}`;
}

export function getTexts(t) {
  const out = [];
  for (const c of CUES) {
    if (t >= c.t0 && t <= c.t1) out.push(c.text);
  }
  return out;
}

// ─── Wallpaper Themes (Violet Dark, Emerald Aurora, Pastel Daylight) ───
const WALLS = {
  violet: {
    bg: [12, 13, 24],
    blobs: [
      { c: [58, 72, 232],  x: 0.16, y: 0.34, r: 0.56 },
      { c: [158, 74, 224], x: 0.56, y: 0.22, r: 0.52 },
      { c: [222, 108, 138],x: 0.86, y: 0.58, r: 0.50 },
      { c: [38, 106, 218], x: 0.34, y: 0.84, r: 0.48 },
    ],
    accent: [139, 124, 246],
    light: false,
  },
  emerald: {
    bg: [7, 20, 18],
    blobs: [
      { c: [16, 152, 118], x: 0.20, y: 0.30, r: 0.56 },
      { c: [45, 212, 160], x: 0.58, y: 0.24, r: 0.50 },
      { c: [14, 116, 144], x: 0.84, y: 0.62, r: 0.52 },
      { c: [22, 101, 90],  x: 0.32, y: 0.82, r: 0.48 },
    ],
    accent: [52, 211, 153],
    light: false,
  },
  light: {
    bg: [236, 232, 246],
    blobs: [
      { c: [252, 200, 184], x: 0.18, y: 0.28, r: 0.58 },
      { c: [204, 214, 255], x: 0.78, y: 0.28, r: 0.56 },
      { c: [246, 198, 226], x: 0.74, y: 0.82, r: 0.54 },
      { c: [212, 236, 252], x: 0.24, y: 0.84, r: 0.50 },
    ],
    accent: [108, 92, 231],
    light: true,
  },
};

function wallStateAt(t) {
  if (t < T.themeEmerald) {
    return { cur: WALLS.violet, next: WALLS.violet, mix: 0 };
  }
  if (t < T.themeLight) {
    return { cur: WALLS.violet, next: WALLS.emerald, mix: eio(seg(t, T.themeEmerald, T.themeEmerald + 0.65)) };
  }
  if (t < T.retract) {
    return { cur: WALLS.emerald, next: WALLS.light, mix: eio(seg(t, T.themeLight, T.themeLight + 0.65)) };
  }
  const backDark = eio(seg(t, T.retract, T.finale + 0.35));
  return { cur: WALLS.light, next: WALLS.violet, mix: backDark };
}

function drawWallpaper(g, t, dimAmount = 0) {
  const { cur, next, mix } = wallStateAt(t);
  const bg = mixRgb(cur.bg, next.bg, mix);
  g.fillStyle = rgbStr(bg, 1);
  g.fillRect(0, 0, W, H);

  // Drifting silk mesh gradient blobs
  for (let i = 0; i < 4; i++) {
    const ba = cur.blobs[i];
    const bb = next.blobs[i];
    const col = mixRgb(ba.c, bb.c, mix);
    const driftX = Math.sin(t * 0.34 + i * 1.7) * 0.055;
    const driftY = Math.cos(t * 0.29 + i * 2.1) * 0.045;
    const cx = (lerp(ba.x, bb.x, mix) + driftX) * W;
    const cy = (lerp(ba.y, bb.y, mix) + driftY) * H;
    const rad = lerp(ba.r, bb.r, mix) * W;
    const grad = g.createRadialGradient(cx, cy, rad * 0.04, cx, cy, rad);
    const peak = (cur.light && mix < 0.5) || (next.light && mix >= 0.5) ? 0.78 : 0.62;
    grad.addColorStop(0, rgbStr(col, peak));
    grad.addColorStop(0.55, rgbStr(col, peak * 0.34));
    grad.addColorStop(1, rgbStr(col, 0));
    g.fillStyle = grad;
    g.fillRect(0, 0, W, H);
  }

  // Subtle architectural micro-grid (Linear/Apple keynote texture)
  const isLight = mix < 0.5 ? cur.light : next.light;
  g.strokeStyle = isLight ? 'rgba(20,24,42,0.032)' : 'rgba(255,255,255,0.028)';
  g.lineWidth = 1;
  g.beginPath();
  for (let x = 0; x <= W; x += 64) { g.moveTo(x + 0.5, 0); g.lineTo(x + 0.5, H); }
  for (let y = 0; y <= H; y += 64) { g.moveTo(0, y + 0.5); g.lineTo(W, y + 0.5); }
  g.stroke();

  // Subtle vignette for studio depth
  const vig = g.createRadialGradient(W * 0.5, H * 0.45, W * 0.25, W * 0.5, H * 0.5, W * 0.74);
  vig.addColorStop(0, 'rgba(0,0,0,0)');
  vig.addColorStop(1, isLight ? 'rgba(60,55,90,0.14)' : 'rgba(4,5,10,0.48)');
  g.fillStyle = vig;
  g.fillRect(0, 0, W, H);

  // Real-time Brightness dimming effect when dragging the Brightness slider!
  if (dimAmount > 0.002) {
    g.fillStyle = `rgba(0,0,0,${clamp(dimAmount, 0, 0.55)})`;
    g.fillRect(0, 0, W, H);
  }
}

// ─── Draw Real GPU-Rendered Kuro Panel Asset ───
// Each PNG in trailer/assets/ is 1260x870 (840x580 @ 1.5x DPI) with transparent alpha.
function drawKuroAsset(g, key, opts = {}) {
  const img = A[key];
  if (!img) return null;
  const {
    cx = W * 0.5,
    topY = 64,
    scale = 1.28,
    alpha = 1,
    rot = 0,
    skewX = 0,
    sheen = 0, // 0..1 diagonal specular glass light sweep
  } = opts;
  if (alpha <= 0.005 || scale <= 0.02) return null;

  const dw = CANVAS_W * scale;
  const dh = CANVAS_H * scale;
  const dx = cx - dw * 0.5;
  const dy = topY;

  g.save();
  g.globalAlpha = clamp(alpha);
  g.translate(cx, dy + dh * 0.35);
  if (rot) g.rotate(rot);
  if (skewX) g.transform(1, 0, skewX, 1, 0, 0);
  g.drawImage(img, -dw * 0.5, -dh * 0.35, dw, dh);

  // Optional diagonal glass sheen sweep on scene reveal
  if (sheen > 0.01 && sheen < 0.99) {
    const sx = lerp(-dw * 0.7, dw * 0.7, sheen);
    const gr = g.createLinearGradient(sx - 120, -dh * 0.35, sx + 120, dh * 0.45);
    gr.addColorStop(0, 'rgba(255,255,255,0)');
    gr.addColorStop(0.5, 'rgba(255,255,255,0.11)');
    gr.addColorStop(1, 'rgba(255,255,255,0)');
    g.globalCompositeOperation = 'source-atop';
    g.fillStyle = gr;
    g.fillRect(-dw * 0.5, -dh * 0.35, dw, dh);
  }
  g.restore();

  return { x: dx, y: dy, w: dw, h: dh, scale };
}

// Convert Kuro logical (0..840, 0..580) coordinate to 1920x1080 screen coordinate
function kuroPt(lx, ly, cx = W * 0.5, topY = 64, scale = 1.28) {
  return [cx + (lx - CANVAS_W * 0.5) * scale, topY + ly * scale];
}

// ─── Crisp Vector Cursor + Cursor-Origin Click Ripple ───
function drawCursor(g, x, y, press = 0, alpha = 1) {
  if (alpha <= 0.01) return;
  const s = lerp(1.0, 0.86, clamp(press));
  g.save();
  g.globalAlpha = clamp(alpha);
  g.translate(x, y);
  g.scale(s, s);
  g.shadowColor = 'rgba(0,0,0,0.48)';
  g.shadowBlur = 14;
  g.shadowOffsetY = 5;

  g.beginPath();
  g.moveTo(0, 0);
  g.lineTo(0, 26);
  g.lineTo(7.2, 20.4);
  g.lineTo(12.2, 30.5);
  g.lineTo(16.2, 28.5);
  g.lineTo(11.2, 18.5);
  g.lineTo(19.5, 18.5);
  g.closePath();
  g.fillStyle = '#0D0E14';
  g.fill();
  g.lineWidth = 2.2;
  g.lineJoin = 'round';
  g.strokeStyle = '#FFFFFF';
  g.stroke();
  g.restore();
}

function drawClickRipple(g, x, y, u, color = [139, 124, 246]) {
  if (u <= 0 || u >= 1) return;
  const r = lerp(8, 56, eo(u));
  const a = (1 - u) * (1 - u) * 0.65;
  g.save();
  const gr = g.createRadialGradient(x, y, 0, x, y, r);
  gr.addColorStop(0, rgbStr([255, 255, 255], a * 0.9));
  gr.addColorStop(0.55, rgbStr(color, a * 0.6));
  gr.addColorStop(1, rgbStr(color, 0));
  g.fillStyle = gr;
  g.beginPath();
  g.arc(x, y, r, 0, TAU);
  g.fill();
  g.strokeStyle = rgbStr([255, 255, 255], a * 0.75);
  g.lineWidth = 1.6;
  g.beginPath();
  g.arc(x, y, r * 0.82, 0, TAU);
  g.stroke();
  g.restore();
}

// ─── Simulated Desktop Windows for Smart Snap (65/35) Demo ───
function drawSnapDesktopWindows(g, t, snapU, alpha) {
  if (alpha <= 0.01) return;
  const s = springOut(snapU, 15, 0.76);
  // Window A (Code editor silhouette) — starts floating messy, snaps to crisp left 65%
  const wA = {
    x: lerp(210, 84, s),
    y: lerp(210, 120, s),
    w: lerp(720, 1110, s),
    h: lerp(540, 820, s),
    title: 'Visual Studio Code — kuro',
  };
  // Window B (Terminal / Browser silhouette) — starts overlapping, snaps to crisp right 35%
  const wB = {
    x: lerp(960, 1218, s),
    y: lerp(290, 120, s),
    w: lerp(680, 618, s),
    h: lerp(500, 820, s),
    title: 'Windows Terminal — cargo run',
  };
  g.save();
  g.globalAlpha = alpha;
  for (const w of [wA, wB]) {
    g.fillStyle = 'rgba(14, 15, 24, 0.62)';
    g.strokeStyle = s > 0.4 ? 'rgba(139, 124, 246, 0.55)' : 'rgba(255, 255, 255, 0.12)';
    g.lineWidth = s > 0.4 ? 1.8 : 1.1;
    g.beginPath();
    g.roundRect(w.x, w.y, w.w, w.h, 18);
    g.fill();
    g.stroke();
    // Subtle window chrome bar
    g.fillStyle = 'rgba(255,255,255,0.06)';
    g.beginPath();
    g.roundRect(w.x, w.y, w.w, 36, [18, 18, 0, 0]);
    g.fill();
    g.fillStyle = 'rgba(255,255,255,0.52)';
    g.font = fnt(13, 500, 'mono');
    g.textAlign = 'left';
    g.textBaseline = 'middle';
    g.fillText(w.title, w.x + 18, w.y + 18);
    // Faint code lines inside
    for (let i = 0; i < 9; i++) {
      const lw = ((i * 97 + 140) % 280) + 90;
      g.fillStyle = i % 3 === 0 ? 'rgba(139,124,246,0.16)' : 'rgba(255,255,255,0.06)';
      g.beginPath();
      g.roundRect(w.x + 22, w.y + 58 + i * 28, Math.min(lw, w.w - 48), 10, 5);
      g.fill();
    }
  }
  g.restore();
}

// ─── Bottom Floating Feature Pill + Keycap Badge ───
function drawCaptionPill(g, t, isLight) {
  let active = null;
  for (const c of CUES) {
    if (t >= c.t0 && t <= c.t1) { active = c; break; }
  }
  if (!active) return;
  const inU = eo(seg(t, active.t0, active.t0 + 0.28));
  const outU = 1 - eo(seg(t, active.t1 - 0.26, active.t1));
  const a = clamp(Math.min(inU, outU));
  if (a <= 0.01) return;

  const dy = (1 - inU) * 16;
  g.save();
  g.globalAlpha = a;

  g.font = fnt(13, 600, 'mono');
  const tagW = g.measureText(active.tag).width + 24;
  g.font = fnt(21, 500, 'sans');
  const txtW = g.measureText(active.text).width;
  let keyW = 0;
  if (active.key) {
    g.font = fnt(13, 600, 'mono');
    keyW = g.measureText(active.key).width + 26;
  }

  const totalW = tagW + txtW + (keyW ? keyW + 18 : 0) + 52;
  const h = 54;
  const x = (W - totalW) * 0.5;
  const y = H - 88 + dy;

  g.shadowColor = isLight ? 'rgba(30,25,60,0.16)' : 'rgba(0,0,0,0.52)';
  g.shadowBlur = 28;
  g.shadowOffsetY = 10;
  g.fillStyle = isLight ? 'rgba(255,255,255,0.86)' : 'rgba(16,17,26,0.82)';
  g.beginPath();
  g.roundRect(x, y, totalW, h, h * 0.5);
  g.fill();
  g.shadowColor = 'transparent';

  g.strokeStyle = isLight ? 'rgba(20,22,40,0.10)' : 'rgba(255,255,255,0.14)';
  g.lineWidth = 1.2;
  g.beginPath();
  g.roundRect(x, y, totalW, h, h * 0.5);
  g.stroke();

  // Accent tag pill on left
  const tagX = x + 10;
  const tagY = y + 11;
  g.fillStyle = isLight ? 'rgba(108,92,231,0.14)' : 'rgba(139,124,246,0.22)';
  g.beginPath();
  g.roundRect(tagX, tagY, tagW, 32, 16);
  g.fill();
  g.fillStyle = isLight ? '#5B46E5' : '#C4B5FD';
  g.font = fnt(12.5, 600, 'mono');
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  g.fillText(active.tag, tagX + tagW * 0.5, y + h * 0.5 + 0.5);

  // Caption text
  g.fillStyle = isLight ? '#16161E' : '#F4F5FA';
  g.font = fnt(21, 500, 'sans');
  g.textAlign = 'left';
  g.fillText(active.text, tagX + tagW + 16, y + h * 0.5 + 0.5);

  // Optional shortcut keycap
  if (active.key) {
    const kx = x + totalW - keyW - 10;
    g.fillStyle = isLight ? 'rgba(20,22,40,0.08)' : 'rgba(255,255,255,0.10)';
    g.beginPath();
    g.roundRect(kx, tagY, keyW, 32, 10);
    g.fill();
    g.strokeStyle = isLight ? 'rgba(20,22,40,0.14)' : 'rgba(255,255,255,0.16)';
    g.lineWidth = 1;
    g.stroke();
    g.fillStyle = isLight ? '#2D2E3E' : '#E2E4F0';
    g.font = fnt(13, 600, 'mono');
    g.textAlign = 'center';
    g.fillText(active.key, kx + keyW * 0.5, y + h * 0.5 + 0.5);
  }
  g.restore();
}

// ─── Top Subtle Breathing Slim Hairline (Auto-Tuck Bookend) ───
function drawSlimHairline(g, t, alpha) {
  if (alpha <= 0.01) return;
  const breath = 0.5 + 0.5 * Math.sin(t * 3.0);
  const w = 186;
  const h = 7;
  const x = (W - w) * 0.5;
  const y = 10;
  g.save();
  g.globalAlpha = clamp(alpha);
  g.shadowColor = `rgba(139,124,246,${0.65 * breath})`;
  g.shadowBlur = 18;
  const gr = g.createLinearGradient(x, y, x + w, y);
  gr.addColorStop(0, 'rgba(139,124,246,0.2)');
  gr.addColorStop(0.5, `rgba(196,181,253,${0.8 + 0.2 * breath})`);
  gr.addColorStop(1, 'rgba(139,124,246,0.2)');
  g.fillStyle = gr;
  g.beginPath();
  g.roundRect(x, y, w, h, 3.5);
  g.fill();
  g.restore();
}

// ─── Intro & Finale Hero Title Cards ───
function drawHeroTitle(g, t, start, end, isFinale = false) {
  const inU = eo(seg(t, start, start + 0.65));
  const outU = isFinale ? 1 : 1 - eo(seg(t, end - 0.45, end));
  const a = clamp(Math.min(inU, outU));
  if (a <= 0.01) return;

  const lift = (1 - inU) * 28 - (isFinale ? 0 : (1 - outU) * 40);
  const cy = H * 0.47 + lift;

  g.save();
  g.globalAlpha = a;

  // Kuro icon with ambient glow
  if (A.icon) {
    const isz = isFinale ? 92 : 84;
    g.shadowColor = 'rgba(139,124,246,0.45)';
    g.shadowBlur = 38;
    g.drawImage(A.icon, (W - isz) * 0.5, cy - 156, isz, isz);
    g.shadowColor = 'transparent';
  }

  // Monumental "Kuro" wordmark
  g.fillStyle = '#FFFFFF';
  g.font = fnt(isFinale ? 116 : 108, 600, 'tight');
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  g.fillText('Kuro', W * 0.5, cy - 12);

  // Subtitle
  g.fillStyle = 'rgba(244,245,250,0.78)';
  g.font = fnt(isFinale ? 28 : 26, 400, 'sans');
  g.fillText(
    isFinale
      ? 'Native Liquid Glass Command Island for Windows 11.'
      : 'A native command island for Windows 11.',
    W * 0.5,
    cy + 62
  );

  // Real engineering proof pills on finale (100% factual!)
  if (isFinale) {
    const specs = ['3.5 MB Single Exe', '0 WebView2', 'Direct2D + D3D11', 'Pure Rust'];
    const pillGap = 14;
    g.font = fnt(15, 500, 'mono');
    const widths = specs.map((s) => g.measureText(s).width + 32);
    const rowW = widths.reduce((p, c) => p + c, 0) + pillGap * (specs.length - 1);
    let px = (W - rowW) * 0.5;
    const py = cy + 124;
    for (let i = 0; i < specs.length; i++) {
      const pu = eo(seg(t, start + 0.35 + i * 0.1, start + 0.75 + i * 0.1));
      g.save();
      g.globalAlpha = a * pu;
      g.fillStyle = 'rgba(255,255,255,0.08)';
      g.strokeStyle = 'rgba(255,255,255,0.16)';
      g.lineWidth = 1.1;
      g.beginPath();
      g.roundRect(px, py + (1 - pu) * 10, widths[i], 36, 18);
      g.fill();
      g.stroke();
      g.fillStyle = '#E4E6F4';
      g.fillText(specs[i], px + widths[i] * 0.5, py + 18 + (1 - pu) * 10);
      g.restore();
      px += widths[i] + pillGap;
    }

    g.fillStyle = 'rgba(196,181,253,0.85)';
    g.font = fnt(17, 500, 'mono');
    g.fillText('github.com/ProbotisOP/kuro', W * 0.5, cy + 196);
  }
  g.restore();
}

// ─── Main Per-Frame Render Function (1920x1080) ───
export function renderFilm(g, t) {
  // Compute real-time Brightness dim amount during Quick Settings slider drag!
  let dim = 0;
  if (t >= T.brightDrag0 && t <= T.shotClick) {
    const down = eio(seg(t, T.brightDrag0, T.brightDrag1));
    const back = eio(seg(t, T.volDrag1 + 0.15, T.shotClick));
    dim = lerp(0, 0.36, down) * (1 - back * 0.75);
  }

  const ws = wallStateAt(t);
  const isLight = ws.mix < 0.5 ? ws.cur.light : ws.next.light;
  drawWallpaper(g, t, dim);

  const PANEL_SCALE = 1.46;
  const PANEL_Y = 74;

  // ─── SCENE 1: Intro Hero -> Dormant Island -> Media Wake -> Hover Peek (0.0 – 5.8s) ───
  if (t < T.islandAppear + 0.5) {
    drawHeroTitle(g, t, 0.0, T.islandAppear + 0.45, false);
  }

  if (t >= T.islandAppear && t < T.homeClick) {
    const topY = 48;
    const isc = 1.56;
    if (t < T.mediaWake) {
      const u = springOut(seg(t, T.islandAppear, T.islandAppear + 0.55));
      drawKuroAsset(g, 'dormant_idle', { topY: lerp(-36, topY, u), scale: isc * lerp(0.85, 1, u), alpha: clamp(u * 1.6) });
    } else if (t < T.peekHover) {
      const u = springOut(seg(t, T.mediaWake, T.mediaWake + 0.45));
      drawKuroAsset(g, 'dormant_idle', { topY, scale: isc, alpha: 1 - u });
      drawKuroAsset(g, 'dormant_media', { topY, scale: isc * lerp(0.92, 1, u), alpha: u, sheen: seg(t, T.mediaWake, T.mediaWake + 0.55) });
    } else {
      const u = springOut(seg(t, T.peekHover, T.peekHover + 0.52));
      drawKuroAsset(g, 'dormant_media', { topY, scale: isc, alpha: 1 - clamp(u * 2.2) });
      drawKuroAsset(g, 'peek_media', { topY: topY + 6, scale: isc * lerp(0.88, 1, u), alpha: clamp(u * 1.4), sheen: seg(t, T.peekHover, T.peekHover + 0.65) });
    }

    // Cursor glides up to hover the island & then clicks it at T.homeClick
    const hoverGlide = eio(seg(t, T.mediaWake + 0.55, T.peekHover));
    const cx = lerp(1240, W * 0.5 + 36, hoverGlide);
    const cy = lerp(520, topY + 66, hoverGlide);
    const press = seg(t, T.homeClick - 0.12, T.homeClick);
    drawCursor(g, cx, cy, press, clamp(seg(t, T.mediaWake + 0.35, T.mediaWake + 0.65)));
  }

  // ─── SCENE 2: Flagship Home Panel & Live OTP Pill (5.8 – 11.6s) ───
  if (t >= T.homeClick && t < T.otpIn) {
    const inU = springOut(seg(t, T.homeClick, T.homeClick + 0.58));
    const outU = 1 - eo(seg(t, T.otpIn - 0.28, T.otpIn));
    const dolly = lerp(1.0, 1.045, eio(seg(t, T.homeClick, T.otpIn)));
    drawKuroAsset(g, 'home_dark', {
      topY: lerp(28, PANEL_Y, inU),
      scale: PANEL_SCALE * lerp(0.84, 1.0, inU) * dolly,
      alpha: clamp(Math.min(inU * 1.6, outU)),
      sheen: seg(t, T.homeClick + 0.1, T.homeClick + 0.9),
    });
    const [rx, ry] = kuroPt(420, 48, W * 0.5, PANEL_Y, PANEL_SCALE);
    drawClickRipple(g, rx, ry, seg(t, T.homeClick, T.homeClick + 0.45));
  }

  if (t >= T.otpIn && t < T.quickOpen) {
    const topY = 56;
    const isc = 1.62;
    const inU = springOut(seg(t, T.otpIn, T.otpIn + 0.48));
    const outU = 1 - eo(seg(t, T.quickOpen - 0.22, T.quickOpen));
    drawKuroAsset(g, 'dormant_otp', {
      topY: lerp(-24, topY, inU),
      scale: isc * lerp(0.86, 1.0, inU),
      alpha: clamp(Math.min(inU * 1.5, outU)),
      sheen: seg(t, T.otpIn, T.otpIn + 0.55),
    });
    // Cursor glides straight to "Copy 482913" button inside OTP pill!
    const [bx, by] = kuroPt(540, 32, W * 0.5, topY, isc);
    const cg = eio(seg(t, T.otpIn + 0.25, T.otpCopy));
    const cx = lerp(W * 0.5 - 120, bx, cg);
    const cy = lerp(340, by, cg);
    const press = seg(t, T.otpCopy - 0.08, T.otpCopy) * (1 - seg(t, T.otpCopy, T.otpCopy + 0.15));
    drawClickRipple(g, bx, by, seg(t, T.otpCopy, T.otpCopy + 0.45), [74, 222, 128]);
    drawCursor(g, cx, cy, press, outU);

    // Floating "Copied 482913" confirmation pill below OTP
    const cfIn = springOut(seg(t, T.otpCopy + 0.04, T.otpCopy + 0.34));
    if (cfIn > 0.02) {
      g.save();
      g.globalAlpha = clamp(cfIn * outU);
      const pw = 178, ph = 38;
      const px = (W - pw) * 0.5, py = topY + 114 + (1 - cfIn) * 10;
      g.fillStyle = '#4ADE80';
      g.beginPath();
      g.roundRect(px, py, pw, ph, 19);
      g.fill();
      g.fillStyle = '#0A1014';
      g.font = fnt(15, 600, 'sans');
      g.textAlign = 'center';
      g.textBaseline = 'middle';
      g.fillText('Copied 482913', px + pw * 0.5, py + ph * 0.5 + 0.5);
      g.restore();
    }
  }

  // ─── SCENE 3: Quick Settings + Real-Time Brightness & Volume Slider Drag (11.6 – 17.3s) ───
  if (t >= T.quickOpen && t < T.shotFlyIn) {
    const inU = springOut(seg(t, T.quickOpen, T.quickOpen + 0.54));
    const outU = 1 - eo(seg(t, T.shotFlyIn - 0.26, T.shotFlyIn));
    const qScale = 1.50;
    const qY = 72;
    const baseA = clamp(Math.min(inU * 1.5, outU));
    const curY = lerp(24, qY, inU);
    const curSc = qScale * lerp(0.86, 1.0, inU);

    drawKuroAsset(g, 'quick_dark', {
      topY: curY,
      scale: curSc,
      alpha: baseA,
      sheen: seg(t, T.quickOpen, T.quickOpen + 0.7),
    });

    // Live pixel-exact animated Brightness (78% -> 38%) & Volume (72% -> 90%) pill sliders!
    const bU = eio(seg(t, T.brightDrag0, T.brightDrag1));
    const vU = eio(seg(t, T.volDrag0, T.volDrag1));
    const brightPct = lerp(78, 38, bU);
    const volPct = lerp(72, 90, vU);

    const drawLivePillSlider = (ly, pct, isSun) => {
      const [sx0, sy0] = kuroPt(220, ly, W * 0.5, curY, curSc);
      const sw = 400 * curSc;
      const sh = 36 * curSc;
      const rad = sh * 0.5;
      const fw = sh + (sw - sh) * (pct / 100);
      g.save();
      g.globalAlpha = baseA;
      // Cover static slider cleanly with panel body + recessed track
      g.fillStyle = '#181622';
      g.beginPath();
      g.roundRect(sx0 - 1, sy0 - 1, sw + 2, sh + 2, rad + 1);
      g.fill();
      g.fillStyle = 'rgba(255,255,255,0.13)';
      g.beginPath();
      g.roundRect(sx0, sy0, sw, sh, rad);
      g.fill();
      // Filled harmonic violet pill
      g.fillStyle = '#8B7CF6';
      g.beginPath();
      g.roundRect(sx0, sy0, fw, sh, rad);
      g.fill();
      g.fillStyle = 'rgba(255,255,255,0.22)';
      g.beginPath();
      g.roundRect(sx0 + 12, sy0 + 2, Math.max(0, fw - 24), 2.5, 1.2);
      g.fill();
      // Crisp icon on left
      const icx = sx0 + sh * 0.52, icy = sy0 + sh * 0.5;
      g.strokeStyle = '#101016';
      g.fillStyle = '#101016';
      g.lineWidth = 2.0;
      g.lineCap = 'round';
      if (isSun) {
        g.beginPath(); g.arc(icx, icy, 4.4, 0, TAU); g.stroke();
        for (let k = 0; k < 8; k++) {
          const a = k * Math.PI / 4;
          g.beginPath();
          g.moveTo(icx + Math.cos(a) * 7.6, icy + Math.sin(a) * 7.6);
          g.lineTo(icx + Math.cos(a) * 10.2, icy + Math.sin(a) * 10.2);
          g.stroke();
        }
      } else {
        g.beginPath();
        g.moveTo(icx - 7, icy - 3); g.lineTo(icx - 3, icy - 3); g.lineTo(icx + 1.5, icy - 7);
        g.lineTo(icx + 1.5, icy + 7); g.lineTo(icx - 3, icy + 3); g.lineTo(icx - 7, icy + 3);
        g.closePath(); g.fill();
        g.beginPath(); g.arc(icx + 2, icy, 5.2, -0.75, 0.75); g.stroke();
        g.beginPath(); g.arc(icx + 2, icy, 8.6, -0.82, 0.82); g.stroke();
      }
      // Live tabular percentage label on right
      const covered = fw > sw - 64;
      g.fillStyle = covered ? '#101016' : 'rgba(255,255,255,0.68)';
      g.font = fnt(16.5, 500, 'sans');
      g.textAlign = 'right';
      g.textBaseline = 'middle';
      g.fillText(`${Math.round(pct)}%`, sx0 + sw - 18, icy + 0.5);
      g.restore();
    };

    if (inU > 0.92) {
      drawLivePillSlider(210, brightPct, true);
      drawLivePillSlider(256, volPct, false);
    }

    // Cursor choreographed pixel-for-pixel to slider tip -> Screenshot tile click!
    const [b0x, b0y] = kuroPt(220 + 18 + (400 - 36) * 0.78, 228, W * 0.5, qY, qScale);
    const [b1x, b1y] = kuroPt(220 + 18 + (400 - 36) * 0.38, 228, W * 0.5, qY, qScale);
    const [v0x, v0y] = kuroPt(220 + 18 + (400 - 36) * 0.72, 274, W * 0.5, qY, qScale);
    const [v1x, v1y] = kuroPt(220 + 18 + (400 - 36) * 0.90, 274, W * 0.5, qY, qScale);
    const [sx, sy]   = kuroPt(568, 344, W * 0.5, qY, qScale);

    let cx = b0x, cy = b0y + 180, press = 0;
    if (t < T.brightDrag0) {
      const u = eio(seg(t, T.quickOpen + 0.35, T.brightDrag0));
      cx = lerp(W * 0.5 + 160, b0x, u);
      cy = lerp(640, b0y, u);
    } else if (t < T.brightDrag1) {
      const u = eio(seg(t, T.brightDrag0, T.brightDrag1));
      cx = lerp(b0x, b1x, u);
      cy = b0y;
      press = 1;
    } else if (t < T.volDrag0) {
      const u = eio(seg(t, T.brightDrag1, T.volDrag0));
      cx = lerp(b1x, v0x, u);
      cy = lerp(b1y, v0y, u);
    } else if (t < T.volDrag1) {
      const u = eio(seg(t, T.volDrag0, T.volDrag1));
      cx = lerp(v0x, v1x, u);
      cy = v0y;
      press = 1;
    } else {
      const u = eio(seg(t, T.volDrag1, T.shotClick));
      cx = lerp(v1x, sx, u);
      cy = lerp(v1y, sy, u);
      press = seg(t, T.shotClick - 0.08, T.shotClick);
    }
    drawClickRipple(g, sx, sy, seg(t, T.shotClick, T.shotClick + 0.45));
    drawCursor(g, cx, cy, press, outU);

    // Subtle crisp camera flash when clicking Screenshot
    const flash = seg(t, T.shotClick + 0.05, T.shotClick + 0.22) * (1 - seg(t, T.shotClick + 0.22, T.shotFlyIn));
    if (flash > 0.01) {
      g.fillStyle = `rgba(255,255,255,${flash * 0.28})`;
      g.fillRect(0, 0, W, H);
    }
  }

  // ─── SCENE 4: Screenshot Pill Hover -> Master-Detail Clipboard (17.3 – 24.2s) ───
  if (t >= T.shotFlyIn && t < T.clipsOpen) {
    const topY = 54;
    const sc = 1.62;
    const outU = 1 - eo(seg(t, T.clipsOpen - 0.25, T.clipsOpen));
    if (t < T.shotHover) {
      const u = springOut(seg(t, T.shotFlyIn, T.shotFlyIn + 0.50));
      drawKuroAsset(g, 'dormant_shot', {
        topY: lerp(240, topY, u),
        scale: sc * lerp(0.75, 1.0, u),
        alpha: clamp(Math.min(u * 1.5, outU)),
      });
    } else {
      const u = springOut(seg(t, T.shotHover, T.shotHover + 0.52));
      drawKuroAsset(g, 'dormant_shot', { topY, scale: sc, alpha: (1 - clamp(u * 2.2)) * outU });
      drawKuroAsset(g, 'dormant_shot_open', {
        topY: topY + 6,
        scale: sc * lerp(0.86, 1.0, u),
        alpha: clamp(Math.min(u * 1.5, outU)),
        sheen: seg(t, T.shotHover, T.shotHover + 0.65),
      });
    }
    const hg = eio(seg(t, T.shotFlyIn + 0.45, T.shotHover));
    drawCursor(g, lerp(1180, W * 0.5 + 16, hg), lerp(480, topY + 54, hg), 0, outU);
  }

  if (t >= T.clipsOpen && t < T.dropOpen) {
    const inU = springOut(seg(t, T.clipsOpen, T.clipsOpen + 0.54));
    const outU = 1 - eo(seg(t, T.dropOpen - 0.24, T.dropOpen));
    const key2 = eo(seg(t, T.clipsDown, T.clipsDown + 0.22));
    const cScale = 1.44;
    drawKuroAsset(g, 'clips_dark', {
      topY: lerp(28, PANEL_Y, inU),
      scale: cScale * lerp(0.88, 1.0, inU),
      alpha: clamp(Math.min(inU * 1.5, outU)) * (1 - key2),
      sheen: seg(t, T.clipsOpen, T.clipsOpen + 0.7),
    });
    if (key2 > 0.01) {
      drawKuroAsset(g, 'clips_dark_2', {
        topY: PANEL_Y,
        scale: cScale,
        alpha: clamp(Math.min(inU * 1.5, outU)) * key2,
      });
    }
  }

  // ─── SCENE 5: Fast Beat-Locked Feature Tour (Drop, Limits, Health, Workspaces+Snap, Search) ───
  const tour = [
    { key: 'drop_dark',   t0: T.dropOpen,   t1: T.limitsOpen, tabLx: 332 },
    { key: 'limits_dark', t0: T.limitsOpen, t1: T.healthOpen, tabLx: 422 },
    { key: 'health_dark', t0: T.healthOpen, t1: T.workOpen,   tabLx: 512 },
    { key: 'work_dark',   t0: T.workOpen,   t1: T.searchOpen, tabLx: 602 },
    { key: 'search_dark', t0: T.searchOpen, t1: T.themeViolet,tabLx: 668 },
  ];

  // Behind Kuro during Workspaces: draw live snapping desktop windows on 65/35 click!
  if (t >= T.workOpen && t < T.searchOpen) {
    const wIn = eo(seg(t, T.workOpen, T.workOpen + 0.35));
    const wOut = 1 - eo(seg(t, T.searchOpen - 0.24, T.searchOpen));
    drawSnapDesktopWindows(g, t, seg(t, T.workSnap, T.workSnap + 0.65), Math.min(wIn, wOut));
  }

  for (const item of tour) {
    if (t >= item.t0 && t < item.t1) {
      const inU = springOut(seg(t, item.t0, item.t0 + 0.45));
      const outU = 1 - eo(seg(t, item.t1 - 0.20, item.t1));
      const sc = item.key === 'work_dark' ? 1.32 : 1.44;
      const py = item.key === 'work_dark' ? 148 : PANEL_Y + 6;
      drawKuroAsset(g, item.key, {
        topY: lerp(py + 18, py, inU),
        scale: sc * lerp(0.92, 1.0, inU),
        alpha: clamp(Math.min(inU * 1.6, outU)),
        sheen: seg(t, item.t0, item.t0 + 0.6),
      });

      // Workspaces snap click cursor choreography on "65 / 35" button!
      if (item.key === 'work_dark') {
        const [sx, sy] = kuroPt(272, 114, W * 0.5, py, sc);
        const cg = eio(seg(t, T.workOpen + 0.25, T.workSnap));
        drawClickRipple(g, sx, sy, seg(t, T.workSnap, T.workSnap + 0.45));
        drawCursor(g, lerp(W * 0.5 + 140, sx, cg), lerp(520, sy, cg), seg(t, T.workSnap - 0.08, T.workSnap), outU);
      }
    }
  }

  // ─── SCENE 6: Wallpaper-Adaptive Glass Showcase (Violet -> Emerald -> Pastel Light) ───
  if (t >= T.themeViolet && t < T.retract + 0.45) {
    const outU = 1 - eo(seg(t, T.retract, T.retract + 0.40));
    const sc = 1.42;
    const py = PANEL_Y;
    if (t < T.themeEmerald) {
      const inU = springOut(seg(t, T.themeViolet, T.themeViolet + 0.45));
      drawKuroAsset(g, 'home_dark', { topY: py, scale: sc * lerp(0.92, 1, inU), alpha: clamp(inU * 1.5), sheen: seg(t, T.themeViolet, T.themeViolet + 0.6) });
    } else if (t < T.themeLight) {
      const m = eio(seg(t, T.themeEmerald, T.themeEmerald + 0.55));
      drawKuroAsset(g, 'home_dark',    { topY: py, scale: sc, alpha: 1 - m });
      drawKuroAsset(g, 'home_emerald', { topY: py, scale: sc, alpha: m, sheen: seg(t, T.themeEmerald, T.themeEmerald + 0.65) });
    } else {
      const m = eio(seg(t, T.themeLight, T.themeLight + 0.55));
      drawKuroAsset(g, 'home_emerald', { topY: py, scale: sc, alpha: (1 - m) * outU });
      // Paired Light Glass composition: Home Light + Quick Settings Light side-by-side!
      const splitU = springOut(seg(t, T.themeLight + 0.15, T.themeLight + 0.78));
      drawKuroAsset(g, 'home_light', {
        cx: lerp(W * 0.5, W * 0.355, splitU),
        topY: py + 18,
        scale: lerp(sc, 1.16, splitU),
        alpha: m * outU,
        sheen: seg(t, T.themeLight, T.themeLight + 0.65),
      });
      drawKuroAsset(g, 'quick_light', {
        cx: lerp(W * 0.5 + 240, W * 0.745, splitU),
        topY: py + 24,
        scale: 1.16 * lerp(0.88, 1.0, splitU),
        alpha: m * splitU * outU,
      });
    }
  }

  // ─── FINALE: Breathing Top Hairline + Monumental KURO Title Card (38.65 – 42.0s) ───
  if (t >= T.retract) {
    drawSlimHairline(g, t, eo(seg(t, T.retract + 0.1, T.retract + 0.65)));
    drawHeroTitle(g, t, T.finale, DUR, true);
  }

  // Bottom Keynote Feature Caption Pill
  drawCaptionPill(g, t, isLight);
}
