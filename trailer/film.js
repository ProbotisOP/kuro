import * as E from './engine.js';
import { T, CUES, STORM_CARDS, ACCENT, BEAT } from './timeline.js';

const { W, H, PAL, clamp, lerp, seg, ss, eo, ei, eio, back, spring, hash, TAU, rr, font, rgba, mix } = E;

E.setAccent(ACCENT);

let ASSETS = { icon: null };
export function setAssets(a) { ASSETS = { ...ASSETS, ...a }; }

// Smooth cubic Bezier point
function bez2(p0, p1, p2, u) {
  const m = 1 - u;
  return [
    m * m * p0[0] + 2 * m * u * p1[0] + u * u * p2[0],
    m * m * p0[1] + 2 * m * u * p1[1] + u * u * p2[1],
  ];
}

// ─── Reusable Kuro Top-Center Notch / Hairline ───
function drawKuroNotch(g, w, h, o = {}) {
  const {
    cx = W / 2,
    y = 0,
    tuck = 0,          // 0 = full notch, 1 = 5px slim hairline
    glowA = 0.35,
    mode = 'idle',     // 'idle' | 'ready' | 'media' | 'breathe'
    t = 0,
    alpha = 1,
  } = o;
  if (alpha <= 0.001) return;

  const curW = lerp(w, 240, tuck);
  const curH = lerp(h, 7, tuck);
  const x = cx - curW / 2;
  const r = lerp(Math.min(22, curH * 0.5), 3, tuck);

  g.save();
  g.globalAlpha *= alpha;

  // Ambient emerald halo under notch
  if (glowA > 0) {
    E.glow(g, cx, y + curH * 0.6, curW * 0.65, ACCENT, glowA * 0.24);
  }

  if (tuck > 0.72) {
    // 5-6px luminous obsidian hairline flush to top
    const breath = 0.55 + 0.45 * Math.sin(t * 2.8);
    g.shadowColor = rgba(ACCENT, 0.7 * breath);
    g.shadowBlur = 16;
    const gr = g.createLinearGradient(x, y, x + curW, y);
    gr.addColorStop(0, rgba(ACCENT, 0.15));
    gr.addColorStop(0.25, rgba(ACCENT, 0.75 + 0.2 * breath));
    gr.addColorStop(0.5, '#A7F3D0');
    gr.addColorStop(0.75, rgba(ACCENT, 0.75 + 0.2 * breath));
    gr.addColorStop(1, rgba(ACCENT, 0.15));
    g.fillStyle = gr;
    rr(g, x, y, curW, curH, [0, 0, r, r]);
    g.fill();
    g.shadowColor = 'transparent';
    g.restore();
    return;
  }

  // Obsidian notch shell flush with top edge
  g.shadowColor = 'rgba(0,0,0,0.72)';
  g.shadowBlur = 34;
  g.shadowOffsetY = 12;
  g.fillStyle = '#050608';
  g.beginPath();
  g.roundRect(x, y, curW, curH, [0, 0, r, r]);
  g.fill();
  g.shadowColor = 'transparent';

  // Crisp 1px obsidian rim + subtle emerald bottom edge reflection
  g.strokeStyle = 'rgba(255,255,255,0.13)';
  g.lineWidth = 1.2;
  g.beginPath();
  g.roundRect(x + 0.5, y - 1, curW - 1, curH + 0.5, [0, 0, r, r]);
  g.stroke();

  const innerA = 1 - clamp(tuck * 2.2);
  if (innerA > 0.02) {
    g.globalAlpha *= innerA;
    if (mode === 'ready' || mode === 'idle') {
      // Emerald live dot + mono label + micro spectrum
      const dotX = x + 22, cy = y + curH * 0.52;
      g.fillStyle = ACCENT;
      g.shadowColor = rgba(ACCENT, 0.9);
      g.shadowBlur = 10;
      g.beginPath();
      g.arc(dotX, cy, 4.2, 0, TAU);
      g.fill();
      g.shadowColor = 'transparent';

      g.fillStyle = PAL.text;
      g.font = font(14, 600, 'mono');
      g.textBaseline = 'middle';
      g.textAlign = 'left';
      g.fillText(mode === 'ready' ? 'KURO · DIRECT2D 1.1' : 'KURO · 44 MB', dotX + 14, cy + 0.5);

      // Live micro-bars on right
      const bx0 = x + curW - 46;
      for (let i = 0; i < 5; i++) {
        const bh = 4 + 10 * (0.35 + 0.65 * Math.abs(Math.sin(t * 7.5 + i * 1.15)));
        g.fillStyle = i % 2 === 0 ? ACCENT : '#6EE7B7';
        rr(g, bx0 + i * 6.5, cy - bh / 2, 3.5, bh, 2);
        g.fill();
      }
    }
  }
  g.restore();
}

