use super::d2d::{D2dRenderer, FontSlot};
use super::{Palette, RectF, Rgba};

/// Solid filled SF-Symbol-style vector glyphs (zero thin wireframe icons)
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub enum Glyph {
    Play,
    Pause,
    Prev,
    Next,
    Speaker,
    SpeakerMute,
    Mic,
    MicMute,
    Wifi,
    Bluetooth,
    Search,
    Settings,
    Sparkle,
    Gauge,
    Clipboard,
    Layers,
    Home,
    Close,
    Check,
    Bell,
    Clock,
    Bolt,
    Sun,
    Monitor,
}

pub fn draw_glyph(r: &D2dRenderer, g: Glyph, cx: f32, cy: f32, s: f32, c: Rgba) {
    let h = s * 0.5;
    match g {
        Glyph::Play => {
            r.fill_polygon(
                &[
                    (cx - h * 0.52, cy - h * 0.78),
                    (cx + h * 0.78, cy),
                    (cx - h * 0.52, cy + h * 0.78),
                ],
                c,
            );
        }
        Glyph::Pause => {
            let bw = (s * 0.24).max(2.2);
            let bh = s * 0.76;
            r.fill_rrect(RectF::new(cx - bw - 1.4, cy - bh * 0.5, bw, bh), 1.4, c);
            r.fill_rrect(RectF::new(cx + 1.4, cy - bh * 0.5, bw, bh), 1.4, c);
        }
        Glyph::Prev => {
            let bw = (s * 0.16).max(1.8);
            let bh = s * 0.68;
            r.fill_rrect(RectF::new(cx - h * 0.76, cy - bh * 0.5, bw, bh), 1.0, c);
            r.fill_polygon(
                &[
                    (cx + h * 0.66, cy - bh * 0.5),
                    (cx - h * 0.44, cy),
                    (cx + h * 0.66, cy + bh * 0.5),
                ],
                c,
            );
        }
        Glyph::Next => {
            let bw = (s * 0.16).max(1.8);
            let bh = s * 0.68;
            r.fill_polygon(
                &[
                    (cx - h * 0.66, cy - bh * 0.5),
                    (cx + h * 0.44, cy),
                    (cx - h * 0.66, cy + bh * 0.5),
                ],
                c,
            );
            r.fill_rrect(RectF::new(cx + h * 0.76 - bw, cy - bh * 0.5, bw, bh), 1.0, c);
        }
        Glyph::Speaker | Glyph::SpeakerMute => {
            // Solid speaker cone
            r.fill_polygon(
                &[
                    (cx - h * 0.85, cy - h * 0.30),
                    (cx - h * 0.36, cy - h * 0.30),
                    (cx + h * 0.14, cy - h * 0.74),
                    (cx + h * 0.14, cy + h * 0.74),
                    (cx - h * 0.36, cy + h * 0.30),
                    (cx - h * 0.85, cy + h * 0.30),
                ],
                c,
            );
            if matches!(g, Glyph::Speaker) {
                r.draw_arc(cx + h * 0.12, cy, h * 0.42, -52.0, 104.0, 1.5, c);
                r.draw_arc(cx + h * 0.12, cy, h * 0.74, -52.0, 104.0, 1.5, c.with_alpha(c.a * 0.7));
            } else {
                r.draw_line(cx + h * 0.32, cy - h * 0.35, cx + h * 0.86, cy + h * 0.35, 1.6, c);
                r.draw_line(cx + h * 0.86, cy - h * 0.35, cx + h * 0.32, cy + h * 0.35, 1.6, c);
            }
        }
        Glyph::Mic | Glyph::MicMute => {
            let cw = s * 0.36;
            let ch = s * 0.58;
            r.fill_rrect(RectF::new(cx - cw * 0.5, cy - h * 0.82, cw, ch), cw * 0.5, c);
            r.draw_arc(cx, cy - h * 0.05, h * 0.48, 0.0, 180.0, 1.5, c);
            r.draw_line(cx, cy + h * 0.43, cx, cy + h * 0.80, 1.5, c);
            r.draw_line(cx - h * 0.32, cy + h * 0.80, cx + h * 0.32, cy + h * 0.80, 1.5, c);
            if matches!(g, Glyph::MicMute) {
                r.draw_line(cx - h * 0.78, cy - h * 0.72, cx + h * 0.78, cy + h * 0.72, 1.7, c);
            }
        }
        Glyph::Wifi => {
            let by = cy + h * 0.52;
            r.fill_circle(cx, by, (s * 0.11).max(1.5), c);
            r.draw_arc(cx, by, s * 0.34, -135.0, 90.0, 1.7, c);
            r.draw_arc(cx, by, s * 0.60, -135.0, 90.0, 1.7, c.with_alpha(c.a * 0.78));
        }
        Glyph::Bluetooth => {
            r.draw_line(cx, cy - h * 0.78, cx, cy + h * 0.78, 1.5, c);
            r.draw_line(cx, cy - h * 0.78, cx + h * 0.48, cy - h * 0.34, 1.5, c);
            r.draw_line(cx + h * 0.48, cy - h * 0.34, cx - h * 0.42, cy + h * 0.34, 1.5, c);
            r.draw_line(cx, cy + h * 0.78, cx + h * 0.48, cy + h * 0.34, 1.5, c);
            r.draw_line(cx + h * 0.48, cy + h * 0.34, cx - h * 0.42, cy - h * 0.34, 1.5, c);
        }
        Glyph::Search => {
            let rad = s * 0.28;
            let scx = cx - h * 0.14;
            let scy = cy - h * 0.14;
            r.stroke_circle(scx, scy, rad, 1.8, c);
            r.draw_line(
                scx + rad * 0.72,
                scy + rad * 0.72,
                cx + h * 0.72,
                cy + h * 0.72,
                2.0,
                c,
            );
        }
        Glyph::Settings => {
            r.stroke_circle(cx, cy, s * 0.28, 2.2, c);
            for i in 0..6 {
                let a = (i as f32) * 60.0f32.to_radians();
                r.fill_circle(cx + a.cos() * s * 0.39, cy + a.sin() * s * 0.39, 1.4, c);
            }
        }
        Glyph::Sparkle => {
            r.fill_polygon(
                &[
                    (cx, cy - h * 0.88),
                    (cx + h * 0.24, cy - h * 0.24),
                    (cx + h * 0.88, cy),
                    (cx + h * 0.24, cy + h * 0.24),
                    (cx, cy + h * 0.88),
                    (cx - h * 0.24, cy + h * 0.24),
                    (cx - h * 0.88, cy),
                    (cx - h * 0.24, cy - h * 0.24),
                ],
                c,
            );
        }
        Glyph::Gauge => {
            r.draw_arc(cx, cy + h * 0.15, h * 0.74, 160.0, 220.0, 1.9, c);
            r.draw_line(cx, cy + h * 0.15, cx + h * 0.42, cy - h * 0.32, 1.8, c);
            r.fill_circle(cx, cy + h * 0.15, 2.0, c);
        }
        Glyph::Clipboard => {
            r.fill_rrect(
                RectF::new(cx - h * 0.62, cy - h * 0.56, s * 0.62, s * 0.74),
                2.2,
                c.with_alpha(c.a * 0.85),
            );
            r.fill_rrect(
                RectF::new(cx - h * 0.32, cy - h * 0.80, s * 0.32, s * 0.24),
                1.4,
                c,
            );
        }
        Glyph::Layers => {
            r.fill_rrect(RectF::new(cx - h * 0.72, cy - h * 0.62, s * 0.72, s * 0.28), 2.0, c);
            r.fill_rrect(
                RectF::new(cx - h * 0.72, cy - h * 0.12, s * 0.72, s * 0.26),
                2.0,
                c.with_alpha(c.a * 0.72),
            );
            r.fill_rrect(
                RectF::new(cx - h * 0.72, cy + h * 0.36, s * 0.72, s * 0.24),
                2.0,
                c.with_alpha(c.a * 0.48),
            );
        }
        Glyph::Home => {
            r.fill_polygon(
                &[
                    (cx, cy - h * 0.82),
                    (cx + h * 0.78, cy - h * 0.08),
                    (cx + h * 0.56, cy - h * 0.08),
                    (cx + h * 0.56, cy + h * 0.74),
                    (cx - h * 0.56, cy + h * 0.74),
                    (cx - h * 0.56, cy - h * 0.08),
                    (cx - h * 0.78, cy - h * 0.08),
                ],
                c,
            );
        }
        Glyph::Close => {
            r.draw_line(cx - h * 0.52, cy - h * 0.52, cx + h * 0.52, cy + h * 0.52, 1.8, c);
            r.draw_line(cx + h * 0.52, cy - h * 0.52, cx - h * 0.52, cy + h * 0.52, 1.8, c);
        }
        Glyph::Check => {
            r.draw_line(cx - h * 0.58, cy + h * 0.04, cx - h * 0.12, cy + h * 0.52, 1.9, c);
            r.draw_line(cx - h * 0.12, cy + h * 0.52, cx + h * 0.62, cy - h * 0.46, 1.9, c);
        }
        Glyph::Bell => {
            r.fill_rrect(RectF::new(cx - h * 0.54, cy - h * 0.64, s * 0.54, s * 0.56), s * 0.25, c);
            r.fill_rrect(RectF::new(cx - h * 0.72, cy + h * 0.12, s * 0.72, s * 0.20), 1.4, c);
            r.fill_circle(cx, cy + h * 0.64, (s * 0.14).max(1.5), c);
        }
        Glyph::Clock => {
            r.stroke_circle(cx, cy, h * 0.74, 1.6, c);
            r.draw_line(cx, cy, cx, cy - h * 0.44, 1.5, c);
            r.draw_line(cx, cy, cx + h * 0.36, cy + h * 0.14, 1.5, c);
        }
        Glyph::Bolt => {
            r.fill_polygon(
                &[
                    (cx + h * 0.16, cy - h * 0.86),
                    (cx - h * 0.56, cy + h * 0.08),
                    (cx - h * 0.04, cy + h * 0.08),
                    (cx - h * 0.20, cy + h * 0.86),
                    (cx + h * 0.58, cy - h * 0.10),
                    (cx + h * 0.06, cy - h * 0.10),
                ],
                c,
            );
        }
        Glyph::Sun => {
            r.fill_circle(cx, cy, s * 0.24, c);
            for i in 0..8 {
                let a = (i as f32) * 45.0f32.to_radians();
                r.draw_line(
                    cx + a.cos() * s * 0.34,
                    cy + a.sin() * s * 0.34,
                    cx + a.cos() * s * 0.48,
                    cy + a.sin() * s * 0.48,
                    1.5,
                    c,
                );
            }
        }
        Glyph::Monitor => {
            r.fill_rrect(RectF::new(cx - h * 0.78, cy - h * 0.62, s * 0.78, s * 0.52), 2.0, c);
            r.fill_rrect(RectF::new(cx - h * 0.34, cy + h * 0.52, s * 0.34, 2.0), 1.0, c);
        }
    }
}