// ─── WebView2 Bloat Card (Act 1 & Act 2) ───
function drawBloatCard(g, card, x, y, s, rot, alpha, redIntensity, morph = 0) {
  if (alpha <= 0.01 || s <= 0.04) return;
  const w = lerp(310, 44, morph) * s;
  const h = lerp(74, 44, morph) * s;

  g.save();
  g.translate(x, y);
  g.rotate(rot);
  g.globalAlpha *= alpha;

  if (morph > 0.55) {
    // Transformed into sleek emerald/cyan energy packet flying into Kuro
    const cols = [ACCENT, '#38BDF8', '#A7F3D0'];
    const c = cols[card.stream % 3];
    g.shadowColor = rgba(c, 0.85);
    g.shadowBlur = 18 * s;
    g.fillStyle = c;
    rr(g, -w / 2, -h / 2, w, h, h * 0.4);
    g.fill();
    g.restore();
    return;
  }

  const r = 13 * s;
  // Surface panel
  E.panel(g, -w / 2, -h / 2, w, h, {
    r,
    fill: '#151822',
    stroke: redIntensity > 0.3 ? rgba(PAL.red, 0.34 * redIntensity) : PAL.line,
    shadow: 0.9,
    cheap: card.id > 4,
  });

  // Left process status dot / warning icon
  const pad = 16 * s;
  const dotC = mix('#8A90A0', PAL.red, redIntensity);
  g.fillStyle = dotC;
  g.shadowColor = rgba(PAL.red, 0.65 * redIntensity);
  g.shadowBlur = 10 * s;
  g.beginPath();
  g.arc(-w / 2 + pad + 6 * s, -6 * s, 5 * s, 0, TAU);
  g.fill();
  g.shadowColor = 'transparent';

  // Process title & subtitle
  g.textAlign = 'left';
  g.textBaseline = 'alphabetic';
  g.fillStyle = PAL.text;
  g.font = font(13.5 * s, 600, 'mono');
  g.fillText(card.name, -w / 2 + pad + 20 * s, -2 * s);

  g.fillStyle = PAL.dim;
  g.font = font(11.5 * s, 400, 'ui');
  g.fillText(card.sub, -w / 2 + pad + 20 * s, 16 * s);

  // Right RAM badge
  g.textAlign = 'right';
  g.fillStyle = mix(PAL.dim, PAL.red, redIntensity);
  g.font = font(13 * s, 700, 'mono');
  g.fillText(`${card.mb} MB`, w / 2 - pad, -2 * s);

  // Mini RAM bar
  const bw = 64 * s, bh = 5 * s;
  g.fillStyle = 'rgba(255,255,255,0.08)';
  rr(g, w / 2 - pad - bw, 10 * s, bw, bh, 3 * s);
  g.fill();
  g.fillStyle = mix('#8A90A0', PAL.red, redIntensity);
  rr(g, w / 2 - pad - bw, 10 * s, bw * clamp(card.mb / 130, 0.25, 1), bh, 3 * s);
  g.fill();

  // Optional red notification badge
  if (card.badge && redIntensity > 0.25) {
    E.badge(g, w / 2 - 4 * s, -h / 2 + 2 * s, card.badge, s * 0.92);
  }
  g.restore();
}

// ─── Act 1 & 2: Bloat Storm → Freeze → Emerald Snap Collapse (0.0 – 14.0 s) ───
function renderStormAndCollapse(g, t) {
  const isFreeze = t >= T.freezeStart && t < T.bladeDrop;
  const isCollapse = t >= T.collapseStart;

  // Camera log-space pull-back during storm, then push-in during freeze, then whip pull-out on collapse
  let zoom = 2.25;
  let camY = 540;
  let rot = 0;
  let sx = 0, sy = 0;

  if (t < T.stormStart) {
    zoom = lerp(2.35, 2.15, ss(seg(t, 0, T.stormStart)));
  } else if (t < T.freezeStart) {
    const u = seg(t, T.stormStart, T.freezeStart);
    zoom = Math.exp(lerp(Math.log(2.15), Math.log(0.86), eio(u)));
    const tension = ss(seg(t, 6.2, T.freezeStart));
    rot = -0.036 * tension * Math.sin(u * 4.2);
    if (t > 8.2) {
      const tr = seg(t, 8.2, T.freezeStart);
      sx = (hash(Math.floor(t * 24) * 19.1) - 0.5) * 6.5 * tr;
      sy = (hash(Math.floor(t * 24) * 31.7) - 0.5) * 6.5 * tr;
    }
  } else if (t < T.bladeDrop) {
    // Frozen slow push-in
    const u = seg(t, T.freezeStart, T.bladeDrop);
    zoom = lerp(0.86, 1.18, eio(u));
    camY = lerp(540, 440, eio(u));
    rot = lerp(-0.025, 0, eo(u));
  } else {
    // Whip pull-out to clean centered wide stage
    const u = seg(t, T.bladeDrop, T.collapseStart + 0.6);
    zoom = lerp(1.18, 1.0, eo(u));
    camY = lerp(440, 540, eo(u));
    // Impact micro-shake right at bladeDrop
    const sh = Math.exp(-(t - T.bladeDrop) * 18) * 11;
    sx = (hash(Math.floor(t * 24) * 7.3) - 0.5) * sh;
    sy = (hash(Math.floor(t * 24) * 13.9) - 0.5) * sh;
  }

  const cam = E.camera({ x: W / 2, y: camY, zoom, rot, sx, sy });
  const darkBoost = isFreeze ? 0.25 * ss(seg(t, T.freezeStart, T.jCutShimmer)) : 0;
  E.bg(g, { lift: 1 - darkBoost, cool: isCollapse ? 0.5 : 1, dark: darkBoost });

  // Grid follows camera
  const g0 = cam.proj(W / 2, H / 2, 0);
  E.grid(g, { ox: g0.x, oy: g0.y, scale: g0.s, module: 48, alpha: isFreeze ? 0.55 : 0.95 });

  // Red ambient pressure glow during storm (vanishes cleanly after collapse)
  const redPress = t < T.collapseStart
    ? ss(seg(t, 3.2, 9.2)) * (isFreeze ? 0.45 : 1.0)
    : (1 - eo(seg(t, T.collapseStart, T.collapseStart + 0.45)));
  if (redPress > 0.01) {
    E.glow(g, W / 2, H * 0.46, 780, PAL.red, 0.14 * redPress);
  }

  // Sonic emerald shockwave ring at bladeDrop (11.0s)
  if (t >= T.bladeDrop && t < T.collapseEnd + 0.5) {
    const dt = t - T.bladeDrop;
    const rad = eo(clamp(dt / 1.15)) * 2100;
    const ringA = (1 - clamp(dt / 1.15)) * 0.85;
    g.save();
    g.strokeStyle = rgba(ACCENT, ringA);
    g.lineWidth = lerp(8, 1.5, clamp(dt / 1.15));
    g.shadowColor = rgba(ACCENT, ringA);
    g.shadowBlur = 28;
    g.beginPath();
    g.arc(W / 2, 22, rad, 0, TAU);
    g.stroke();
    g.restore();

    // Soft emerald light wash
    E.glow(g, W / 2, 60, 1100, ACCENT, 0.22 * (1 - clamp(dt / 1.8)));
  }

  // J-cut pre-lap shimmer at top-center right before blade drop (10.75–11.0s)
  if (t >= T.jCutShimmer && t < T.bladeDrop) {
    const u = seg(t, T.jCutShimmer, T.bladeDrop);
    E.glow(g, W / 2, 0, 260 + u * 260, ACCENT, 0.35 * u);
  }

  // Draw all 48 WebView2 bloat cards (frozen during 10.0–11.0, vacuumed along curved trails during 11.35–13.3)
  const effectiveT = Math.min(t, T.freezeStart);
  const ringR = t >= T.bladeDrop ? (t - T.bladeDrop) * 2800 : 0;
  const targetPt = [W / 2, 26];

  // Sort by z so closer cards draw on top
  const sorted = [...STORM_CARDS].sort((a, b) => a.z - b.z);
  for (const card of sorted) {
    if (t < card.tSpawn) continue;
    const age = effectiveT - card.tSpawn;
    const pop = back(clamp(age / 0.26), 1.35);

    // Slight tremble at storm peak (frozen at 10.0)
    let jx = 0, jy = 0;
    if (effectiveT > 7.8 && card.id > 0) {
      const tr = seg(effectiveT, 7.8, T.freezeStart);
      const f = Math.floor(effectiveT * 24);
      jx = (hash(f * 11.3 + card.id * 5.7) - 0.5) * 5 * tr;
      jy = (hash(f * 17.9 + card.id * 3.1) - 0.5) * 5 * tr;
    }

    const p = cam.proj(card.x + jx, card.y + jy, card.z);
    if (!p) continue;

    // During collapse, each card flies along a curved emerald/cyan trail into top-center Kuro notch
    const distFromNotch = Math.hypot(p.x - targetPt[0], p.y - targetPt[1]);
    if (t >= T.collapseStart && ringR > distFromNotch * 0.45) {
      const launchT = T.collapseStart + (distFromNotch / 2600) * 0.48;
      const flyDur = 0.46 + (distFromNotch / 2200) * 0.24;
      const fp = clamp((t - launchT) / flyDur);
      if (fp >= 1) continue;

      const u = eio(fp);
      // Curved control point bowed outward cleanly by stream
      const side = p.x >= W / 2 ? 1 : -1;
      const ctrl = [
        lerp(p.x, targetPt[0], 0.45) + side * (160 + card.stream * 90),
        lerp(p.y, targetPt[1], 0.35) - 110,
      ];
      const cur = bez2([p.x, p.y], ctrl, targetPt, u);

      // Luminous curved trail behind packet
      const trailCols = [ACCENT, '#38BDF8', '#A7F3D0'];
      const tCol = trailCols[card.stream % 3];
      const pts = [];
      for (let k = 0; k <= 8; k++) {
        const uk = clamp(u - (8 - k) * 0.032);
        pts.push(bez2([p.x, p.y], ctrl, targetPt, uk));
      }
      E.trail(g, pts, { color: tCol, width: 5.5 * (1 - u * 0.5), alpha: (1 - u * 0.65) * 0.92 });

      const morph = ss(seg(fp, 0.08, 0.42));
      drawBloatCard(g, card, cur[0], cur[1], p.s * lerp(1, 0.32, u), card.rot * (1 - u), 1 - seg(fp, 0.8, 1), 0, morph);
    } else {
      const redAmt = clamp(seg(effectiveT, 2.2, 6.2) + (card.id > 0 ? 0.35 : 0));
      const blurOut = p.s > 1.55 ? clamp((p.s - 1.55) * 0.8, 0, 0.5) : 0;
      drawBloatCard(g, card, p.x, p.y, p.s * pop, card.rot, 1 - blurOut, redAmt, 0);
    }
  }

  // Red RAM telemetry header during Bloat Storm (vanishes cleanly on collapse)
  if (t >= 2.2 && t < T.collapseStart + 0.35) {
    const a = eo(seg(t, 2.2, 2.55)) * (1 - eo(seg(t, T.collapseStart, T.collapseStart + 0.3)));
    const ramVal = Math.round(lerp(84, 612, Math.pow(seg(effectiveT, 2.2, 9.6), 0.85)));
    const procCount = Math.min(8, 1 + Math.floor(seg(effectiveT, 2.2, 8.8) * 8));
    g.save();
    g.globalAlpha = a;
    const pw = 560, ph = 54, px = W / 2 - pw / 2, py = 56;
    E.panel(g, px, py, pw, ph, { r: 27, fill: '#141720', stroke: rgba(PAL.red, 0.42), shadow: 1 });
    g.fillStyle = PAL.red;
    g.shadowColor = rgba(PAL.red, 0.8);
    g.shadowBlur = 12;
    g.beginPath();
    g.arc(px + 26, py + ph / 2, 5.5, 0, TAU);
    g.fill();
    g.shadowColor = 'transparent';

    g.fillStyle = PAL.text;
    g.font = font(18, 600, 'mono');
    g.textAlign = 'left';
    g.textBaseline = 'middle';
    g.fillText(`WEBVIEW2 MEMORY  ·  ${ramVal} MB`, px + 44, py + ph / 2 + 0.5);

    g.fillStyle = PAL.red;
    g.font = font(15, 700, 'mono');
    g.textAlign = 'right';
    g.fillText(`${procCount} PROCS`, px + pw - 24, py + ph / 2 + 0.5);
    g.restore();
  }

  // Top-center Kuro Emerald Blade & Emerging Dynamic Notch (11.0 – 14.0s)
  if (t >= T.bladeDrop) {
    const bladeIn = back(seg(t, T.bladeDrop, T.bladeDrop + 0.28), 1.3);
    const morphOpen = eo(seg(t, T.collapseStart + 0.4, T.collapseEnd - 0.1));
    const nw = lerp(220 * bladeIn, 340, morphOpen);
    const nh = lerp(7, 46, morphOpen);
    drawKuroNotch(g, nw, nh, {
      tuck: 1 - morphOpen,
      glowA: lerp(1.1, 0.45, morphOpen),
      mode: 'ready',
      t,
    });
  }
}