/// Apple Watch Ultra 220-degree hardware arc dial
pub fn draw_arc_gauge(
    r: &D2dRenderer,
    cx: f32,
    cy: f32,
    rad: f32,
    pct: f32,
    value_text: &str,
    label: &str,
    sub: &str,
    color: Rgba,
    pal: &Palette,
) {
    let pct_c = pct.clamp(0.0, 100.0);
    let track = if pal.is_light {
        Rgba::new(0.0, 0.0, 0.0, 0.09)
    } else {
        Rgba::new(1.0, 1.0, 1.0, 0.11)
    };
    r.draw_arc(cx, cy, rad, 160.0, 220.0, 6.5, track);
    if pct_c > 0.5 {
        r.draw_arc(cx, cy, rad, 160.0, 220.0 * (pct_c / 100.0), 6.5, color);
    }
    r.draw_text_center(
        value_text,
        RectF::new(cx - rad, cy - 12.0, rad * 2.0, 20.0),
        FontSlot::Title,
        pal.ink,
    );
    r.draw_text_center(
        label,
        RectF::new(cx - rad, cy + 7.0, rad * 2.0, 13.0),
        FontSlot::Micro,
        pal.ink_muted,
    );
    if !sub.is_empty() {
        r.draw_text_center(
            sub,
            RectF::new(cx - rad - 10.0, cy + 20.0, (rad + 10.0) * 2.0, 13.0),
            FontSlot::Micro,
            pal.ink_dim,
        );
    }
}