// ─── Act 3: Architectural Triad — Giant Inter Tight Numbers (14.0 – 19.0 s) ───
function renderNumbers(g, t) {
  E.bg(g, { lift: 0.95, cool: 0.4 });
  const push = lerp(1.0, 1.07, seg(t, T.num1, T.mediaStart));
  E.grid(g, { ox: W / 2, oy: H / 2, scale: push, module: 48, alpha: 0.72 });

  const slides = [
    { t0: T.num1, t1: T.num2, num: '2.0 MB', kicker: 'PURE RUST', sub: 'STANDALONE WINDOWS BINARY' },
    { t0: T.num2, t1: T.num3, num: '0', kicker: 'WEBVIEW2', sub: 'ZERO EMBEDDED BROWSER PROCESSES' },
    { t0: T.num3, t1: T.mediaStart, num: '44 MB', kicker: 'DIRECT2D', sub: 'HARDWARE DIRECTCOMPOSITION SHELL' },
  ];

  const active = slides.find(s => t >= s.t0 && t < s.t1) || slides[slides.length - 1];
  const localT = t - active.t0;
  const dur = active.t1 - active.t0;
  const enter = eo(seg(localT, 0, 0.18));
  const exit = 1 - ei(seg(localT, dur - 0.16, dur));
  const sc = lerp(0.92, 1.02, eo(seg(localT, 0, dur)));

  // Soft emerald backlight centered behind monumental number
  E.glow(g, W / 2, H * 0.49, 540, ACCENT, 0.16 * enter * exit);

  g.save();
  g.globalAlpha = enter * exit;
  g.translate(W / 2, H * 0.52);
  g.scale(sc, sc);

  // Kicker label in tracked mono
  g.fillStyle = ACCENT;
  g.font = font(20, 600, 'mono');
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  if (g.letterSpacing !== undefined) g.letterSpacing = '5px';
  g.fillText(active.kicker, 0, -148);
  if (g.letterSpacing !== undefined) g.letterSpacing = '0px';

  // Monumental scrambled number locking digit-by-digit
  const chars = [...active.num];
  const locks = chars.map((_, i) => 0.14 + i * 0.055);
  g.shadowColor = rgba(ACCENT, 0.35);
  g.shadowBlur = 42;
  E.scramble(g, active.num, 0, 56, localT, locks, {
    px: 224,
    wt: 600,
    fam: 'disp',
    align: 'center',
    tracking: -0.045,
    colorOf: (i) => /[0-9.]/.test(chars[i]) ? ACCENT : PAL.text,
  });
  g.shadowColor = 'transparent';

  // Bottom mono engineering line
  const subA = eo(seg(localT, 0.25, 0.5));
  g.globalAlpha = enter * exit * subA;
  g.fillStyle = PAL.dim;
  g.font = font(18, 500, 'mono');
  if (g.letterSpacing !== undefined) g.letterSpacing = '3px';
  g.fillText(active.sub, 0, 126);
  if (g.letterSpacing !== undefined) g.letterSpacing = '0px';
  g.restore();

  // Persistent live Kuro notch anchored at top-center
  drawKuroNotch(g, 320, 44, { mode: 'idle', t, glowA: 0.3 });
}

// ─── Act 4: Hero Media Island & Hover-to-Peek (19.0 – 22.5 s) ───
function drawMediaHeroCanvas(t, localT) {
  const cw = 1360, ch = 580;
  const [c, g] = E.buf('mediaHero', cw, ch);
  g.clearRect(0, 0, cw, ch);

  // Sleek dark frameless monitor bezel stage
  E.panel(g, 20, 12, cw - 40, ch - 24, { r: 28, fill: '#0E1117', stroke: 'rgba(255,255,255,0.12)', shadow: 0.7 });
  // Subtle grid inside desktop frame
  E.grid(g, { ox: cw / 2, oy: ch / 2, scale: 0.85, module: 48, alpha: 0.45, rect: [24, 16, cw - 48, ch - 32] });

  // Simulated browser tabs neatly unobstructed on left & right of expanded Media Island
  const tabLabels = ['kuro-rust', 'index.html', 'Direct2D', 'Cargo.toml'];
  tabLabels.forEach((lbl, idx) => {
    const tx = idx < 2 ? 42 + idx * 144 : cw - 322 + (idx - 2) * 144;
    E.panel(g, tx, 28, 134, 34, { r: 10, fill: '#161B26', stroke: 'rgba(255,255,255,0.07)', shadow: 0, hi: 0 });
    g.fillStyle = PAL.dim;
    g.font = font(13, 500, 'mono');
    g.textAlign = 'left';
    g.textBaseline = 'middle';
    g.fillText(lbl, tx + 14, 45);
  });

  // Kuro Dynamic Notch smoothly blooming on hover into Media Island!
  const bloom = back(seg(localT, 0.45, 1.05), 1.25);
  const nw = lerp(310, 650, clamp(bloom));
  const nh = lerp(44, 146, clamp(bloom));
  const nx = cw / 2 - nw / 2;
  const ny = 12;

  E.glow(g, cw / 2, ny + nh * 0.65, 360, ACCENT, 0.25 * clamp(bloom));
  g.fillStyle = '#050608';
  g.shadowColor = 'rgba(0,0,0,0.85)';
  g.shadowBlur = 44;
  g.shadowOffsetY = 18;
  g.beginPath();
  g.roundRect(nx, ny, nw, nh, [0, 0, 28, 28]);
  g.fill();
  g.shadowColor = 'transparent';
  g.strokeStyle = rgba(ACCENT, 0.35 * clamp(bloom) + 0.1);
  g.lineWidth = 1.4;
  g.beginPath();
  g.roundRect(nx + 0.5, ny, nw - 1, nh - 0.5, [0, 0, 28, 28]);
  g.stroke();

  // Top status strip inside expanded notch
  const bodyA = eo(seg(localT, 0.72, 1.15));
  if (bodyA > 0.02) {
    g.save();
    g.globalAlpha = bodyA;

    // Header row inside notch
    g.fillStyle = ACCENT;
    g.beginPath();
    g.arc(nx + 28, ny + 26, 4.5, 0, TAU);
    g.fill();
    g.fillStyle = PAL.dim;
    g.font = font(13, 600, 'mono');
    g.textAlign = 'left';
    g.textBaseline = 'middle';
    g.fillText('NOW PLAYING  ·  WASAPI LOOPBACK', nx + 42, ny + 26);

    g.textAlign = 'right';
    g.fillStyle = PAL.text;
    g.fillText('09:42 PM   ·   94%', nx + nw - 24, ny + 26);

    // Non-overlapping Media Row: Album Art | Title & Artist | Timer Chip + Beat-Reactive Spectrum
    const artX = nx + 24, artY = ny + 52, artS = 70;
    const agr = g.createLinearGradient(artX, artY, artX + artS, artY + artS);
    agr.addColorStop(0, '#10B981');
    agr.addColorStop(0.5, '#0EA5E9');
    agr.addColorStop(1, '#6366F1');
    g.fillStyle = agr;
    rr(g, artX, artY, artS, artS, 14);
    g.fill();
    g.strokeStyle = 'rgba(255,255,255,0.28)';
    g.lineWidth = 1;
    rr(g, artX + 0.5, artY + 0.5, artS - 1, artS - 1, 14);
    g.stroke();

    // Inner vinyl highlight ring on album art
    g.strokeStyle = 'rgba(255,255,255,0.35)';
    g.lineWidth = 2;
    g.beginPath();
    g.arc(artX + artS / 2, artY + artS / 2, 18, 0, TAU);
    g.stroke();

    // Track info
    g.textAlign = 'left';
    g.fillStyle = PAL.text;
    g.font = font(24, 700, 'ui');
    g.fillText('Midnight Pulse', artX + artS + 20, artY + 22);
    g.fillStyle = PAL.dim;
    g.font = font(15, 500, 'ui');
    g.fillText('Neon Harbour · Lossless', artX + artS + 20, artY + 48);

    // Timer pill chip (strictly separated from spectrum!)
    const chipX = nx + nw - 224, chipY = artY + 18;
    E.panel(g, chipX, chipY, 72, 30, { r: 15, fill: '#12161F', stroke: rgba(ACCENT, 0.3), shadow: 0, hi: 0 });
    g.fillStyle = ACCENT;
    g.font = font(14, 600, 'mono');
    g.textAlign = 'center';
    g.fillText('02:14', chipX + 36, chipY + 15.5);

    // Beat-reactive 12-bar emerald spectrum equalizer synced to 120 BPM
    const beatPhase = (t / BEAT) % 1;
    const beatKick = Math.exp(-beatPhase * 5.5);
    const sx0 = nx + nw - 134;
    for (let i = 0; i < 12; i++) {
      const wave = 0.28 + 0.72 * Math.abs(Math.sin(t * 9.0 + i * 0.85));
      const bh = clamp((10 + 38 * wave * (0.55 + 0.65 * beatKick)), 6, 46);
      const col = i > 8 ? '#38BDF8' : ACCENT;
      g.fillStyle = col;
      g.shadowColor = rgba(col, 0.55);
      g.shadowBlur = 8;
      rr(g, sx0 + i * 9, artY + 35 - bh / 2, 5, bh, 2.5);
      g.fill();
    }
    g.shadowColor = 'transparent';
    g.restore();
  }

  // Lower subtle spec pills on the simulated desktop canvas
  const badges = [
    ['HOVER TO PEEK', '130 MS DWELL'],
    ['AUTO-TUCK', '10S → 5 PX HAIRLINE'],
    ['CLICK-THROUGH', 'WIN32 SETWINDOWRGN'],
  ];
  const cardA = eo(seg(localT, 0.9, 1.4));
  badges.forEach(([k, v], i) => {
    const bx = 110 + i * 392, by = 320, bw = 356, bh = 110;
    const p = back(seg(localT, 0.9 + i * 0.14, 1.3 + i * 0.14), 1.2);
    g.save();
    g.globalAlpha = cardA * clamp(p);
    E.panel(g, bx, by + (1 - clamp(p)) * 22, bw, bh, { r: 16, fill: '#121620', stroke: 'rgba(255,255,255,0.09)', shadow: 0.7 });
    g.fillStyle = ACCENT;
    g.font = font(13, 600, 'mono');
    g.textAlign = 'left';
    g.fillText(k, bx + 22, by + 38);
    g.fillStyle = PAL.text;
    g.font = font(21, 600, 'ui');
    g.fillText(v, bx + 22, by + 74);
    g.restore();
  });

  return c;
}

function renderMediaHero(g, t) {
  const localT = t - T.mediaStart;
  E.bg(g, { lift: 0.95, cool: 0.5 });
  E.grid(g, { ox: W / 2, oy: H / 2, scale: 1.0, module: 48, alpha: 0.72 });

  const src = drawMediaHeroCanvas(t, localT);
  const rotY = lerp(-0.28, 0.0, eo(seg(localT, 0.0, 1.3)));
  const exitP = ei(seg(localT, 2.95, 3.25));

  const [perspCanvas, pg] = E.buf('mediaPersp', W, H);
  pg.clearRect(0, 0, W, H);
  E.perspective(pg, src, W / 2, H * 0.45 - exitP * 40, 1360 * (1 - exitP * 0.08), 580 * (1 - exitP * 0.08), rotY, {
    slices: 96,
    dist: 2.3,
    alpha: 1 - exitP,
  });

  // Diagonal light reveal sweep across hero surface (<= 1.25s, soft glint <= 20%)
  const sweepP = clamp(seg(localT, 0.0, 1.25));
  if (sweepP < 0.99) {
    E.lightReveal(g, perspCanvas, 0, 0, W, H, sweepP, { base: 0.14, soft: 420, band: 160, glint: 0.19, angle: 0.48 });
  } else {
    g.drawImage(perspCanvas, 0, 0);
  }
}