/// Crisp circular ring meter (AI 5h quota & countdown)
pub fn draw_ring_gauge(
    r: &D2dRenderer,
    cx: f32,
    cy: f32,
    rad: f32,
    stroke: f32,
    pct: f32,
    center_text: &str,
    color: Rgba,
    pal: &Palette,
) {
    let track = if pal.is_light {
        Rgba::new(0.0, 0.0, 0.0, 0.09)
    } else {
        Rgba::new(1.0, 1.0, 1.0, 0.12)
    };
    r.stroke_circle(cx, cy, rad, stroke, track);
    let p = pct.clamp(0.0, 100.0);
    if p > 0.5 {
        r.draw_arc(cx, cy, rad, -90.0, 360.0 * (p / 100.0), stroke, color);
    }
    if !center_text.is_empty() {
        r.draw_text_center(
            center_text,
            RectF::new(cx - rad, cy - 8.0, rad * 2.0, 16.0),
            FontSlot::Micro,
            pal.ink,
        );
    }
}

/// 14-segment Apple Watch Ultra pill meter (Volume, Brightness, 7d Limits, App Mixer)
pub fn draw_seg_meter(
    r: &D2dRenderer,
    rect: RectF,
    pct: f32,
    segments: usize,
    active_col: Rgba,
    pal: &Palette,
) {
    let n = segments.max(4);
    let gap = 2.5f32;
    let sw = ((rect.w - gap * (n as f32 - 1.0)) / n as f32).max(2.0);
    let lit = ((pct.clamp(0.0, 100.0) / 100.0) * n as f32).round() as usize;
    let off = if pal.is_light {
        Rgba::new(0.0, 0.0, 0.0, 0.10)
    } else {
        Rgba::new(1.0, 1.0, 1.0, 0.12)
    };
    for i in 0..n {
        let x = rect.x + i as f32 * (sw + gap);
        let col = if i < lit { active_col } else { off };
        r.fill_rrect(RectF::new(x, rect.y, sw, rect.h), rect.h * 0.45, col);
    }
}