// ─── Act 5: Living Pulse Engine (22.5 – 26.0 s) ───
function renderLivingPulses(g, t) {
  const localT = t - T.pulsesStart;
  E.bg(g, { lift: 0.95, cool: 0.45 });
  // Smooth lateral camera glide across the 3 floating pills
  const trackX = lerp(90, -90, eio(seg(localT, 0, 3.5)));
  E.grid(g, { ox: W / 2 + trackX * 0.5, oy: H / 2, scale: 1.02, module: 48, alpha: 0.75 });

  drawKuroNotch(g, 330, 44, { mode: 'ready', t, glowA: 0.42 });

  const pills = [
    {
      t0: T.pulse1,
      badge: 'WI-FI',
      title: 'Signal Dropped — 48%',
      detail: 'Native Win32 WLAN · Real-time tier monitor',
      action: 'Networks',
      y: 230,
      xOff: -120,
      countdown: false,
    },
    {
      t0: T.pulse2,
      badge: 'PRIVACY',
      title: 'Microphone Active · Studio App',
      detail: 'Windows ConsentStore instant flash',
      action: 'Mute',
      y: 410,
      xOff: 10,
      countdown: false,
    },
    {
      t0: T.pulse3,
      badge: 'DOWNLOAD',
      title: 'Kuro-v0.2-Setup.zip Ready',
      detail: '7s hover-locked action pill · Exact Explorer select',
      action: 'Reveal',
      y: 590,
      xOff: 120,
      countdown: true,
    },
  ];

  const exitA = 1 - ei(seg(localT, 3.22, 3.5));

  pills.forEach((p, idx) => {
    const dt = t - p.t0;
    if (dt < -0.1) return;
    const pop = back(clamp(dt / 0.34), 1.3);
    const pw = 760, ph = 112;
    const cx = W / 2 + p.xOff + trackX;
    const px = cx - pw / 2;
    const py = lerp(42, p.y, clamp(pop));

    // Curved luminous emerald connector trail from top-center notch to each pulse pill
    const pts = [];
    for (let k = 0; k <= 12; k++) {
      const u = k / 12;
      pts.push(bez2([W / 2, 44], [W / 2 + p.xOff * 0.5, p.y * 0.45], [cx, py], u * clamp(pop)));
    }
    E.trail(g, pts, { color: ACCENT, width: 3.5, alpha: 0.52 * exitA });

    g.save();
    g.globalAlpha = clamp(dt / 0.14) * exitA;
    // Obsidian pulse pill
    E.panel(g, px, py, pw, ph, {
      r: 26,
      fill: '#0D1016',
      stroke: idx === 2 ? rgba(ACCENT, 0.52) : 'rgba(255,255,255,0.12)',
      shadow: 1.0,
    });

    // Badge pill
    const bw = 114, bh = 36;
    E.panel(g, px + 24, py + ph / 2 - bh / 2, bw, bh, {
      r: 18,
      fill: rgba(ACCENT, 0.16),
      stroke: rgba(ACCENT, 0.4),
      shadow: 0,
      hi: 0,
    });
    g.fillStyle = ACCENT;
    g.font = font(14, 700, 'mono');
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.fillText(p.badge, px + 24 + bw / 2, py + ph / 2 + 0.5);

    // Title & detail
    g.textAlign = 'left';
    g.fillStyle = PAL.text;
    g.font = font(24, 600, 'ui');
    g.fillText(p.title, px + 156, py + 42);
    g.fillStyle = PAL.dim;
    g.font = font(16, 400, 'ui');
    g.fillText(p.detail, px + 156, py + 74);

    // Right action button
    const ax = px + pw - 144, ay = py + ph / 2 - 22, aw = 118, ah = 44;
    g.fillStyle = rgba(ACCENT, 0.22);
    rr(g, ax, ay, aw, ah, 22);
    g.fill();
    g.strokeStyle = rgba(ACCENT, 0.65);
    g.lineWidth = 1.2;
    rr(g, ax + 0.5, ay + 0.5, aw - 1, ah - 1, 22);
    g.stroke();
    g.fillStyle = ACCENT;
    g.font = font(16, 700, 'ui');
    g.textAlign = 'center';
    g.fillText(p.action, ax + aw / 2, ay + ah / 2 + 0.5);

    // 7s countdown hairline on Download Reveal pill
    if (p.countdown) {
      const rem = 1 - clamp(dt / 7.0);
      g.fillStyle = ACCENT;
      g.shadowColor = rgba(ACCENT, 0.7);
      g.shadowBlur = 10;
      rr(g, px + 26, py + ph - 5, (pw - 52) * rem, 3.5, 2);
      g.fill();
      g.shadowColor = 'transparent';
    }
    g.restore();
  });
}

// ─── Act 6 & 7: System Clarity + Smart Layouts + Put-Away + 5px Auto-Tuck + Hero Title (26.0 – 36.0 s) ───
function renderClarityAndEnding(g, t) {
  const localT = t - T.clarityStart;
  E.bg(g, { lift: 0.92, cool: 0.35 });

  // Gentle crane settle into quiet final grid
  const zoom = t < T.putAwayStart
    ? lerp(1.04, 1.0, eo(seg(localT, 0, 1.2)))
    : lerp(1.0, 0.97, ss(seg(t, T.putAwayStart, T.end)));
  E.grid(g, { ox: W / 2, oy: H / 2, scale: zoom, module: 48, alpha: 0.74 });

  // 3 Clarity modules (retract upward beat-by-beat during Put-Away 30.0–31.35s)
  const cardW = 500, cardH = 440, gap = 36;
  const startX = W / 2 - (cardW * 3 + gap * 2) / 2;
  const baseY = 235;

  const drawCardShell = (idx, kicker, title, drawBody) => {
    const enterT = T.clarityStart + idx * 0.14;
    const retractT = T.putAwayStart + idx * 0.42;
    if (t < enterT || t > retractT + 0.42) return;

    const pop = back(seg(t, enterT, enterT + 0.36), 1.25);
    const ret = ei(seg(t, retractT, retractT + 0.36));

    const cx0 = startX + idx * (cardW + gap) + cardW / 2;
    const cy0 = baseY + cardH / 2;
    const cx = lerp(cx0, W / 2, ret);
    const cy = lerp(cy0 + (1 - clamp(pop)) * 42, 34, ret);
    const sc = lerp(clamp(pop), 0.12, ret);
    const a = clamp(seg(t, enterT, enterT + 0.18)) * (1 - seg(ret, 0.78, 1));

    if (ret > 0.05) {
      const pts = [];
      for (let k = 0; k <= 8; k++) {
        const u = clamp(ret - (8 - k) * 0.035);
        pts.push([lerp(cx0, W / 2, u), lerp(cy0, 34, u)]);
      }
      E.trail(g, pts, { color: ACCENT, width: 5, alpha: (1 - ret) * 0.85 });
    }

    g.save();
    g.globalAlpha = a;
    g.translate(cx, cy);
    g.scale(sc, sc);
    E.panel(g, -cardW / 2, -cardH / 2, cardW, cardH, {
      r: 22,
      fill: '#10141C',
      stroke: 'rgba(255,255,255,0.11)',
      shadow: 1.0,
    });
    g.fillStyle = ACCENT;
    g.font = font(13, 700, 'mono');
    g.textAlign = 'left';
    g.textBaseline = 'middle';
    if (g.letterSpacing !== undefined) g.letterSpacing = '2.5px';
    g.fillText(kicker, -cardW / 2 + 28, -cardH / 2 + 36);
    if (g.letterSpacing !== undefined) g.letterSpacing = '0px';

    g.fillStyle = PAL.text;
    g.font = font(27, 700, 'ui');
    g.fillText(title, -cardW / 2 + 28, -cardH / 2 + 74);

    g.fillStyle = 'rgba(255,255,255,0.07)';
    g.fillRect(-cardW / 2 + 28, -cardH / 2 + 102, cardW - 56, 1);

    drawBody(g, -cardW / 2 + 28, -cardH / 2 + 124, cardW - 56, cardH - 150);
    g.restore();
  };

  // Card 0: Storage Radar
  drawCardShell(0, 'STORAGE RADAR', '14.2 GB Reclaimable', (cg, x, y, w) => {
    const items = [
      ['Downloads/models.zip', '6.4 GB', 0.92],
      ['build-cache/target', '4.8 GB', 0.72],
      ['4 Exact Duplicates', '3.0 GB', 0.48],
    ];
    items.forEach(([name, sz, frac], i) => {
      const iy = y + i * 86;
      const barP = eo(seg(t, T.clarityStart + 0.35 + i * 0.18, T.clarityStart + 0.9 + i * 0.18));
      cg.fillStyle = PAL.text;
      cg.font = font(16, 500, 'mono');
      cg.textAlign = 'left';
      cg.fillText(name, x, iy + 12);
      cg.fillStyle = ACCENT;
      cg.textAlign = 'right';
      cg.fillText(sz, x + w, iy + 12);

      cg.fillStyle = 'rgba(255,255,255,0.07)';
      rr(cg, x, iy + 32, w, 10, 5);
      cg.fill();
      cg.fillStyle = i === 0 ? ACCENT : '#6EE7B7';
      rr(cg, x, iy + 32, w * frac * barP, 10, 5);
      cg.fill();
    });
    // Native Reveal badge
    E.panel(cg, x, y + 264, 198, 36, { r: 18, fill: rgba(ACCENT, 0.15), stroke: rgba(ACCENT, 0.45), shadow: 0, hi: 0 });
    cg.fillStyle = ACCENT;
    cg.font = font(14, 600, 'mono');
    cg.textAlign = 'center';
    cg.fillText('EXACT EXPLORER SELECT', x + 99, y + 282.5);
  });

  // Card 1: Behind My Back
  drawCardShell(1, 'BEHIND MY BACK', 'Live Privacy Audit', (cg, x, y, w) => {
    const rows = [
      ['MIC', 'Discord.exe', '2m ago', true],
      ['CAM', 'No active apps', 'Clean', false],
      ['NET', '14.8 MB/s TCP', 'Active', true],
      ['WAKE', 'No sleep locks', 'Clean', false],
    ];
    rows.forEach(([tag, app, status, lit], i) => {
      const ry = y + i * 74;
      const rowA = eo(seg(t, T.clarityStart + 0.3 + i * 0.2, T.clarityStart + 0.65 + i * 0.2));
      cg.save();
      cg.globalAlpha *= rowA;
      E.panel(cg, x, ry, w, 58, {
        r: 14,
        fill: '#161B26',
        stroke: lit ? rgba(ACCENT, 0.35) : 'rgba(255,255,255,0.07)',
        shadow: 0,
        hi: 0,
      });
      cg.fillStyle = lit ? ACCENT : PAL.dim;
      cg.font = font(13, 700, 'mono');
      cg.textAlign = 'left';
      cg.fillText(tag, x + 16, ry + 29);

      cg.fillStyle = PAL.text;
      cg.font = font(16, 600, 'ui');
      cg.fillText(app, x + 76, ry + 29);

      cg.fillStyle = lit ? ACCENT : PAL.mute;
      cg.font = font(13, 600, 'mono');
      cg.textAlign = 'right';
      cg.fillText(status, x + w - 16, ry + 29);
      cg.restore();
    });
  });

  // Card 2: Smart Window Layouts (3 messy windows magnetically snap to Code 65/35 at 27.5s!)
  drawCardShell(2, 'SMART LAYOUTS', '1-Click Code 65/35', (cg, x, y, w, h) => {
    const snap = back(seg(t, T.layoutSnap, T.layoutSnap + 0.42), 1.25);
    const deskH = h - 54;
    // Mini monitor plane
    E.panel(cg, x, y, w, deskH, { r: 14, fill: '#0A0D13', stroke: 'rgba(255,255,255,0.09)', shadow: 0, hi: 0 });
    const pad = 12, iw = w - pad * 2, ih = deskH - pad * 2;
    const wins = [
      {
        label: 'EDITOR · 65%',
        from: [x + 28, y + 36, iw * 0.56, ih * 0.66],
        to: [x + pad, y + pad, iw * 0.64 - 4, ih],
      },
      {
        label: 'TERMINAL',
        from: [x + 150, y + 74, iw * 0.48, ih * 0.5],
        to: [x + pad + iw * 0.64 + 4, y + pad, iw * 0.36 - 4, ih * 0.5 - 4],
      },
      {
        label: 'DOCS',
        from: [x + 76, y + 104, iw * 0.44, ih * 0.45],
        to: [x + pad + iw * 0.64 + 4, y + pad + ih * 0.5 + 4, iw * 0.36 - 4, ih * 0.5 - 4],
      },
    ];
    wins.forEach((win, i) => {
      const wx = lerp(win.from[0], win.to[0], clamp(snap));
      const wy = lerp(win.from[1], win.to[1], clamp(snap));
      const ww = lerp(win.from[2], win.to[2], clamp(snap));
      const wh = lerp(win.from[3], win.to[3], clamp(snap));
      const snapped = snap > 0.7;
      E.panel(cg, wx, wy, ww, wh, {
        r: 10,
        fill: i === 0 ? '#16202A' : '#141923',
        stroke: snapped ? rgba(ACCENT, 0.7) : 'rgba(255,255,255,0.14)',
        shadow: 0.4,
        hi: 0,
      });
      cg.fillStyle = snapped ? ACCENT : PAL.dim;
      cg.font = font(12, 700, 'mono');
      cg.textAlign = 'left';
      cg.fillText(win.label, wx + 12, wy + 22);
    });

    // Bottom preset chips
    const presets = ['50/50', 'Code 65/35', 'Focus 75%', '2×2'];
    presets.forEach((pr, i) => {
      const active = i === 1 && t >= T.layoutSnap - 0.1;
      const bw = 104, bx = x + i * 112, by = y + deskH + 14;
      E.panel(cg, bx, by, bw, 34, {
        r: 17,
        fill: active ? rgba(ACCENT, 0.22) : '#141822',
        stroke: active ? rgba(ACCENT, 0.75) : 'rgba(255,255,255,0.08)',
        shadow: 0,
        hi: 0,
      });
      cg.fillStyle = active ? ACCENT : PAL.dim;
      cg.font = font(12.5, 600, 'mono');
      cg.textAlign = 'center';
      cg.fillText(pr, bx + bw / 2, by + 17.5);
    });
  });

  // Top-center Kuro Notch → Smooth 5px Auto-Tuck at 31.4s!
  const tuckP = eio(seg(t, T.tuckStart, T.tuckStart + 0.55));
  drawKuroNotch(g, 330, 44, {
    tuck: tuckP,
    mode: 'idle',
    t,
    glowA: lerp(0.4, 0.85, tuckP),
  });

  // Rising auto-tuck shimmer wave at 31.4–32.2s
  if (t >= T.tuckStart && t < T.tuckStart + 0.85) {
    const u = seg(t, T.tuckStart, T.tuckStart + 0.85);
    g.save();
    g.strokeStyle = rgba(ACCENT, (1 - u) * 0.75);
    g.lineWidth = 2;
    const sw = 180 + u * 260;
    g.beginPath();
    g.moveTo(W / 2 - sw / 2, 10 + (1 - u) * 28);
    g.lineTo(W / 2 + sw / 2, 10 + (1 - u) * 28);
    g.stroke();
    g.restore();
  }

  // Final Hero Title Card (31.8 – 36.0s): clean light-swept Kuro brand plate
  if (t >= T.heroStart) {
    const ht = t - T.heroStart;
    const [hc, hg] = E.buf('heroPlate', 1200, 520);
    hg.clearRect(0, 0, 1200, 520);

    // Custom Kuro obsidian squircle app icon
    if (ASSETS.icon && ASSETS.icon.complete && ASSETS.icon.naturalWidth > 0) {
      hg.save();
      hg.shadowColor = rgba(ACCENT, 0.42);
      hg.shadowBlur = 36;
      hg.drawImage(ASSETS.icon, 600 - 66, 28, 132, 132);
      hg.restore();
    }

    // Monumental KURO wordmark
    hg.fillStyle = PAL.text;
    hg.font = font(142, 700, 'disp');
    hg.textAlign = 'center';
    hg.textBaseline = 'middle';
    if (hg.letterSpacing !== undefined) hg.letterSpacing = '-5px';
    hg.fillText('KURO', 600, 258);
    if (hg.letterSpacing !== undefined) hg.letterSpacing = '0px';

    // Emerald rule + crisp engineering subtitle
    hg.fillStyle = ACCENT;
    rr(hg, 600 - 54, 336, 108, 3.5, 2);
    hg.fill();

    hg.fillStyle = PAL.text;
    hg.font = font(28, 500, 'ui');
    hg.fillText('Pure Rust. Zero WebView. Windows 11.', 600, 386);

    hg.fillStyle = PAL.dim;
    hg.font = font(18, 500, 'mono');
    if (hg.letterSpacing !== undefined) hg.letterSpacing = '3px';
    hg.fillText('2.0 MB STANDALONE  ·  FREE & OPEN SOURCE (MIT)  ·  GITHUB.COM/PROBOTISOP/KURO', 600, 444);
    if (hg.letterSpacing !== undefined) hg.letterSpacing = '0px';

    // Soft emerald hero aura
    E.glow(g, W / 2, H * 0.52, 520, ACCENT, 0.14 * eo(seg(ht, 0, 0.9)));

    const sweepP = clamp(seg(ht, 0, 1.15));
    const dx = W / 2 - 600, dy = H / 2 - 236;
    if (sweepP < 0.99) {
      E.lightReveal(g, hc, dx, dy, 1200, 520, sweepP, { base: 0.04, soft: 360, band: 140, glint: 0.18, angle: 0.42 });
    } else {
      g.drawImage(hc, dx, dy);
    }
  }
}