/// Animated 8-band audio visualizer bars
pub fn draw_spectrum_bars(r: &D2dRenderer, rect: RectF, bars: &[f32; 8], color: Rgba, playing: bool) {
    let gap = 2.0f32;
    let bw = ((rect.w - gap * 7.0) / 8.0).max(1.8);
    for (i, &val) in bars.iter().enumerate() {
        let lvl = if playing { val.clamp(0.14, 1.0) } else { 0.16 };
        let bh = (rect.h * lvl).max(2.5);
        let x = rect.x + i as f32 * (bw + gap);
        let y = rect.y + (rect.h - bh) * 0.5;
        r.fill_rrect(RectF::new(x, y, bw, bh), bw * 0.5, color);
    }
}

/// Battery capsule glyph
pub fn draw_battery_icon(r: &D2dRenderer, x: f32, y: f32, pct: u8, charging: bool, pal: &Palette) {
    let bw = 20.0;
    let bh = 10.0;
    r.stroke_rrect(RectF::new(x, y, bw, bh), 2.8, 1.2, pal.ink_muted);
    r.fill_rrect(RectF::new(x + bw + 1.0, y + 3.0, 2.0, 4.0), 0.8, pal.ink_muted);
    let fill_w = ((bw - 4.0) * (pct.min(100) as f32 / 100.0)).max(2.0);
    let col = if charging {
        pal.green
    } else if pct <= 20 {
        pal.red
    } else {
        pal.ink
    };
    r.fill_rrect(RectF::new(x + 2.0, y + 2.0, fill_w, bh - 4.0), 1.4, col);
}