// ─── Active Caption Toast (strictly never over giant numbers or hero title) ───
function renderCaption(g, t) {
  for (const cue of CUES) {
    if (t >= cue.t0 && t <= cue.t1) {
      const fin = clamp((t - cue.t0) / 0.18);
      const fout = clamp((cue.t1 - t) / 0.18);
      const a = Math.min(fin, fout);
      E.toast(g, cue.text, a, { y: H - 54, px: 36, dense: t < T.freezeStart ? 1 : 0 });
      break;
    }
  }
}

// ─── Main Deterministic Render Entrypoint ───
export function renderFilm(g, t) {
  g.setTransform(1, 0, 0, 1, 0, 0);
  if (t < T.num1) {
    renderStormAndCollapse(g, t);
  } else if (t < T.mediaStart) {
    renderNumbers(g, t);
  } else if (t < T.pulsesStart) {
    renderMediaHero(g, t);
  } else if (t < T.clarityStart) {
    renderLivingPulses(g, t);
  } else {
    renderClarityAndEnding(g, t);
  }

  renderCaption(g, t);
  E.vignette(g, 0.52);
}

// ─── Readcheck boxes for automated reading-time verification ───
export function getTexts(t) {
  const out = [];
  if (t >= T.num1 && t < T.num2) {
    out.push({ id: 'n1', text: '2.0 MB PURE RUST', x0: 460, y0: 360, x1: 1460, y1: 680 });
  } else if (t >= T.num2 && t < T.num3) {
    out.push({ id: 'n2', text: '0 WEBVIEW2', x0: 460, y0: 360, x1: 1460, y1: 680 });
  } else if (t >= T.num3 && t < T.mediaStart) {
    out.push({ id: 'n3', text: '44 MB DIRECT2D', x0: 460, y0: 360, x1: 1460, y1: 680 });
  } else if (t >= T.heroStart) {
    out.push({ id: 'hero', text: 'KURO Pure Rust. Zero WebView. Windows 11.', x0: 360, y0: 340, x1: 1560, y1: 760 });
  }
  return out;
}
