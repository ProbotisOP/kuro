use super::d2d::{D2dRenderer, FontSlot};
use super::glyphs::{
    draw_arc_gauge, draw_battery_icon, draw_glyph, draw_ring_gauge, draw_seg_meter,
    draw_spectrum_bars, Glyph,
};
use super::{
    clip_smart_transform, eval_quick_calc, extract_otp, extract_url, Action, BarPosition,
    FocusInput, HealthMode, HitRegion, IdleStyle, Palette, RectF, Rgba, ShellMode, SliderKind,
    SubView, SurfaceTheme, Tab, UiState,
};
use crate::pulse::{AmbientMood, PulseSeverity};
use std::time::Instant;

fn fmt_size_mb(mb: f64) -> String {
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else if mb >= 10.0 {
        format!("{:.0} MB", mb)
    } else {
        format!("{:.1} MB", mb)
    }
}

fn parse_hex_color(hex: &str) -> Option<Rgba> {
    let h = hex.trim().strip_prefix('#')?;
    if h.len() == 6 {
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        return Some(Rgba::from_rgb(r, g, b, 1.0));
    }
    if h.len() == 3 {
        let r = u8::from_str_radix(&h[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&h[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&h[2..3], 16).ok()? * 17;
        return Some(Rgba::from_rgb(r, g, b, 1.0));
    }
    None
}

fn fmt_mmss(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn push_hit(st: &mut UiState, rect: RectF, action: Action) {
    st.hit_regions.push(HitRegion {
        rect,
        action,
        is_slider: false,
    });
}

fn push_slider(st: &mut UiState, rect: RectF, action: Action) {
    st.hit_regions.push(HitRegion {
        rect,
        action,
        is_slider: true,
    });
}

fn is_hovered(st: &UiState, r: RectF) -> bool {
    r.contains(st.hover_x, st.hover_y)
}

fn draw_btn(
    d: &D2dRenderer,
    st: &mut UiState,
    r: RectF,
    label: &str,
    bg: Rgba,
    bg_hover: Rgba,
    fg: Rgba,
    rad: f32,
    slot: FontSlot,
    action: Action,
) {
    let hov = is_hovered(st, r);
    d.fill_rrect(r, rad, if hov { bg_hover } else { bg });
    d.draw_text_center(label, r, slot, fg);
    push_hit(st, r, action);
}

fn draw_icon_btn(
    d: &D2dRenderer,
    st: &mut UiState,
    r: RectF,
    g: Glyph,
    icon_size: f32,
    active: bool,
    pal: &Palette,
    action: Action,
) {
    let hov = is_hovered(st, r);
    if active {
        d.fill_rrect(r, r.h * 0.5, pal.accent.with_alpha(0.22));
    } else if hov {
        d.fill_rrect(r, r.h * 0.5, pal.bg_chip);
    }
    draw_glyph(
        d,
        g,
        r.x + r.w * 0.5,
        r.y + r.h * 0.5,
        icon_size,
        if active { pal.accent } else if hov { pal.ink } else { pal.ink_muted },
    );
    push_hit(st, r, action);
}

pub fn render_frame(d: &mut D2dRenderer, st: &mut UiState) {
    st.hit_regions.clear();
    d.begin_frame();

    if st.fullscreen_hidden && st.prefs.auto_hide_fullscreen && st.mode == ShellMode::Dormant {
        d.end_frame();
        return;
    }

    let pal = Palette::for_theme(st.prefs.theme, st.media.accent_rgb);
    let pill = st.pill_rect();
    let rad = st.r_spring.value;
    let flush_top = pill.y <= 1.0 && st.prefs.idle_style != IdleStyle::Island;

    let draw_shadow = st.mode != ShellMode::Dormant
        || st.prefs.idle_style != IdleStyle::SlimBar
        || st.has_live_activity();

    // 1 & 2. Shell body: ChalzDock Optical Liquid Glass (HLSL), Smoked Obsidian, or Porcelain Light
    let tucked = st.is_tucked();
    let shell_rect = if flush_top {
        RectF::new(pill.x, -rad.min(18.0), pill.w, pill.h + rad.min(18.0))
    } else {
        pill
    };
    if pal.is_glass {
        let role_id = if st.mode == ShellMode::Panel { 2.0 } else { 1.0 };
        d.draw_liquid_glass_shell(shell_rect, rad, role_id, pal.accent, draw_shadow);
    } else if !pal.is_light {
        if flush_top && !tucked && (st.prefs.idle_style == IdleStyle::Notch || st.mode != ShellMode::Dormant) {
            d.draw_notch_ears(pill, 11.0, pal.bg);
        }
        d.draw_smoked_glass_shell(shell_rect, rad, draw_shadow);
        if st.media.is_playing && st.mode != ShellMode::Dormant {
            d.fill_rrect_gradient(
                shell_rect,
                rad,
                pal.accent.with_alpha(0.14),
                Rgba::new(0.0, 0.0, 0.0, 0.0),
                false,
            );
        }
    } else {
        if draw_shadow {
            for i in 1..=3 {
                let spread = i as f32 * 3.0;
                let sr = RectF::new(
                    pill.x - spread * 0.5,
                    pill.y + spread * 0.35,
                    pill.w + spread,
                    pill.h + spread * 0.85,
                );
                let alpha = (0.11 / i as f32);
                d.fill_rrect(sr, rad + spread * 0.4, Rgba::new(0.0, 0.0, 0.0, alpha));
            }
        }
        if flush_top && !tucked && (st.prefs.idle_style == IdleStyle::Notch || st.mode != ShellMode::Dormant) {
            d.draw_notch_ears(pill, 11.0, pal.bg);
        }
        d.fill_rrect(shell_rect, rad, pal.bg);
    }

    // Crisp specular rim border (pulse severity / amber timer / green approval / Fresnel Liquid Glass)
    let pulse_col = st.pulse_banner.as_ref().and_then(|(p, t)| {
        if *t > Instant::now() {
            Some(match p.severity {
                PulseSeverity::Critical => pal.red,
                PulseSeverity::Warn => pal.amber,
                PulseSeverity::Good => pal.green,
                PulseSeverity::Info => pal.blue,
            })
        } else {
            None
        }
    });
    if let Some(pc) = pulse_col {
        d.stroke_rrect(shell_rect, rad, 1.25, pc.with_alpha(0.78));
    } else if st.music_toast.map(|t| t > Instant::now()).unwrap_or(false) {
        d.stroke_rrect(shell_rect, rad, 1.25, pal.accent.with_alpha(0.72));
    } else if st.lan_drop.running {
        d.stroke_rrect(shell_rect, rad, 1.25, pal.green.with_alpha(0.72));
    } else if st.timer_remaining_secs().is_some() {
        d.stroke_rrect(shell_rect, rad, 1.25, pal.amber.with_alpha(0.78));
    } else if pal.is_glass {
        d.draw_glass_rim(shell_rect, rad, 1.25, 0.92);
    } else {
        d.stroke_rrect(shell_rect, rad, 1.0, pal.border);
    }

    // 3. Clip interior cleanly to pill bounds
    d.push_clip(pill);
    match st.mode {
        ShellMode::Dormant => render_dormant(d, st, pill, &pal),
        ShellMode::Peek => render_peek(d, st, pill, &pal),
        ShellMode::Panel => render_panel(d, st, pill, &pal),
    }
    d.pop_clip();

    // 4. Optional feedback toast chip at bottom of panel
    if st.mode == ShellMode::Panel {
        if let Some((msg, until)) = &st.feedback_msg {
            if *until > Instant::now() {
                let tw = 220.0;
                let tr = RectF::new(pill.x + (pill.w - tw) * 0.5, pill.y + pill.h - 26.0, tw, 20.0);
                d.fill_rrect(tr, 10.0, pal.accent.with_alpha(0.92));
                d.draw_text_center(msg, tr, FontSlot::Micro, Rgba::new(0.04, 0.05, 0.07, 1.0));
            }
        }
    }

    d.end_frame();
}

fn render_dormant(d: &mut D2dRenderer, st: &mut UiState, r: RectF, pal: &Palette) {
    let now = Instant::now();

    // Live Notification Toast banner right in the top bar (click to read full message!)
    if let Some((item, until)) = st.toast_banner.clone() {
        if until > now {
            let full = format!("{} {}", item.title, item.body);
            let otp = extract_otp(&full);
            let url = extract_url(&full);

            d.fill_circle(r.x + 15.0, r.y + r.h * 0.5, 4.0, pal.accent);
            let action_w = if otp.is_some() { 94.0 } else if url.is_some() { 64.0 } else { 24.0 };
            d.draw_text(
                &format!("{} · {}", item.app, item.title),
                RectF::new(r.x + 25.0, r.y + 4.0, r.w - 34.0 - action_w, 15.0),
                FontSlot::BodySemi,
                pal.ink,
            );
            d.draw_text(
                &item.body,
                RectF::new(r.x + 25.0, r.y + 19.0, r.w - 34.0 - action_w, 28.0),
                FontSlot::CaptionWrap,
                pal.ink_muted,
            );
            if let Some(code) = otp {
                let br = RectF::new(r.x + r.w - 110.0, r.y + 13.0, 82.0, 24.0);
                draw_btn(
                    d,
                    st,
                    br,
                    &format!("Copy {}", code),
                    pal.green.with_alpha(0.24),
                    pal.green.with_alpha(0.38),
                    pal.green,
                    12.0,
                    FontSlot::Micro,
                    Action::CopyText(code),
                );
            } else if let Some(u) = url {
                let br = RectF::new(r.x + r.w - 82.0, r.y + 13.0, 54.0, 24.0);
                draw_btn(
                    d,
                    st,
                    br,
                    "Open",
                    pal.blue.with_alpha(0.24),
                    pal.blue.with_alpha(0.38),
                    pal.blue,
                    12.0,
                    FontSlot::Micro,
                    Action::OpenExternal(u),
                );
            }
            let xr = RectF::new(r.x + r.w - 24.0, r.y + 15.0, 18.0, 18.0);
            draw_icon_btn(d, st, xr, Glyph::Close, 9.0, false, pal, Action::DismissNotif(item.id.clone()));
            push_hit(st, r, Action::OpenToastNotif(item.id));
            return;
        }
    }

    // Living Pulse Alert Pill (Wi-Fi tiers, Chrome surge, CPU/RAM culprit, Mic/Cam, Battery, USB, Downloads, AI Quota, AGY Prompt)
    if let Some((p, until)) = st.pulse_banner.clone() {
        if until > now {
            let col = match p.severity {
                PulseSeverity::Critical => pal.red,
                PulseSeverity::Warn => pal.amber,
                PulseSeverity::Good => pal.green,
                PulseSeverity::Info => pal.blue,
            };
            let bw = (p.badge.len() as f32 * 6.5 + 14.0).clamp(38.0, 68.0);
            let br = RectF::new(r.x + 10.0, r.y + (r.h - 20.0) * 0.5, bw, 20.0);
            d.fill_rrect(br, 10.0, col.with_alpha(0.22));
            d.draw_text_center(&p.badge, br, FontSlot::Micro, col);

            let act_w = if p.action_label.is_some() { 64.0 } else { 0.0 };
            let tx = br.x + br.w + 8.0;
            let tw = (r.x + r.w - 28.0 - act_w - tx).max(60.0);
            d.draw_text(&p.title, RectF::new(tx, r.y + 5.0, tw, 16.0), FontSlot::BodySemi, pal.ink);
            d.draw_text(&p.detail, RectF::new(tx, r.y + 22.0, tw, 18.0), FontSlot::Micro, pal.ink_muted);

            if let (Some(lbl), Some(act)) = (p.action_label.clone(), p.action.clone()) {
                let ar = RectF::new(r.x + r.w - 86.0, r.y + (r.h - 22.0) * 0.5, 58.0, 22.0);
                draw_btn(
                    d,
                    st,
                    ar,
                    &lbl,
                    col.with_alpha(0.24),
                    col.with_alpha(0.42),
                    col,
                    11.0,
                    FontSlot::Micro,
                    Action::RunPulseAction(act),
                );
            }
            let xr = RectF::new(r.x + r.w - 24.0, r.y + (r.h - 18.0) * 0.5, 18.0, 18.0);
            draw_icon_btn(d, st, xr, Glyph::Close, 8.5, false, pal, Action::DismissPulse);
            if let Some(act) = p.action {
                push_hit(st, r, Action::RunPulseAction(act));
            } else {
                push_hit(st, r, Action::ExpandPanel);
            }
            return;
        }
    }

    // Now Playing Pulse Pill (blooms for 3.8s when music starts or track changes while hidden/dormant)
    if st.music_toast.map(|t| t > now).unwrap_or(false) && st.media.is_playing {
        let art_r = RectF::new(r.x + 10.0, r.y + (r.h - 28.0) * 0.5, 28.0, 28.0);
        let thumb = st.media.thumbnail_b64.clone();
        d.draw_album_art(thumb.as_deref(), art_r, 7.0, pal.accent);
        d.stroke_rrect(art_r, 7.0, 1.0, pal.accent.with_alpha(0.55));

        let spec_w = 34.0;
        let spec_r = RectF::new(r.x + r.w - 14.0 - spec_w, r.y + (r.h - 16.0) * 0.5, spec_w, 16.0);
        draw_spectrum_bars(d, spec_r, &st.spectrum, pal.accent, true);

        let tx = art_r.x + art_r.w + 10.0;
        let tw = (spec_r.x - 10.0 - tx).max(60.0);
        let sub = if st.media.artist.is_empty() {
            format!("Now Playing · {}", st.media.app_label)
        } else {
            format!("Now Playing · {}", st.media.artist)
        };
        d.draw_text(&sub, RectF::new(tx, r.y + 5.0, tw, 14.0), FontSlot::Micro, pal.accent);
        d.draw_text(&st.media.title, RectF::new(tx, r.y + 20.0, tw, 18.0), FontSlot::BodySemi, pal.ink);
        push_hit(st, r, Action::ExpandPanel);
        return;
    }

    // Clipboard Capture Confirmation Toast with context-aware easter eggs
    if let Some((ev, until)) = st.clip_toast.clone() {
        if until > now {
            let accent = match ev.kind.as_str() {
                "jwt" | "json" => pal.purple,
                "url" => pal.blue,
                "timestamp" => pal.amber,
                "file" | "image" => pal.green,
                "color" => ev
                    .color_hex
                    .as_deref()
                    .and_then(parse_hex_color)
                    .unwrap_or(pal.accent),
                _ => pal.green,
            };
            let cx = r.x + 20.0;
            let cy = r.y + r.h * 0.5;
            if ev.kind == "color" {
                d.fill_circle(cx, cy, 8.0, accent);
                d.stroke_circle(cx, cy, 8.0, 1.4, pal.ink);
            } else {
                d.fill_circle(cx, cy, 9.5, accent.with_alpha(0.22));
                draw_glyph(
                    d,
                    if ev.kind == "file" { Glyph::Layers } else { Glyph::Clipboard },
                    cx,
                    cy,
                    10.5,
                    accent,
                );
            }
            d.draw_text(
                &ev.badge,
                RectF::new(r.x + 36.0, r.y + 4.0, r.w - 48.0, 15.0),
                FontSlot::BodySemi,
                accent,
            );
            d.draw_text(
                &ev.preview,
                RectF::new(r.x + 36.0, r.y + 19.0, r.w - 48.0, 15.0),
                FontSlot::Micro,
                pal.ink_muted,
            );
            push_hit(st, r, Action::SelectTab(Tab::Clipboard));
            return;
        }
    }

    // Volume / Brightness HUD
    if let Some(until) = st.hud_until {
        if until > now {
            let icon = if st.hud_label == "Bright" {
                Glyph::Sun
            } else if st.volume.muted {
                Glyph::SpeakerMute
            } else {
                Glyph::Speaker
            };
            draw_glyph(d, icon, r.x + 18.0, r.y + r.h * 0.5, 13.0, pal.ink);
            draw_seg_meter(
                d,
                RectF::new(r.x + 34.0, r.y + (r.h - 7.0) * 0.5, r.w - 76.0, 7.0),
                st.hud_value as f32,
                14,
                if st.hud_label == "Bright" { pal.amber } else { pal.accent },
                pal,
            );
            d.draw_text_right(
                &format!("{}%", st.hud_value),
                RectF::new(r.x + r.w - 40.0, r.y, 30.0, r.h),
                FontSlot::Micro,
                pal.ink_muted,
            );
            push_hit(st, r, Action::ExpandPanel);
            return;
        }
    }

    // Tucked slim line (after 10s idle auto-retract or SlimBar style) with smooth tuck-up shimmer cue
    if st.is_tucked() || r.h < 16.0 {
        let glint_col = if st.lan_drop.running {
            pal.green
        } else if st.timer_remaining_secs().is_some() {
            pal.amber
        } else if st.media.is_playing {
            pal.accent
        } else {
            match st.ambient_mood {
                AmbientMood::Critical => pal.red,
                AmbientMood::Warn => pal.amber,
                AmbientMood::Active => pal.blue,
                AmbientMood::Good => pal.green,
                AmbientMood::Calm => {
                    if pal.is_light {
                        Rgba::new(0.0, 0.0, 0.0, 0.34)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.42)
                    }
                }
            }
        };

        // Animated tuck-up shimmer pulse when smoothly retracting after 10s
        if let Some(ts) = st.tuck_anim_start {
            let elapsed = now.saturating_duration_since(ts).as_secs_f32();
            if elapsed < 0.70 {
                let p = (elapsed / 0.70).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - p).powi(3);
                let shimmer_w = r.w * (1.0 - ease * 0.52);
                let shimmer_a = (1.0 - p) * 0.85;
                d.fill_rrect(
                    RectF::new(
                        r.x + (r.w - shimmer_w) * 0.5,
                        r.y + (r.h - 2.5) * (1.0 - ease * 0.5),
                        shimmer_w,
                        2.5,
                    ),
                    1.25,
                    glint_col.with_alpha(shimmer_a),
                );
                // Subtle rising upward chevron cue while height is still > 11px
                if r.h > 11.0 {
                    let cx = r.x + r.w * 0.5;
                    let cy = r.y + r.h * 0.5 - ease * 3.0;
                    let c_a = ((r.h - 11.0) / 14.0).clamp(0.0, 1.0) * 0.7;
                    d.draw_line(cx - 5.0, cy + 2.0, cx, cy - 2.0, 1.5, pal.ink.with_alpha(c_a));
                    d.draw_line(cx, cy - 2.0, cx + 5.0, cy + 2.0, 1.5, pal.ink.with_alpha(c_a));
                }
            }
        }

        if st.media.is_playing {
            // Live beat-reactive audio pulse inside the tucked slim line (dances to real WASAPI FFT!)
            let avg_e = st.spectrum.iter().sum::<f32>() / 8.0;
            let beat = (avg_e * 1.45).clamp(0.18, 1.0);
            let glow_w = (r.w * (0.42 + 0.44 * beat)).min(r.w - 16.0);
            d.fill_rrect(
                RectF::new(r.x + (r.w - glow_w) * 0.5, r.y + r.h * 0.5 - 1.2, glow_w, 2.4),
                1.2,
                pal.accent.with_alpha(0.28 + 0.35 * beat),
            );
            // 8 tiny symmetric beat dots/bars dancing to the live spectrum
            let total_w = 62.0;
            let sx = r.x + (r.w - total_w) * 0.5;
            let gap = 3.0;
            let bw = (total_w - gap * 7.0) / 8.0;
            for (i, &v) in st.spectrum.iter().enumerate() {
                let lv = v.clamp(0.22, 1.0);
                let bh = (r.h - 2.0).max(2.6) * lv;
                let bx = sx + i as f32 * (bw + gap);
                let by = r.y + (r.h - bh) * 0.5;
                d.fill_rrect(RectF::new(bx, by, bw, bh), bw * 0.5, pal.accent.with_alpha(0.75 + 0.25 * lv));
            }
        } else {
            // Living idle hairline: calm organic breathing glow + periodic traveling specular comet + hover magnet
            let live_col = match st.ambient_mood {
                AmbientMood::Critical => pal.red,
                AmbientMood::Warn => pal.amber,
                AmbientMood::Active => pal.blue,
                AmbientMood::Good => pal.green,
                AmbientMood::Calm => {
                    if st.lan_drop.running {
                        pal.green
                    } else if st.timer_remaining_secs().is_some() {
                        pal.amber
                    } else if pal.is_light {
                        Rgba::from_rgb(16, 163, 110, 0.85)
                    } else {
                        pal.green
                    }
                }
            };
            let phase = st.breath_phase;
            let wave = phase.sin() * 0.5 + 0.5; // 0..1 smooth breath
            let near_cursor = st.hover_y >= 0.0
                && st.hover_y <= 22.0
                && (st.hover_x - (r.x + r.w * 0.5)).abs() <= r.w * 0.72;
            let boost = if near_cursor { 1.0 } else { 0.0 };

            // Base luminous breathing filament
            let base_w = (r.w * (0.44 + 0.16 * wave + 0.24 * boost)).min(r.w - 10.0);
            let base_a = (0.30 + 0.36 * wave + 0.26 * boost).clamp(0.0, 0.95);
            d.fill_rrect(
                RectF::new(
                    r.x + (r.w - base_w) * 0.5,
                    r.y + r.h * 0.5 - 1.15,
                    base_w,
                    2.3,
                ),
                1.15,
                live_col.with_alpha(base_a),
            );

            // Periodic silky traveling light comet across the hairline (~every 4.5s)
            let cycle = (phase / std::f32::consts::TAU).fract();
            if cycle < 0.36 {
                let u = cycle / 0.36;
                let ease = u * u * (3.0 - 2.0 * u);
                let comet_w = 24.0;
                let cx = r.x + 8.0 + ease * (r.w - 16.0 - comet_w).max(4.0);
                let ca = (u * std::f32::consts::PI / 0.36).sin().max(0.0) * 0.78;
                d.fill_rrect(
                    RectF::new(cx, r.y + r.h * 0.5 - 1.35, comet_w, 2.7),
                    1.35,
                    pal.ink.with_alpha(ca),
                );
            }

            // Center micro-heartbeat spark (or cursor-tracking glint when hovering near bezel)
            let spark_x = if near_cursor {
                st.hover_x.clamp(r.x + 12.0, r.x + r.w - 12.0)
            } else {
                r.x + r.w * 0.5
            };
            d.fill_circle(
                spark_x,
                r.y + r.h * 0.5,
                1.6 + 0.55 * wave + 0.5 * boost,
                live_col.with_alpha((0.65 + 0.35 * wave).min(1.0)),
            );
        }
        push_hit(st, r, Action::ExpandPanel);
        return;
    }

    // Active / Idle Notch or Island (strictly partitioned Left / Center / Right zones — zero overlap!)
    let pad_l = r.x + 12.0;
    let mut right_edge = r.x + r.w - 12.0;

    // Reserve right-side privacy dots / unread pill first
    if st.notifs.unread > 0 {
        let br = RectF::new(right_edge - 18.0, r.y + (r.h - 15.0) * 0.5, 18.0, 15.0);
        d.fill_rrect(br, 7.5, pal.accent.with_alpha(0.28));
        d.draw_text_center(&st.notifs.unread.to_string(), br, FontSlot::Micro, pal.accent);
        right_edge -= 24.0;
    }
    if st.privacy.cam_active {
        d.fill_circle(right_edge - 3.5, r.y + r.h * 0.5, 3.2, pal.green);
        right_edge -= 11.0;
    }
    if st.privacy.mic_active {
        d.fill_circle(right_edge - 3.5, r.y + r.h * 0.5, 3.2, pal.amber);
        right_edge -= 11.0;
    }

    if st.media.is_playing {
        // Apple Dynamic Island layout: Album Art (left) | Title (center) | Timer chip + Waveform Bars (right)
        let art_sz = (r.h - 12.0).clamp(16.0, 20.0);
        let art_r = RectF::new(pad_l, r.y + (r.h - art_sz) * 0.5, art_sz, art_sz);
        let thumb = st.media.thumbnail_b64.clone();
        d.draw_album_art(thumb.as_deref(), art_r, 5.0, pal.accent);

        // Right-aligned live 8-band spectrum bars cleanly separated from title
        let spec_w = 32.0;
        let spec_r = RectF::new(right_edge - spec_w, r.y + (r.h - 13.0) * 0.5, spec_w, 13.0);
        draw_spectrum_bars(d, spec_r, &st.spectrum, pal.accent, true);
        right_edge = spec_r.x - 10.0;

        // If a timer is ALSO running alongside music, give it a crisp dedicated amber pill
        if let Some(rem) = st.timer_remaining_secs() {
            let tw = 46.0;
            let tr = RectF::new(right_edge - tw, r.y + (r.h - 17.0) * 0.5, tw, 17.0);
            d.fill_rrect(tr, 8.5, pal.amber.with_alpha(0.20));
            d.draw_text_center(&fmt_mmss(rem as f64), tr, FontSlot::Micro, pal.amber);
            right_edge = tr.x - 10.0;
        }

        let title_x = art_r.x + art_r.w + 9.0;
        let title_w = (right_edge - title_x).max(32.0);
        d.draw_text(&st.media.title, RectF::new(title_x, r.y, title_w, r.h), FontSlot::BodySemi, pal.ink);
    } else if let Some(rem) = st.timer_remaining_secs() {
        // Dedicated Timer layout: Amber Ring (left) | "Focus Timer" (middle) | Tabular MM:SS (right)
        let pct = if st.timer_total_secs > 0 {
            (rem as f32 / st.timer_total_secs as f32) * 100.0
        } else {
            100.0
        };
        draw_ring_gauge(d, pad_l + 8.0, r.y + r.h * 0.5, 7.0, 2.2, pct, "", pal.amber, pal);
        let time_w = 54.0;
        d.draw_text_right(
            &fmt_mmss(rem as f64),
            RectF::new(right_edge - time_w, r.y, time_w, r.h),
            FontSlot::MonoBody,
            pal.amber,
        );
        let lbl_x = pad_l + 24.0;
        let lbl_w = (right_edge - time_w - 10.0 - lbl_x).max(40.0);
        d.draw_text("Focus Timer", RectF::new(lbl_x, r.y, lbl_w, r.h), FontSlot::Caption, pal.ink_muted);
    } else {
        d.draw_text_center(&st.clock_time, r, FontSlot::BodySemi, pal.ink);
    }
    push_hit(st, r, Action::ExpandPanel);
}

fn render_peek(d: &mut D2dRenderer, st: &mut UiState, r: RectF, pal: &Palette) {
    // Top row: Clock + Timer/Approval chip + Battery + Expand button
    d.draw_text(
        &st.clock_time,
        RectF::new(r.x + 16.0, r.y + 8.0, 74.0, 18.0),
        FontSlot::LabelBold,
        pal.ink,
    );
    if st.lan_drop.running {
        let br = RectF::new(r.x + 96.0, r.y + 8.0, 86.0, 18.0);
        draw_btn(
            d,
            st,
            br,
            "● Drop live",
            pal.green.with_alpha(0.20),
            pal.green.with_alpha(0.32),
            pal.green,
            9.0,
            FontSlot::Micro,
            Action::SelectTab(Tab::Drop),
        );
    } else if let Some(rem) = st.timer_remaining_secs() {
        let tr = RectF::new(r.x + 96.0, r.y + 8.0, 76.0, 18.0);
        d.fill_rrect(tr, 9.0, pal.amber.with_alpha(0.18));
        draw_glyph(d, Glyph::Clock, tr.x + 12.0, tr.y + 9.0, 10.0, pal.amber);
        d.draw_text(
            &fmt_mmss(rem as f64),
            RectF::new(tr.x + 22.0, tr.y, 48.0, 18.0),
            FontSlot::MonoSmall,
            pal.amber,
        );
    } else if st.media.is_playing {
        draw_spectrum_bars(
            d,
            RectF::new(r.x + 98.0, r.y + 11.0, 34.0, 12.0),
            &st.spectrum,
            pal.accent,
            true,
        );
    }

    if st.battery.has_battery {
        draw_battery_icon(d, r.x + r.w - 94.0, r.y + 12.0, st.battery.percent, st.battery.charging, pal);
        d.draw_text(
            &format!("{}%", st.battery.percent),
            RectF::new(r.x + r.w - 68.0, r.y + 8.0, 34.0, 18.0),
            FontSlot::Micro,
            pal.ink_muted,
        );
    }
    let exp = RectF::new(r.x + r.w - 32.0, r.y + 6.0, 22.0, 22.0);
    draw_icon_btn(d, st, exp, Glyph::Layers, 11.0, false, pal, Action::ExpandPanel);

    // Bottom row: Media instrument (or quick summary when idle)
    let art_r = RectF::new(r.x + 16.0, r.y + 34.0, 44.0, 44.0);
    let thumb = st.media.thumbnail_b64.clone();
    d.draw_album_art(thumb.as_deref(), art_r, 10.0, pal.accent);
    if !st.media.active {
        draw_glyph(d, Glyph::Sparkle, art_r.x + 22.0, art_r.y + 22.0, 18.0, Rgba::new(1.0, 1.0, 1.0, 0.9));
    }

    let title = if st.media.active {
        st.media.title.as_str()
    } else {
        "Kuro Ready"
    };
    let sub = if st.media.active {
        if st.media.artist.is_empty() {
            st.media.app_label.as_str()
        } else {
            st.media.artist.as_str()
        }
    } else {
        "Click to open Command Deck"
    };
    d.draw_text(title, RectF::new(r.x + 70.0, r.y + 34.0, 178.0, 18.0), FontSlot::BodySemi, pal.ink);
    d.draw_text(sub, RectF::new(r.x + 70.0, r.y + 51.0, 178.0, 15.0), FontSlot::Caption, pal.ink_muted);

    // Media progress bar
    let bar = RectF::new(r.x + 70.0, r.y + 72.0, 178.0, 4.0);
    d.fill_rrect(bar, 2.0, pal.bg_chip);
    if st.media.duration_secs > 1.0 {
        let p = (st.media.position_secs / st.media.duration_secs).clamp(0.0, 1.0) as f32;
        d.fill_rrect(RectF::new(bar.x, bar.y, bar.w * p, bar.h), 2.0, pal.accent);
    }
    push_slider(st, RectF::new(bar.x, bar.y - 5.0, bar.w, 14.0), Action::MediaSeek(0.0));

    // Transport buttons
    let by = r.y + 44.0;
    draw_icon_btn(d, st, RectF::new(r.x + 260.0, by, 28.0, 28.0), Glyph::Prev, 12.0, false, pal, Action::MediaCmd("prev"));
    let play_r = RectF::new(r.x + 294.0, by - 2.0, 32.0, 32.0);
    d.fill_rrect(play_r, 16.0, pal.ink);
    draw_glyph(
        d,
        if st.media.is_playing { Glyph::Pause } else { Glyph::Play },
        play_r.x + 16.0,
        play_r.y + 16.0,
        13.0,
        if pal.is_light { Rgba::new(1.0, 1.0, 1.0, 1.0) } else { Rgba::new(0.05, 0.06, 0.08, 1.0) },
    );
    push_hit(st, play_r, Action::MediaCmd("play_pause"));
    draw_icon_btn(d, st, RectF::new(r.x + 332.0, by, 28.0, 28.0), Glyph::Next, 12.0, false, pal, Action::MediaCmd("next"));

    // Click anywhere on card background to open full panel
    push_hit(st, r, Action::ExpandPanel);
}

fn render_panel(d: &mut D2dRenderer, st: &mut UiState, r: RectF, pal: &Palette) {
    // Header strip (y: r.y + 8 .. r.y + 38)
    let hy = r.y + 8.0;
    d.draw_text(
        &st.clock_time,
        RectF::new(r.x + 14.0, hy + 2.0, 68.0, 22.0),
        FontSlot::LabelBold,
        pal.ink,
    );

    // 6 Tab pills centered-left
    let tabs: &[(Tab, &str)] = &[
        (Tab::Home, "Home"),
        (Tab::Drop, "Drop"),
        (Tab::Limits, "Limits"),
        (Tab::Health, "Health"),
        (Tab::Clipboard, "Clips"),
        (Tab::Workspaces, "Work"),
    ];
    let mut tx = r.x + 88.0;
    for &(tab, lbl) in tabs {
        let tw = if lbl.len() >= 6 { 54.0 } else { 46.0 };
        let tr = RectF::new(tx, hy + 2.0, tw, 22.0);
        let active = st.sub == SubView::None && st.tab == tab;
        let hov = is_hovered(st, tr);
        if active {
            d.fill_rrect(tr, 11.0, pal.accent.with_alpha(0.22));
            d.stroke_rrect(tr, 11.0, 1.0, pal.accent.with_alpha(0.45));
        } else if hov {
            d.fill_rrect(tr, 11.0, pal.bg_chip);
        }
        d.draw_text_center(
            lbl,
            tr,
            FontSlot::Micro,
            if active { pal.ink } else { pal.ink_muted },
        );
        if tab == Tab::Drop && st.lan_drop.running {
            d.fill_circle(tr.x + tr.w - 5.0, tr.y + 5.0, 3.0, pal.green);
        }
        push_hit(st, tr, Action::SelectTab(tab));
        tx += tw + 4.0;
    }

    // System sub-view icon buttons on right
    let mut rx = r.x + r.w - 166.0;
    let sys_btns: &[(SubView, Glyph)] = &[
        (SubView::Search, Glyph::Search),
        (SubView::Volume, if st.volume.muted { Glyph::SpeakerMute } else { Glyph::Speaker }),
        (SubView::Wifi, Glyph::Wifi),
        (SubView::Bluetooth, Glyph::Bluetooth),
        (SubView::Settings, Glyph::Settings),
    ];
    for &(sv, g) in sys_btns {
        let br = RectF::new(rx, hy + 1.0, 24.0, 24.0);
        draw_icon_btn(
            d,
            st,
            br,
            g,
            12.0,
            st.sub == sv,
            pal,
            Action::ToggleSubView(sv),
        );
        if sv == SubView::Settings && matches!(st.update_state, crate::updater::UpdateState::Available(_)) {
            d.fill_circle(br.x + br.w - 4.0, br.y + 4.0, 3.2, pal.green);
        }
        rx += 26.0;
    }
    draw_icon_btn(
        d,
        st,
        RectF::new(r.x + r.w - 34.0, hy + 1.0, 24.0, 24.0),
        Glyph::Close,
        10.5,
        false,
        pal,
        Action::CollapseDormant,
    );

    // Hairline divider
    d.draw_line(r.x + 14.0, r.y + 38.0, r.x + r.w - 14.0, r.y + 38.0, 1.0, pal.border);

    let body = RectF::new(r.x + 14.0, r.y + 46.0, r.w - 28.0, r.h - 58.0);
    d.push_clip(body);
    match st.sub {
        SubView::Search => render_sub_search(d, st, body, pal),
        SubView::Volume => render_sub_volume(d, st, body, pal),
        SubView::Wifi => render_sub_wifi(d, st, body, pal),
        SubView::Bluetooth => render_sub_bt(d, st, body, pal),
        SubView::Settings => render_sub_settings(d, st, body, pal),
        SubView::None => match st.tab {
            Tab::Home => render_tab_home(d, st, body, pal),
            Tab::Drop => render_tab_drop(d, st, body, pal),
            Tab::Limits => render_tab_limits(d, st, body, pal),
            Tab::Health => render_tab_health(d, st, body, pal),
            Tab::Clipboard => render_tab_clipboard(d, st, body, pal),
            Tab::Workspaces => render_tab_workspaces(d, st, body, pal),
        },
    }
    d.pop_clip();
}

fn render_tab_home(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    // Left column: Media Instrument + Quick Timer
    let lw = 286.0;
    let media_card = RectF::new(b.x, b.y, lw, 178.0);
    d.fill_rrect(media_card, 16.0, pal.bg_card);
    d.stroke_rrect(media_card, 16.0, 1.0, pal.border);

    let art_r = RectF::new(media_card.x + 12.0, media_card.y + 12.0, 62.0, 62.0);
    let thumb = st.media.thumbnail_b64.clone();
    d.draw_album_art(thumb.as_deref(), art_r, 12.0, pal.accent);
    if !st.media.active {
        draw_glyph(d, Glyph::Sparkle, art_r.x + 31.0, art_r.y + 31.0, 22.0, Rgba::new(1.0, 1.0, 1.0, 0.9));
    }

    let title = if st.media.active { st.media.title.clone() } else { "Nothing Playing".into() };
    let artist = if st.media.active {
        if st.media.artist.is_empty() { st.media.app_label.clone() } else { st.media.artist.clone() }
    } else {
        "Play Spotify, YouTube, or VLC".into()
    };
    d.draw_text(&title, RectF::new(media_card.x + 84.0, media_card.y + 14.0, 190.0, 20.0), FontSlot::Title, pal.ink);
    d.draw_text(&artist, RectF::new(media_card.x + 84.0, media_card.y + 34.0, 190.0, 16.0), FontSlot::Caption, pal.ink_muted);

    draw_spectrum_bars(
        d,
        RectF::new(media_card.x + 84.0, media_card.y + 54.0, 64.0, 16.0),
        &st.spectrum,
        pal.accent,
        st.media.is_playing,
    );
    if !st.media.app_label.is_empty() {
        d.draw_text_right(
            &st.media.app_label,
            RectF::new(media_card.x + 160.0, media_card.y + 54.0, 112.0, 16.0),
            FontSlot::Micro,
            pal.ink_dim,
        );
    }

    // Progress bar + timestamps
    let p_bar = RectF::new(media_card.x + 12.0, media_card.y + 88.0, lw - 24.0, 6.0);
    d.fill_rrect(p_bar, 3.0, pal.bg_chip);
    let ratio = if st.media.duration_secs > 1.0 {
        (st.media.position_secs / st.media.duration_secs).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    if ratio > 0.005 {
        d.fill_rrect(RectF::new(p_bar.x, p_bar.y, p_bar.w * ratio, p_bar.h), 3.0, pal.accent);
    }
    push_slider(st, RectF::new(p_bar.x, p_bar.y - 6.0, p_bar.w, 18.0), Action::MediaSeek(0.0));
    d.draw_text(
        &fmt_mmss(st.media.position_secs),
        RectF::new(media_card.x + 12.0, media_card.y + 98.0, 50.0, 14.0),
        FontSlot::Micro,
        pal.ink_dim,
    );
    d.draw_text_right(
        &fmt_mmss(st.media.duration_secs),
        RectF::new(media_card.x + lw - 62.0, media_card.y + 98.0, 50.0, 14.0),
        FontSlot::Micro,
        pal.ink_dim,
    );

    // Transport buttons
    let cy = media_card.y + 124.0;
    let cx = media_card.x + lw * 0.5;
    draw_icon_btn(d, st, RectF::new(cx - 64.0, cy, 34.0, 34.0), Glyph::Prev, 14.0, false, pal, Action::MediaCmd("prev"));
    let pr = RectF::new(cx - 19.0, cy - 2.0, 38.0, 38.0);
    d.fill_rrect(pr, 19.0, pal.ink);
    draw_glyph(
        d,
        if st.media.is_playing { Glyph::Pause } else { Glyph::Play },
        pr.x + 19.0,
        pr.y + 19.0,
        15.0,
        if pal.is_light { Rgba::new(1.0, 1.0, 1.0, 1.0) } else { Rgba::new(0.05, 0.06, 0.08, 1.0) },
    );
    push_hit(st, pr, Action::MediaCmd("play_pause"));
    draw_icon_btn(d, st, RectF::new(cx + 30.0, cy, 34.0, 34.0), Glyph::Next, 14.0, false, pal, Action::MediaCmd("next"));

    // Session switcher pills if >1 session
    let sessions = st.media.sessions.clone();
    if sessions.len() > 1 {
        let mut sx = media_card.x + 10.0;
        for s in sessions.iter().take(3) {
            let sr = RectF::new(sx, media_card.y + 162.0 - 2.0, 82.0, 14.0);
            let active = s.app_id == st.media.app_id;
            draw_btn(
                d,
                st,
                sr,
                &s.label,
                if active { pal.accent.with_alpha(0.25) } else { pal.bg_chip },
                pal.bg_card_hover,
                if active { pal.accent } else { pal.ink_muted },
                7.0,
                FontSlot::Micro,
                Action::SelectMediaApp(Some(s.app_id.clone())),
            );
            sx += 86.0;
        }
    }

    // Focus Timer card below Media
    let timer_card = RectF::new(b.x, b.y + 188.0, lw, b.h - 188.0);
    d.fill_rrect(timer_card, 16.0, pal.bg_card);
    d.stroke_rrect(timer_card, 16.0, 1.0, pal.border);
    draw_glyph(d, Glyph::Clock, timer_card.x + 22.0, timer_card.y + 22.0, 13.0, pal.amber);
    d.draw_text("Focus Timer", RectF::new(timer_card.x + 36.0, timer_card.y + 13.0, 100.0, 18.0), FontSlot::BodySemi, pal.ink);
    if let Some(rem) = st.timer_remaining_secs() {
        d.draw_text_right(
            &fmt_mmss(rem as f64),
            RectF::new(timer_card.x + 150.0, timer_card.y + 10.0, 122.0, 24.0),
            FontSlot::Title,
            pal.amber,
        );
    } else {
        d.draw_text_right(
            "Idle",
            RectF::new(timer_card.x + 150.0, timer_card.y + 13.0, 122.0, 18.0),
            FontSlot::Caption,
            pal.ink_dim,
        );
    }
    let presets: &[(&str, u64)] = &[("5m", 300), ("15m", 900), ("25m", 1500)];
    let mut px = timer_card.x + 12.0;
    for &(lbl, secs) in presets {
        draw_btn(
            d,
            st,
            RectF::new(px, timer_card.y + 46.0, 56.0, 26.0),
            lbl,
            pal.bg_chip,
            pal.amber.with_alpha(0.26),
            pal.ink,
            10.0,
            FontSlot::Caption,
            Action::SetTimer(secs),
        );
        px += 62.0;
    }
    draw_btn(
        d,
        st,
        RectF::new(px, timer_card.y + 46.0, 74.0, 26.0),
        "Stop",
        pal.red.with_alpha(0.18),
        pal.red.with_alpha(0.32),
        pal.red,
        10.0,
        FontSlot::Caption,
        Action::StopTimer,
    );
    // Live quick status strip inside timer card
    d.draw_text(
        &format!(
            "CPU {:.0}%  •  RAM {:.1}/{:.0} GB  •  Kuro {:.0} MB",
            st.vitals.cpu_pct, st.vitals.mem_used_gb, st.vitals.mem_total_gb, st.self_ram_mb
        ),
        RectF::new(timer_card.x + 12.0, timer_card.y + 84.0, lw - 24.0, 20.0),
        FontSlot::Micro,
        pal.ink_dim,
    );

    // Right column: Actionable Notification Inbox
    let rx = b.x + lw + 12.0;
    let rw = b.w - lw - 12.0;
    let ry = b.y;

    // Actionable Notification Inbox card
    let inbox = RectF::new(rx, ry, rw, b.y + b.h - ry);
    d.fill_rrect(inbox, 16.0, pal.bg_card);
    d.stroke_rrect(inbox, 16.0, 1.0, pal.border);

    draw_glyph(d, Glyph::Bell, inbox.x + 20.0, inbox.y + 18.0, 12.0, pal.accent);
    d.draw_text(
        &format!("Inbox ({})", st.notifs.items.len()),
        RectF::new(inbox.x + 34.0, inbox.y + 9.0, 110.0, 18.0),
        FontSlot::BodySemi,
        pal.ink,
    );
    draw_btn(
        d,
        st,
        RectF::new(inbox.x + rw - 104.0, inbox.y + 8.0, 44.0, 20.0),
        "Test",
        pal.bg_chip,
        pal.bg_card_hover,
        pal.ink_muted,
        8.0,
        FontSlot::Micro,
        Action::PushTestNotif,
    );
    draw_btn(
        d,
        st,
        RectF::new(inbox.x + rw - 54.0, inbox.y + 8.0, 44.0, 20.0),
        "Clear",
        pal.bg_chip,
        pal.red.with_alpha(0.24),
        pal.ink_muted,
        8.0,
        FontSlot::Micro,
        Action::ClearNotifs,
    );

    let items = st.notifs.items.clone();
    let expanded_id = st.expanded_notif_id.clone();
    if items.is_empty() {
        d.draw_text_center(
            "All clear — click any notification to read it in full",
            RectF::new(inbox.x + 14.0, inbox.y + 70.0, rw - 28.0, 24.0),
            FontSlot::Caption,
            pal.ink_dim,
        );
    } else {
        let list_clip = RectF::new(inbox.x + 6.0, inbox.y + 34.0, rw - 12.0, inbox.h - 40.0);
        d.push_clip(list_clip);
        let mut iy = inbox.y + 36.0 - st.scroll_y;
        for item in items.iter().take(10) {
            let is_exp = expanded_id.as_deref() == Some(item.id.as_str());
            let card_h = if is_exp { 126.0 } else { 58.0 };
            let nr = RectF::new(inbox.x + 10.0, iy, rw - 20.0, card_h);
            if nr.y + nr.h >= list_clip.y && nr.y <= list_clip.y + list_clip.h {
                let hov = is_hovered(st, nr);
                d.fill_rrect(
                    nr,
                    11.0,
                    if is_exp {
                        pal.bg_card_hover
                    } else if hov {
                        pal.bg_chip.with_alpha(0.75)
                    } else {
                        pal.bg_chip.with_alpha(0.50)
                    },
                );
                if is_exp {
                    d.stroke_rrect(nr, 11.0, 1.0, pal.accent.with_alpha(0.55));
                }
                d.draw_text(
                    &format!("{} · {}", item.app, item.title),
                    RectF::new(nr.x + 8.0, nr.y + 4.0, nr.w - 32.0, 16.0),
                    FontSlot::BodySemi,
                    pal.ink,
                );
                if is_exp {
                    d.draw_text(
                        &item.body,
                        RectF::new(nr.x + 8.0, nr.y + 22.0, nr.w - 16.0, 74.0),
                        FontSlot::CaptionWrap,
                        pal.ink_muted,
                    );
                } else {
                    d.draw_text(
                        &item.body,
                        RectF::new(nr.x + 8.0, nr.y + 20.0, nr.w - 16.0, 15.0),
                        FontSlot::Micro,
                        pal.ink_muted,
                    );
                }
                draw_icon_btn(
                    d,
                    st,
                    RectF::new(nr.x + nr.w - 22.0, nr.y + 3.0, 18.0, 18.0),
                    Glyph::Close,
                    8.5,
                    false,
                    pal,
                    Action::DismissNotif(item.id.clone()),
                );

                // Action chips (bottom row of card)
                let ay = nr.y + card_h - 21.0;
                let full = format!("{} {}", item.title, item.body);
                let mut ax = nr.x + 8.0;
                if let Some(code) = extract_otp(&full) {
                    let cw = 78.0;
                    draw_btn(
                        d,
                        st,
                        RectF::new(ax, ay, cw, 17.0),
                        &format!("Copy {}", code),
                        pal.green.with_alpha(0.24),
                        pal.green.with_alpha(0.40),
                        pal.green,
                        8.0,
                        FontSlot::Micro,
                        Action::CopyText(code),
                    );
                    ax += cw + 5.0;
                }
                if let Some(url) = extract_url(&full) {
                    draw_btn(
                        d,
                        st,
                        RectF::new(ax, ay, 46.0, 17.0),
                        "Open",
                        pal.blue.with_alpha(0.22),
                        pal.blue.with_alpha(0.38),
                        pal.blue,
                        8.0,
                        FontSlot::Micro,
                        Action::OpenExternal(url),
                    );
                    ax += 51.0;
                }
                if is_exp {
                    draw_btn(
                        d,
                        st,
                        RectF::new(ax, ay, 58.0, 17.0),
                        "Copy Msg",
                        pal.accent.with_alpha(0.22),
                        pal.accent.with_alpha(0.38),
                        pal.accent,
                        8.0,
                        FontSlot::Micro,
                        Action::CopyText(format!("{}: {}", item.title, item.body)),
                    );
                    ax += 63.0;
                }
                draw_btn(
                    d,
                    st,
                    RectF::new(ax, ay, 64.0, 17.0),
                    "Snooze 15m",
                    pal.bg_card,
                    pal.amber.with_alpha(0.25),
                    pal.ink_muted,
                    8.0,
                    FontSlot::Micro,
                    Action::SnoozeNotif {
                        id: item.id.clone(),
                        mins: 15,
                    },
                );
                // Click card body to expand / collapse full wrapped message
                push_hit(st, nr, Action::ToggleNotifExpand(item.id.clone()));
            }
            iy += card_h + 6.0;
        }
        d.pop_clip();
    }
}

fn render_tab_drop(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let drop_snap = st.lan_drop.clone();
    let lw = 212.0;
    let left_card = RectF::new(b.x, b.y, lw, b.h);
    d.fill_rrect(left_card, 16.0, pal.bg_card);
    d.stroke_rrect(
        left_card,
        16.0,
        1.0,
        if drop_snap.running {
            pal.green.with_alpha(0.38)
        } else {
            pal.border
        },
    );

    // Left card header: status dot + title + Wi-Fi tag
    let dot_col = if drop_snap.running { pal.green } else { pal.ink_dim };
    d.fill_circle(left_card.x + 16.0, left_card.y + 18.0, 4.0, dot_col);
    d.draw_text(
        if drop_snap.running { "LAN Drop Live" } else { "LAN Drop" },
        RectF::new(left_card.x + 26.0, left_card.y + 9.0, 110.0, 18.0),
        FontSlot::BodySemi,
        pal.ink,
    );
    let badge_r = RectF::new(left_card.x + lw - 66.0, left_card.y + 10.0, 56.0, 16.0);
    d.fill_rrect(badge_r, 8.0, pal.bg_chip);
    d.draw_text_center("Local LAN", badge_r, FontSlot::Micro, pal.ink_muted);

    if drop_snap.running && drop_snap.qr_size > 0 {
        let qr_sz = 152.0;
        let qr_r = RectF::new(
            left_card.x + (lw - qr_sz) * 0.5,
            left_card.y + 34.0,
            qr_sz,
            qr_sz,
        );
        d.draw_qr_matrix(qr_r, drop_snap.qr_size, &drop_snap.qr_modules);

        // Clickable URL chip (click to copy)
        let url_r = RectF::new(left_card.x + 12.0, left_card.y + 194.0, lw - 24.0, 24.0);
        let url_hov = is_hovered(st, url_r);
        d.fill_rrect(
            url_r,
            8.0,
            if url_hov { pal.bg_card_hover } else { pal.bg_chip },
        );
        d.draw_text_center(&drop_snap.url, url_r, FontSlot::MonoSmall, pal.accent);
        push_hit(st, url_r, Action::CopyText(drop_snap.url.clone()));

        // Copy Link + Stop buttons
        let bw = (lw - 30.0) * 0.5;
        draw_btn(
            d,
            st,
            RectF::new(left_card.x + 12.0, left_card.y + 225.0, bw, 28.0),
            "Copy Link",
            pal.accent.with_alpha(0.22),
            pal.accent.with_alpha(0.36),
            pal.accent,
            9.0,
            FontSlot::Micro,
            Action::CopyText(drop_snap.url.clone()),
        );
        draw_btn(
            d,
            st,
            RectF::new(left_card.x + 18.0 + bw, left_card.y + 225.0, bw, 28.0),
            "Stop",
            pal.red.with_alpha(0.18),
            pal.red.with_alpha(0.32),
            pal.red,
            9.0,
            FontSlot::Micro,
            Action::ToggleLanDrop,
        );

        let sub_txt = if drop_snap.total_received > 0 {
            format!("Scan QR  •  {} received", drop_snap.total_received)
        } else {
            "Scan QR on phone camera".into()
        };
        d.draw_text_center(
            &sub_txt,
            RectF::new(left_card.x + 10.0, left_card.y + 260.0, lw - 20.0, 18.0),
            FontSlot::Micro,
            pal.ink_dim,
        );
    } else {
        draw_glyph(
            d,
            Glyph::Wifi,
            left_card.x + lw * 0.5,
            left_card.y + 84.0,
            26.0,
            pal.accent,
        );
        d.draw_text_center(
            "PC ↔ Phone over Wi-Fi",
            RectF::new(left_card.x + 12.0, left_card.y + 114.0, lw - 24.0, 20.0),
            FontSlot::BodySemi,
            pal.ink,
        );
        d.draw_text_center(
            "Zero cloud  •  No account",
            RectF::new(left_card.x + 12.0, left_card.y + 136.0, lw - 24.0, 16.0),
            FontSlot::Micro,
            pal.ink_muted,
        );
        d.draw_text_center(
            "Send files, photos & clipboard",
            RectF::new(left_card.x + 12.0, left_card.y + 152.0, lw - 24.0, 16.0),
            FontSlot::Micro,
            pal.ink_dim,
        );
        draw_btn(
            d,
            st,
            RectF::new(left_card.x + 20.0, left_card.y + 188.0, lw - 40.0, 32.0),
            "Start LAN Drop",
            pal.green.with_alpha(0.24),
            pal.green.with_alpha(0.40),
            pal.green,
            10.0,
            FontSlot::Caption,
            Action::ToggleLanDrop,
        );
        if let Some(err) = &drop_snap.error {
            d.draw_text_center(
                err,
                RectF::new(left_card.x + 10.0, left_card.y + 232.0, lw - 20.0, 22.0),
                FontSlot::Micro,
                pal.red,
            );
        } else {
            d.draw_text_center(
                "Or drop any file onto Kuro",
                RectF::new(left_card.x + 10.0, left_card.y + 232.0, lw - 20.0, 18.0),
                FontSlot::Micro,
                pal.ink_dim,
            );
        }
    }

    // Right column: Action toolbar + Staged & Received Items
    let rx = b.x + lw + 12.0;
    let rw = b.w - lw - 12.0;

    draw_btn(
        d,
        st,
        RectF::new(rx, b.y, 88.0, 26.0),
        "+ Add File",
        pal.accent.with_alpha(0.22),
        pal.accent.with_alpha(0.36),
        pal.accent,
        9.0,
        FontSlot::Micro,
        Action::PickDropFiles,
    );
    draw_btn(
        d,
        st,
        RectF::new(rx + 94.0, b.y, 76.0, 26.0),
        "+ Share Clip",
        pal.purple.with_alpha(0.20),
        pal.purple.with_alpha(0.34),
        pal.purple,
        9.0,
        FontSlot::Micro,
        Action::ShareClipboardDrop,
    );
    draw_btn(
        d,
        st,
        RectF::new(rx + 176.0, b.y, 82.0, 26.0),
        "Open Folder",
        pal.bg_chip,
        pal.bg_card_hover,
        pal.ink_muted,
        9.0,
        FontSlot::Micro,
        Action::OpenDropFolder,
    );
    if !drop_snap.items.is_empty() {
        draw_btn(
            d,
            st,
            RectF::new(rx + rw - 52.0, b.y, 52.0, 26.0),
            "Clear",
            pal.bg_chip,
            pal.red.with_alpha(0.22),
            pal.ink_muted,
            9.0,
            FontSlot::Micro,
            Action::ClearDropItems,
        );
    }

    let list_r = RectF::new(rx, b.y + 34.0, rw, b.h - 34.0);
    d.fill_rrect(list_r, 16.0, pal.bg_card);
    d.stroke_rrect(list_r, 16.0, 1.0, pal.border);

    if drop_snap.items.is_empty() {
        d.draw_text_center(
            "Drag & drop files onto Kuro",
            RectF::new(list_r.x + 16.0, list_r.y + 82.0, list_r.w - 32.0, 22.0),
            FontSlot::BodySemi,
            pal.ink_muted,
        );
        d.draw_text_center(
            "Files & clipboard snippets appear here with a QR code",
            RectF::new(list_r.x + 16.0, list_r.y + 108.0, list_r.w - 32.0, 18.0),
            FontSlot::Caption,
            pal.ink_dim,
        );
        d.draw_text_center(
            "Phone uploads save to Downloads\\KuroDrop (up to 256 MB)",
            RectF::new(list_r.x + 16.0, list_r.y + 132.0, list_r.w - 32.0, 16.0),
            FontSlot::Micro,
            pal.ink_dim,
        );
    } else {
        let clip_r = RectF::new(list_r.x + 8.0, list_r.y + 8.0, list_r.w - 16.0, list_r.h - 16.0);
        d.push_clip(clip_r);
        let mut iy = clip_r.y - st.scroll_y;
        for it in &drop_snap.items {
            let rh = 44.0;
            if iy + rh >= clip_r.y - 2.0 && iy <= clip_r.y + clip_r.h + 2.0 {
                let row = RectF::new(clip_r.x, iy, clip_r.w, rh);
                d.fill_rrect(row, 11.0, pal.bg_chip.with_alpha(0.55));
                d.stroke_rrect(
                    row,
                    11.0,
                    1.0,
                    if it.is_incoming {
                        pal.green.with_alpha(0.32)
                    } else {
                        pal.border
                    },
                );

                // Extension / Direction badge
                let b_col = if it.is_incoming {
                    pal.green
                } else if it.is_text {
                    pal.purple
                } else {
                    pal.accent
                };
                let br = RectF::new(row.x + 8.0, row.y + 12.0, 38.0, 20.0);
                d.fill_rrect(br, 6.0, b_col.with_alpha(0.18));
                let badge_lbl = if it.is_incoming { "IN" } else { &it.ext_badge };
                d.draw_text_center(badge_lbl, br, FontSlot::Micro, b_col);

                // Name + Meta
                let tx_x = row.x + 54.0;
                let tx_w = (row.w - 138.0).max(80.0);
                d.draw_text(
                    &it.name,
                    RectF::new(tx_x, row.y + 6.0, tx_w, 16.0),
                    FontSlot::BodySemi,
                    pal.ink,
                );
                let sub = if it.is_incoming {
                    format!("{}  •  From Phone", it.size_label)
                } else if it.downloads > 0 {
                    format!("{}  •  ↓ {} downloaded", it.size_label, it.downloads)
                } else {
                    format!("{}  •  Ready to scan", it.size_label)
                };
                d.draw_text(
                    &sub,
                    RectF::new(tx_x, row.y + 23.0, tx_w, 14.0),
                    FontSlot::Micro,
                    if it.is_incoming || it.downloads > 0 {
                        pal.green
                    } else {
                        pal.ink_dim
                    },
                );

                // Primary item action (Reveal for files, Copy for text)
                if let Some(p) = &it.path {
                    draw_btn(
                        d,
                        st,
                        RectF::new(row.x + row.w - 76.0, row.y + 11.0, 48.0, 22.0),
                        "Show",
                        pal.bg_card,
                        pal.bg_card_hover,
                        pal.ink_muted,
                        7.0,
                        FontSlot::Micro,
                        Action::RevealInExplorer(p.clone()),
                    );
                } else if let Some(txt) = &it.text {
                    draw_btn(
                        d,
                        st,
                        RectF::new(row.x + row.w - 76.0, row.y + 11.0, 48.0, 22.0),
                        "Copy",
                        pal.bg_card,
                        pal.bg_card_hover,
                        pal.ink_muted,
                        7.0,
                        FontSlot::Micro,
                        Action::CopyText(txt.clone()),
                    );
                }
                draw_icon_btn(
                    d,
                    st,
                    RectF::new(row.x + row.w - 24.0, row.y + 13.0, 18.0, 18.0),
                    Glyph::Close,
                    8.5,
                    false,
                    pal,
                    Action::RemoveDropItem(it.id.clone()),
                );
            }
            iy += rh + 6.0;
        }
        d.pop_clip();
    }
}

fn render_tab_limits(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let usage = st.ai_usage.clone();
    let header_text = if let Some(u) = &usage {
        format!(
            "30d Spend ${:.2}   •   Forecast ${:.0}/mo   •   Today ${:.2} ({} sessions)",
            u.month_spend_usd, u.month_forecast_usd, u.today_spend_usd, u.today_sessions
        )
    } else {
        "Scanning Antigravity, Claude Code, Codex & Cursor logs...".into()
    };
    d.draw_text(&header_text, RectF::new(b.x, b.y, b.w - 84.0, 24.0), FontSlot::BodySemi, pal.ink);
    draw_btn(
        d,
        st,
        RectF::new(b.x + b.w - 76.0, b.y, 76.0, 24.0),
        "Refresh",
        pal.bg_chip,
        pal.accent.with_alpha(0.28),
        pal.ink,
        10.0,
        FontSlot::Micro,
        Action::RefreshAiUsage,
    );

    let Some(u) = usage else {
        return;
    };
    let cw = (b.w - 12.0) * 0.5;
    let ch = 132.0;
    for (idx, t) in u.tools.iter().take(4).enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let cr = RectF::new(b.x + col * (cw + 12.0), b.y + 34.0 + row * (ch + 10.0), cw, ch);
        d.fill_rrect(cr, 16.0, pal.bg_card);
        d.stroke_rrect(cr, 16.0, 1.0, pal.border);

        let accent = match t.id.as_str() {
            "antigravity" => pal.purple,
            "claude" => pal.amber,
            "codex" => pal.green,
            _ => pal.blue,
        };
        d.draw_text(&t.name, RectF::new(cr.x + 12.0, cr.y + 10.0, 150.0, 18.0), FontSlot::BodySemi, pal.ink);
        d.draw_text_right(
            &format!("${:.2} today", t.today_usd),
            RectF::new(cr.x + cr.w - 110.0, cr.y + 10.0, 98.0, 18.0),
            FontSlot::Micro,
            accent,
        );
        d.draw_text(&t.subtitle, RectF::new(cr.x + 12.0, cr.y + 27.0, cr.w - 24.0, 14.0), FontSlot::Micro, pal.ink_dim);

        // 5h RingGauge
        draw_ring_gauge(
            d,
            cr.x + 38.0,
            cr.y + 78.0,
            22.0,
            4.5,
            t.primary.pct as f32,
            &format!("{:.0}%", t.primary.pct),
            accent,
            pal,
        );
        d.draw_text(&t.primary.label, RectF::new(cr.x + 70.0, cr.y + 52.0, 110.0, 14.0), FontSlot::Micro, pal.ink_muted);
        d.draw_text(&t.primary.detail, RectF::new(cr.x + 70.0, cr.y + 66.0, cr.w - 82.0, 15.0), FontSlot::Caption, pal.ink);
        d.draw_text(&t.primary.reset_text, RectF::new(cr.x + 70.0, cr.y + 82.0, cr.w - 82.0, 14.0), FontSlot::Micro, pal.ink_dim);

        // 7d SegMeter
        d.draw_text(
            &format!("{} {:.0}%", t.secondary.label, t.secondary.pct),
            RectF::new(cr.x + 12.0, cr.y + 106.0, 100.0, 14.0),
            FontSlot::Micro,
            pal.ink_muted,
        );
        draw_seg_meter(
            d,
            RectF::new(cr.x + 114.0, cr.y + 110.0, cr.w - 126.0, 6.0),
            t.secondary.pct as f32,
            14,
            accent,
            pal,
        );
    }
}

fn render_tab_health(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    // Top 3-way sub-mode switcher: Vitals | Storage Radar | Behind My Back
    let modes = [
        (HealthMode::Vitals, "PC Vitals", 82.0),
        (HealthMode::Storage, "Storage Radar", 108.0),
        (HealthMode::BehindBack, "Behind My Back", 118.0),
    ];
    let mut mx = b.x;
    for (m, lbl, mw) in modes {
        let active = st.health_mode == m;
        draw_btn(
            d,
            st,
            RectF::new(mx, b.y, mw, 22.0),
            lbl,
            if active { pal.accent.with_alpha(0.24) } else { pal.bg_chip },
            pal.bg_card_hover,
            if active { pal.ink } else { pal.ink_muted },
            11.0,
            FontSlot::Micro,
            Action::SelectHealthMode(m),
        );
        mx += mw + 6.0;
    }

    let sub_b = RectF::new(b.x, b.y + 28.0, b.w, b.h - 28.0);
    match st.health_mode {
        HealthMode::Storage => {
            draw_btn(
                d,
                st,
                RectF::new(b.x + b.w - 76.0, b.y, 76.0, 22.0),
                if st.storage_scanning { "Scanning" } else { "Rescan" },
                pal.bg_chip,
                pal.accent.with_alpha(0.28),
                pal.ink,
                10.0,
                FontSlot::Micro,
                Action::RefreshStorageRadar,
            );
            render_health_storage(d, st, sub_b, pal);
            return;
        }
        HealthMode::BehindBack => {
            draw_btn(
                d,
                st,
                RectF::new(b.x + b.w - 76.0, b.y, 76.0, 22.0),
                if st.behind_scanning { "Scanning" } else { "Refresh" },
                pal.bg_chip,
                pal.accent.with_alpha(0.28),
                pal.ink,
                10.0,
                FontSlot::Micro,
                Action::RefreshBehindBack,
            );
            render_health_behind_back(d, st, sub_b, pal);
            return;
        }
        HealthMode::Vitals => {}
    }

    let b = sub_b;
    let report = st.health.clone();
    let (status_col, headline, suggestion, disk_free, disk_total) = if let Some(h) = &report {
        let col = match h.status.as_str() {
            "high" => pal.red,
            "elevated" => pal.amber,
            _ => pal.green,
        };
        (col, h.headline.clone(), h.suggestion.clone(), h.disk_c_free_gb, h.disk_c_total_gb)
    } else {
        (
            pal.green,
            "Analyzing PC performance...".into(),
            "Click Refresh for live process diagnosis".into(),
            0.0,
            1.0,
        )
    };

    // Diagnosis Banner
    let banner = RectF::new(b.x, b.y, b.w, 44.0);
    d.fill_rrect(banner, 13.0, status_col.with_alpha(0.11));
    d.stroke_rrect(banner, 13.0, 1.0, status_col.with_alpha(0.36));
    d.fill_circle(banner.x + 15.0, banner.y + 15.0, 4.0, status_col);
    d.draw_text(&headline, RectF::new(banner.x + 26.0, banner.y + 6.0, b.w - 186.0, 16.0), FontSlot::BodySemi, pal.ink);
    d.draw_text(&suggestion, RectF::new(banner.x + 26.0, banner.y + 23.0, b.w - 186.0, 15.0), FontSlot::Micro, pal.ink_muted);

    draw_btn(
        d,
        st,
        RectF::new(banner.x + b.w - 150.0, banner.y + 10.0, 66.0, 24.0),
        "Refresh",
        pal.bg_chip,
        pal.bg_card_hover,
        pal.ink,
        9.0,
        FontSlot::Micro,
        Action::RefreshHealth,
    );
    draw_btn(
        d,
        st,
        RectF::new(banner.x + b.w - 78.0, banner.y + 10.0, 68.0, 24.0),
        "Task Mgr",
        pal.bg_chip,
        pal.accent.with_alpha(0.28),
        pal.ink,
        9.0,
        FontSlot::Micro,
        Action::OpenExternal("taskmgr.exe".into()),
    );

    // 3 Hardware ArcGauges
    let gy = b.y + 52.0;
    let gw = (b.w - 20.0) / 3.0;
    let gh = 100.0;
    let disk_used_pct = if disk_total > 0.1 {
        ((disk_total - disk_free) / disk_total * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let dials = [
        (
            st.vitals.cpu_pct,
            format!("{:.0}%", st.vitals.cpu_pct),
            "CPU LOAD",
            format!("↓{:.0} ↑{:.0} KB/s", st.vitals.net_rx_kbps, st.vitals.net_tx_kbps),
            if st.vitals.cpu_pct > 75.0 { pal.red } else { pal.blue },
        ),
        (
            st.vitals.mem_pct,
            format!("{:.0}%", st.vitals.mem_pct),
            "MEMORY",
            format!("{:.1} / {:.0} GB", st.vitals.mem_used_gb, st.vitals.mem_total_gb),
            if st.vitals.mem_pct > 82.0 { pal.amber } else { pal.purple },
        ),
        (
            disk_used_pct,
            format!("{:.0} GB", disk_free),
            "C: FREE",
            format!("{:.0}% used", disk_used_pct),
            if disk_free < 20.0 && disk_total > 1.0 { pal.red } else { pal.green },
        ),
    ];
    for (i, (pct, val, lbl, sub, col)) in dials.iter().enumerate() {
        let dr = RectF::new(b.x + i as f32 * (gw + 10.0), gy, gw, gh);
        d.fill_rrect(dr, 14.0, pal.bg_card);
        d.stroke_rrect(dr, 14.0, 1.0, pal.border);
        draw_arc_gauge(d, dr.x + dr.w * 0.5, dr.y + 46.0, 31.0, *pct, val, lbl, sub, *col, pal);
    }

    // Bottom split: Top Culprits (left) + Quick Controls (right)
    let by = gy + gh + 8.0;
    let bh = b.y + b.h - by;
    let left = RectF::new(b.x, by, 390.0, bh);
    d.fill_rrect(left, 14.0, pal.bg_card);
    d.stroke_rrect(left, 14.0, 1.0, pal.border);
    d.draw_text("Top Memory Consumers", RectF::new(left.x + 12.0, left.y + 7.0, 200.0, 16.0), FontSlot::BodySemi, pal.ink);
    if let Some(h) = &report {
        let mut cy = left.y + 26.0;
        for c in h.top_mem.iter().take(4) {
            if cy + 21.0 > left.y + left.h {
                break;
            }
            d.draw_text(
                &format!("{} ({})", c.name, c.proc_count),
                RectF::new(left.x + 12.0, cy, 175.0, 19.0),
                FontSlot::Caption,
                pal.ink,
            );
            d.draw_text_right(
                &format!("{:.0} MB · {:.0}%", c.mem_mb, c.cpu_pct),
                RectF::new(left.x + 190.0, cy, 130.0, 19.0),
                FontSlot::MonoSmall,
                pal.ink_muted,
            );
            draw_btn(
                d,
                st,
                RectF::new(left.x + left.w - 58.0, cy + 1.0, 48.0, 17.0),
                "End",
                pal.red.with_alpha(0.18),
                pal.red.with_alpha(0.36),
                pal.red,
                8.0,
                FontSlot::Micro,
                Action::EndAppProcess(c.name.clone()),
            );
            cy += 22.0;
        }
    }

    let right = RectF::new(left.x + left.w + 10.0, by, b.w - left.w - 10.0, bh);
    d.fill_rrect(right, 14.0, pal.bg_card);
    d.stroke_rrect(right, 14.0, 1.0, pal.border);
    d.draw_text("Quick Controls", RectF::new(right.x + 12.0, right.y + 7.0, 150.0, 16.0), FontSlot::BodySemi, pal.ink);

    let mic_lbl = if st.mic.muted { "Mic: MUTED" } else { "Mic: Live" };
    draw_btn(
        d,
        st,
        RectF::new(right.x + 10.0, right.y + 28.0, right.w - 20.0, 24.0),
        mic_lbl,
        if st.mic.muted { pal.red.with_alpha(0.24) } else { pal.bg_chip },
        pal.bg_card_hover,
        if st.mic.muted { pal.red } else { pal.ink },
        9.0,
        FontSlot::Caption,
        Action::ToggleMic,
    );

    d.draw_text("Keep Awake", RectF::new(right.x + 12.0, right.y + 57.0, 120.0, 14.0), FontSlot::Micro, pal.ink_muted);
    let modes = [("off", "Off"), ("30m", "30m"), ("2h", "2h"), ("indefinite", "∞")];
    let bw = (right.w - 20.0 - 12.0) / 4.0;
    for (i, (m, lbl)) in modes.iter().enumerate() {
        let active = st.caffeine.mode == *m;
        draw_btn(
            d,
            st,
            RectF::new(right.x + 10.0 + i as f32 * (bw + 4.0), right.y + 73.0, bw, 22.0),
            lbl,
            if active { pal.amber.with_alpha(0.28) } else { pal.bg_chip },
            pal.amber.with_alpha(0.36),
            if active { pal.amber } else { pal.ink_muted },
            8.0,
            FontSlot::Micro,
            Action::SetCaffeine((*m).into()),
        );
    }
    let priv_txt = if st.privacy.cam_active || st.privacy.mic_active {
        format!(
            "Live: {}{}",
            if st.privacy.cam_active { "Cam " } else { "" },
            if st.privacy.mic_active { "Mic" } else { "" }
        )
    } else {
        "Privacy: Cam & Mic Idle".into()
    };
    d.draw_text(
        &priv_txt,
        RectF::new(right.x + 12.0, right.y + 100.0, right.w - 24.0, 16.0),
        FontSlot::Micro,
        if st.privacy.cam_active || st.privacy.mic_active { pal.amber } else { pal.ink_dim },
    );
}

fn render_health_storage(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let Some(rep) = st.storage_radar.clone() else {
        let card = RectF::new(b.x, b.y, b.w, 120.0);
        d.fill_rrect(card, 16.0, pal.bg_card);
        d.draw_text_center(
            "Scanning Downloads, Desktop, Documents, Videos, Pictures & Temp...",
            card,
            FontSlot::Caption,
            pal.ink_muted,
        );
        return;
    };

    // Summary banner
    let top = RectF::new(b.x, b.y, b.w, 30.0);
    d.fill_rrect(top, 11.0, pal.bg_card);
    d.stroke_rrect(top, 11.0, 1.0, pal.border);
    d.draw_text(
        &format!(
            "Scanned {:.2} GB across user hotspots   •   {} large files   •   {} duplicate groups",
            rep.scanned_gb,
            rep.large_files.len(),
            rep.duplicates.len()
        ),
        RectF::new(top.x + 12.0, top.y, 440.0, 30.0),
        FontSlot::Micro,
        pal.ink,
    );
    d.draw_text_right(
        &format!("Reclaimable: {}", fmt_size_mb(rep.reclaimable_mb)),
        RectF::new(top.x + top.w - 154.0, top.y, 142.0, 30.0),
        FontSlot::Micro,
        if rep.reclaimable_mb > 50.0 { pal.amber } else { pal.green },
    );

    let y0 = b.y + 38.0;
    let h0 = b.h - 38.0;
    let lw = 256.0;
    let rw = b.w - lw - 10.0;

    // Left top: Heavyweight Folders
    let fcard = RectF::new(b.x, y0, lw, 134.0);
    d.fill_rrect(fcard, 14.0, pal.bg_card);
    d.stroke_rrect(fcard, 14.0, 1.0, pal.border);
    d.draw_text("Heavy Folders", RectF::new(fcard.x + 10.0, fcard.y + 7.0, 150.0, 15.0), FontSlot::BodySemi, pal.ink);
    let max_f = rep.folders.first().map(|f| f.size_mb).unwrap_or(1.0).max(1.0);
    let mut fy = fcard.y + 26.0;
    for f in rep.folders.iter().take(5) {
        d.draw_text(&f.name, RectF::new(fcard.x + 10.0, fy, 84.0, 18.0), FontSlot::Micro, pal.ink);
        draw_seg_meter(
            d,
            RectF::new(fcard.x + 94.0, fy + 6.0, 56.0, 6.0),
            ((f.size_mb / max_f) * 100.0) as f32,
            8,
            pal.purple,
            pal,
        );
        d.draw_text_right(&fmt_size_mb(f.size_mb), RectF::new(fcard.x + 150.0, fy, 54.0, 18.0), FontSlot::Micro, pal.ink_muted);
        draw_btn(
            d,
            st,
            RectF::new(fcard.x + lw - 46.0, fy + 1.0, 38.0, 16.0),
            "Open",
            pal.bg_chip,
            pal.accent.with_alpha(0.30),
            pal.accent,
            7.0,
            FontSlot::Micro,
            Action::RevealInExplorer(f.path.clone()),
        );
        fy += 21.0;
    }

    // Left bottom: Duplicate Files
    let dcard = RectF::new(b.x, y0 + 142.0, lw, h0 - 142.0);
    d.fill_rrect(dcard, 14.0, pal.bg_card);
    d.stroke_rrect(dcard, 14.0, 1.0, pal.border);
    d.draw_text("Duplicate Files (>=1 MB)", RectF::new(dcard.x + 10.0, dcard.y + 7.0, 190.0, 15.0), FontSlot::BodySemi, pal.amber);
    if rep.duplicates.is_empty() {
        d.draw_text_center("No large duplicates found", RectF::new(dcard.x, dcard.y + 38.0, lw, 20.0), FontSlot::Micro, pal.ink_dim);
    } else {
        let mut dy = dcard.y + 26.0;
        for dup in rep.duplicates.iter().take(4) {
            if dy + 20.0 > dcard.y + dcard.h {
                break;
            }
            d.draw_text(
                &format!("{} (×{})", dup.name, dup.count),
                RectF::new(dcard.x + 10.0, dy, 134.0, 18.0),
                FontSlot::Micro,
                pal.ink,
            );
            d.draw_text_right(
                &format!("-{}", fmt_size_mb(dup.reclaim_mb)),
                RectF::new(dcard.x + 146.0, dy, 56.0, 18.0),
                FontSlot::Micro,
                pal.amber,
            );
            draw_btn(
                d,
                st,
                RectF::new(dcard.x + lw - 46.0, dy + 1.0, 38.0, 16.0),
                "Show",
                pal.amber.with_alpha(0.18),
                pal.amber.with_alpha(0.34),
                pal.amber,
                7.0,
                FontSlot::Micro,
                Action::RevealInExplorer(dup.sample_path.clone()),
            );
            dy += 21.0;
        }
    }

    // Right column: Largest Files (>20 MB)
    let lcard = RectF::new(b.x + lw + 10.0, y0, rw, h0);
    d.fill_rrect(lcard, 14.0, pal.bg_card);
    d.stroke_rrect(lcard, 14.0, 1.0, pal.border);
    d.draw_text("Largest Files (>20 MB)", RectF::new(lcard.x + 12.0, lcard.y + 8.0, 200.0, 16.0), FontSlot::BodySemi, pal.ink);
    if rep.large_files.is_empty() {
        d.draw_text_center("No files over 20 MB in user folders", lcard, FontSlot::Caption, pal.ink_dim);
    } else {
        let mut ly = lcard.y + 28.0;
        for lf in rep.large_files.iter().take(8) {
            if ly + 26.0 > lcard.y + lcard.h {
                break;
            }
            let rr = RectF::new(lcard.x + 8.0, ly, rw - 16.0, 24.0);
            let hov = is_hovered(st, rr);
            d.fill_rrect(rr, 8.0, if hov { pal.bg_card_hover } else { pal.bg_chip.with_alpha(0.45) });
            d.fill_rrect(RectF::new(rr.x + 4.0, rr.y + 4.0, 34.0, 16.0), 5.0, pal.blue.with_alpha(0.22));
            d.draw_text_center(&lf.ext, RectF::new(rr.x + 4.0, rr.y + 4.0, 34.0, 16.0), FontSlot::Micro, pal.blue);
            d.draw_text(
                &format!("{}  ·  {}", lf.name, lf.folder),
                RectF::new(rr.x + 44.0, rr.y + 2.0, rr.w - 152.0, 20.0),
                FontSlot::Micro,
                pal.ink,
            );
            d.draw_text_right(
                &fmt_size_mb(lf.size_mb),
                RectF::new(rr.x + rr.w - 106.0, rr.y + 2.0, 56.0, 20.0),
                FontSlot::MonoSmall,
                pal.red,
            );
            draw_btn(
                d,
                st,
                RectF::new(rr.x + rr.w - 46.0, rr.y + 4.0, 42.0, 16.0),
                "Show",
                pal.accent.with_alpha(0.18),
                pal.accent.with_alpha(0.34),
                pal.accent,
                7.0,
                FontSlot::Micro,
                Action::RevealInExplorer(lf.path.clone()),
            );
            push_hit(st, rr, Action::RevealInExplorer(lf.path.clone()));
            ly += 27.0;
        }
    }
}

fn render_health_behind_back(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let Some(rep) = st.behind_back.clone() else {
        let card = RectF::new(b.x, b.y, b.w, 120.0);
        d.fill_rrect(card, 16.0, pal.bg_card);
        d.draw_text_center(
            "Auditing Mic/Camera history, Startup apps, Network talkers & Wake locks...",
            card,
            FontSlot::Caption,
            pal.ink_muted,
        );
        return;
    };

    let lw = (b.w - 10.0) * 0.51;
    let rw = b.w - lw - 10.0;

    // Left Top: Mic & Camera Access Timeline
    let tcard = RectF::new(b.x, b.y, lw, 168.0);
    d.fill_rrect(tcard, 14.0, pal.bg_card);
    d.stroke_rrect(tcard, 14.0, 1.0, pal.border);
    d.draw_text("Recent Mic & Camera Access", RectF::new(tcard.x + 12.0, tcard.y + 8.0, 220.0, 16.0), FontSlot::BodySemi, pal.ink);
    if rep.timeline.is_empty() {
        d.draw_text_center("No recent Mic/Cam usage recorded", tcard, FontSlot::Micro, pal.ink_dim);
    } else {
        let mut ty = tcard.y + 28.0;
        for ev in rep.timeline.iter().take(6) {
            if ty + 21.0 > tcard.y + tcard.h {
                break;
            }
            let badge_col = if ev.device == "Cam" { pal.green } else { pal.amber };
            d.fill_rrect(RectF::new(tcard.x + 10.0, ty + 2.0, 34.0, 16.0), 6.0, badge_col.with_alpha(0.22));
            d.draw_text_center(&ev.device.to_uppercase(), RectF::new(tcard.x + 10.0, ty + 2.0, 34.0, 16.0), FontSlot::Micro, badge_col);
            d.draw_text(&ev.app, RectF::new(tcard.x + 50.0, ty, lw - 128.0, 20.0), FontSlot::Caption, pal.ink);
            d.draw_text_right(
                &ev.ago_text,
                RectF::new(tcard.x + lw - 76.0, ty, 66.0, 20.0),
                FontSlot::Micro,
                if ev.active_now { pal.red } else { pal.ink_muted },
            );
            ty += 22.0;
        }
    }

    // Left Bottom: Apps Keeping PC Awake
    let wcard = RectF::new(b.x, b.y + 176.0, lw, b.h - 176.0);
    d.fill_rrect(wcard, 14.0, pal.bg_card);
    d.stroke_rrect(wcard, 14.0, 1.0, pal.border);
    d.draw_text("Keeping PC Awake", RectF::new(wcard.x + 12.0, wcard.y + 7.0, 180.0, 16.0), FontSlot::BodySemi, pal.amber);
    if rep.wake_blockers.is_empty() {
        d.draw_text(
            "All clear — no apps blocking sleep right now",
            RectF::new(wcard.x + 12.0, wcard.y + 34.0, lw - 24.0, 18.0),
            FontSlot::Micro,
            pal.green,
        );
    } else {
        let mut wy = wcard.y + 26.0;
        for wb in rep.wake_blockers.iter().take(4) {
            if wy + 20.0 > wcard.y + wcard.h {
                break;
            }
            d.draw_text(
                &format!("[{}] {} — {}", wb.kind, wb.app, wb.reason),
                RectF::new(wcard.x + 12.0, wy, lw - 24.0, 18.0),
                FontSlot::Micro,
                pal.ink_muted,
            );
            wy += 20.0;
        }
    }

    // Right Top: Active Network Talkers
    let rx = b.x + lw + 10.0;
    let ncard = RectF::new(rx, b.y, rw, 146.0);
    d.fill_rrect(ncard, 14.0, pal.bg_card);
    d.stroke_rrect(ncard, 14.0, 1.0, pal.border);
    d.draw_text(
        &format!("Network Activity (↓{:.0} ↑{:.0} KB/s)", st.vitals.net_rx_kbps, st.vitals.net_tx_kbps),
        RectF::new(ncard.x + 12.0, ncard.y + 8.0, rw - 24.0, 16.0),
        FontSlot::BodySemi,
        pal.blue,
    );
    if rep.net_talkers.is_empty() {
        d.draw_text_center("No active external TCP connections", ncard, FontSlot::Micro, pal.ink_dim);
    } else {
        let mut ny = ncard.y + 28.0;
        for nt in rep.net_talkers.iter().take(5) {
            d.draw_text(&nt.app, RectF::new(ncard.x + 12.0, ny, 108.0, 19.0), FontSlot::Caption, pal.ink);
            d.draw_text(&nt.sample_remote, RectF::new(ncard.x + 122.0, ny, rw - 178.0, 19.0), FontSlot::Micro, pal.ink_dim);
            d.fill_rrect(RectF::new(ncard.x + rw - 52.0, ny + 2.0, 42.0, 16.0), 7.0, pal.blue.with_alpha(0.20));
            d.draw_text_center(&format!("{} conn", nt.conns), RectF::new(ncard.x + rw - 52.0, ny + 2.0, 42.0, 16.0), FontSlot::Micro, pal.blue);
            ny += 22.0;
        }
    }

    // Right Bottom: Auto-Start Apps
    let scard = RectF::new(rx, b.y + 154.0, rw, b.h - 154.0);
    d.fill_rrect(scard, 14.0, pal.bg_card);
    d.stroke_rrect(scard, 14.0, 1.0, pal.border);
    d.draw_text(
        &format!("Auto-Start Apps ({})", rep.startup_apps.len()),
        RectF::new(scard.x + 12.0, scard.y + 7.0, 150.0, 16.0),
        FontSlot::BodySemi,
        pal.purple,
    );
    draw_btn(
        d,
        st,
        RectF::new(scard.x + rw - 76.0, scard.y + 6.0, 66.0, 18.0),
        "Manage",
        pal.purple.with_alpha(0.20),
        pal.purple.with_alpha(0.36),
        pal.purple,
        7.0,
        FontSlot::Micro,
        Action::OpenExternal("ms-settings:startupapps".into()),
    );
    let mut sy = scard.y + 27.0;
    for app in rep.startup_apps.iter().take(5) {
        if sy + 19.0 > scard.y + scard.h {
            break;
        }
        d.draw_text(&app.name, RectF::new(scard.x + 12.0, sy, rw - 74.0, 18.0), FontSlot::Micro, pal.ink);
        d.draw_text_right(&app.scope, RectF::new(scard.x + rw - 60.0, sy, 48.0, 18.0), FontSlot::Micro, pal.ink_dim);
        sy += 19.0;
    }
}

fn render_tab_clipboard(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let search_r = RectF::new(b.x, b.y, b.w - 116.0, 28.0);
    let focused = st.focus == FocusInput::Clipboard;
    d.fill_rrect(search_r, 10.0, pal.bg_card);
    d.stroke_rrect(search_r, 10.0, 1.0, if focused { pal.accent } else { pal.border });
    let txt = if st.clip_query.is_empty() {
        if focused { "|" } else { "Search clipboard history..." }
    } else {
        &st.clip_query
    };
    d.draw_text(
        txt,
        RectF::new(search_r.x + 10.0, search_r.y, search_r.w - 20.0, 28.0),
        FontSlot::Caption,
        if st.clip_query.is_empty() && !focused { pal.ink_dim } else { pal.ink },
    );
    push_hit(st, search_r, Action::FocusInput(FocusInput::Clipboard));

    draw_btn(
        d,
        st,
        RectF::new(b.x + b.w - 108.0, b.y, 108.0, 28.0),
        "Clear Unpinned",
        pal.bg_chip,
        pal.red.with_alpha(0.24),
        pal.ink_muted,
        10.0,
        FontSlot::Micro,
        Action::ClearUnpinnedClips,
    );

    let clips = st.clips.clone();
    if clips.is_empty() {
        d.draw_text_center(
            "Copy anything — text, URLs, JSON, JWTs & timestamps appear here",
            RectF::new(b.x, b.y + 100.0, b.w, 24.0),
            FontSlot::Caption,
            pal.ink_dim,
        );
        return;
    }

    let mut y = b.y + 36.0 - st.scroll_y;
    for clip in clips.iter().take(18) {
        let cr = RectF::new(b.x, y, b.w, 46.0);
        if cr.y + cr.h >= b.y + 34.0 && cr.y <= b.y + b.h {
            let hov = is_hovered(st, cr);
            d.fill_rrect(cr, 12.0, if hov { pal.bg_card_hover } else { pal.bg_card });
            d.stroke_rrect(cr, 12.0, 1.0, if clip.pinned { pal.amber.with_alpha(0.45) } else { pal.border });

            let badge_col = match clip.kind.as_str() {
                "url" => pal.blue,
                "jwt" | "json" => pal.purple,
                "timestamp" => pal.amber,
                "color" => pal.green,
                _ => pal.ink_dim,
            };
            d.fill_rrect(RectF::new(cr.x + 10.0, cr.y + 14.0, 44.0, 18.0), 6.0, badge_col.with_alpha(0.20));
            d.draw_text_center(
                &clip.kind.to_uppercase(),
                RectF::new(cr.x + 10.0, cr.y + 14.0, 44.0, 18.0),
                FontSlot::Micro,
                badge_col,
            );

            let one_line: String = clip.content.chars().take(90).map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
            d.draw_text(
                &one_line,
                RectF::new(cr.x + 62.0, cr.y + 6.0, cr.w - 240.0, 34.0),
                FontSlot::Caption,
                pal.ink,
            );

            let mut rx = cr.x + cr.w - 10.0;
            // Delete
            rx -= 22.0;
            draw_icon_btn(d, st, RectF::new(rx, cr.y + 13.0, 20.0, 20.0), Glyph::Close, 8.5, false, pal, Action::DeleteClip(clip.id));
            // Pin
            rx -= 40.0;
            draw_btn(
                d,
                st,
                RectF::new(rx, cr.y + 13.0, 36.0, 20.0),
                if clip.pinned { "Unpin" } else { "Pin" },
                if clip.pinned { pal.amber.with_alpha(0.24) } else { pal.bg_chip },
                pal.amber.with_alpha(0.36),
                if clip.pinned { pal.amber } else { pal.ink_muted },
                8.0,
                FontSlot::Micro,
                Action::TogglePinClip(clip.id),
            );
            // Smart transform if applicable
            if let Some((lbl, out)) = clip_smart_transform(&clip.kind, &clip.content) {
                rx -= 76.0;
                draw_btn(
                    d,
                    st,
                    RectF::new(rx, cr.y + 13.0, 72.0, 20.0),
                    lbl,
                    pal.purple.with_alpha(0.24),
                    pal.purple.with_alpha(0.38),
                    pal.purple,
                    8.0,
                    FontSlot::Micro,
                    Action::CopyText(out),
                );
            }
            // Click body to paste into previous window
            push_hit(
                st,
                RectF::new(cr.x, cr.y, (rx - cr.x - 4.0).max(80.0), cr.h),
                Action::PasteClip {
                    content: clip.content.clone(),
                    plain: true,
                },
            );
        }
        y += 52.0;
    }
}

fn render_tab_workspaces(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    // Top bar: One-click Smart Window Layouts
    let lbar = RectF::new(b.x, b.y, b.w, 42.0);
    d.fill_rrect(lbar, 14.0, pal.bg_card);
    d.stroke_rrect(lbar, 14.0, 1.0, pal.border);
    d.draw_text("Smart Layouts", RectF::new(lbar.x + 12.0, lbar.y, 92.0, 42.0), FontSlot::BodySemi, pal.ink);
    let layouts = [
        ("split50", "Split 50/50"),
        ("code65", "Code 65/35"),
        ("focus", "Focus 75%"),
        ("tri", "Tri-Pane"),
        ("grid2x2", "2×2 Grid"),
    ];
    let lbw = (lbar.w - 118.0 - 24.0) / 5.0;
    for (i, (id, lbl)) in layouts.iter().enumerate() {
        draw_btn(
            d,
            st,
            RectF::new(lbar.x + 108.0 + i as f32 * (lbw + 6.0), lbar.y + 8.0, lbw, 26.0),
            lbl,
            pal.bg_chip,
            pal.accent.with_alpha(0.28),
            pal.ink,
            9.0,
            FontSlot::Micro,
            Action::ApplySmartLayout(id),
        );
    }

    let b = RectF::new(b.x, b.y + 50.0, b.w, b.h - 50.0);
    // Left half: Workspace Memory
    let lw = (b.w - 12.0) * 0.52;
    let rw = b.w - lw - 12.0;

    let lcard = RectF::new(b.x, b.y, lw, b.h);
    d.fill_rrect(lcard, 16.0, pal.bg_card);
    d.stroke_rrect(lcard, 16.0, 1.0, pal.border);
    d.draw_text("Workspace Memory", RectF::new(lcard.x + 12.0, lcard.y + 10.0, 160.0, 18.0), FontSlot::BodySemi, pal.ink);

    let inp = RectF::new(lcard.x + 12.0, lcard.y + 34.0, lw - 102.0, 26.0);
    let focused = st.focus == FocusInput::WorkspaceName;
    d.fill_rrect(inp, 9.0, pal.bg_chip.with_alpha(0.6));
    d.stroke_rrect(inp, 9.0, 1.0, if focused { pal.accent } else { pal.border });
    let txt = if st.ws_name_input.is_empty() {
        if focused { "|" } else { "Name (e.g. Deep Work)..." }
    } else {
        &st.ws_name_input
    };
    d.draw_text(
        txt,
        RectF::new(inp.x + 8.0, inp.y, inp.w - 16.0, 26.0),
        FontSlot::Micro,
        if st.ws_name_input.is_empty() && !focused { pal.ink_dim } else { pal.ink },
    );
    push_hit(st, inp, Action::FocusInput(FocusInput::WorkspaceName));

    draw_btn(
        d,
        st,
        RectF::new(inp.x + inp.w + 6.0, lcard.y + 34.0, 72.0, 26.0),
        "Save Now",
        pal.accent.with_alpha(0.24),
        pal.accent.with_alpha(0.40),
        pal.accent,
        9.0,
        FontSlot::Micro,
        Action::SaveWorkspace,
    );

    let wss = st.workspaces.clone();
    if wss.is_empty() {
        d.draw_text_center(
            "Save open windows & positions in 1 click",
            RectF::new(lcard.x + 12.0, lcard.y + 110.0, lw - 24.0, 22.0),
            FontSlot::Caption,
            pal.ink_dim,
        );
    } else {
        let mut wy = lcard.y + 68.0;
        for ws in wss.iter().take(4) {
            if wy + 44.0 > lcard.y + lcard.h {
                break;
            }
            let wr = RectF::new(lcard.x + 10.0, wy, lw - 20.0, 42.0);
            d.fill_rrect(wr, 10.0, pal.bg_chip.with_alpha(0.55));
            d.draw_text(&ws.name, RectF::new(wr.x + 10.0, wr.y + 5.0, wr.w - 102.0, 16.0), FontSlot::BodySemi, pal.ink);
            d.draw_text(
                &format!("{} windows saved", ws.windows.len()),
                RectF::new(wr.x + 10.0, wr.y + 22.0, wr.w - 102.0, 14.0),
                FontSlot::Micro,
                pal.ink_muted,
            );
            draw_btn(
                d,
                st,
                RectF::new(wr.x + wr.w - 86.0, wr.y + 10.0, 56.0, 22.0),
                "Restore",
                pal.green.with_alpha(0.22),
                pal.green.with_alpha(0.38),
                pal.green,
                8.0,
                FontSlot::Micro,
                Action::RestoreWorkspace(ws.id.clone()),
            );
            draw_icon_btn(
                d,
                st,
                RectF::new(wr.x + wr.w - 24.0, wr.y + 11.0, 20.0, 20.0),
                Glyph::Close,
                8.5,
                false,
                pal,
                Action::DeleteWorkspace(ws.id.clone()),
            );
            wy += 46.0;
        }
    }

    // Right half: Local Dev Servers + Saved Commands
    let rx = b.x + lw + 12.0;
    let scard = RectF::new(rx, b.y, rw, 148.0);
    d.fill_rrect(scard, 16.0, pal.bg_card);
    d.stroke_rrect(scard, 16.0, 1.0, pal.border);
    d.draw_text("Local Dev Servers", RectF::new(scard.x + 12.0, scard.y + 9.0, 160.0, 18.0), FontSlot::BodySemi, pal.ink);
    draw_btn(
        d,
        st,
        RectF::new(scard.x + rw - 68.0, scard.y + 8.0, 58.0, 20.0),
        "Scan",
        pal.bg_chip,
        pal.bg_card_hover,
        pal.ink_muted,
        8.0,
        FontSlot::Micro,
        Action::RefreshServers,
    );
    let servers = st.servers.clone();
    if servers.is_empty() {
        d.draw_text_center(
            "No local dev ports listening",
            RectF::new(scard.x + 10.0, scard.y + 62.0, rw - 20.0, 20.0),
            FontSlot::Caption,
            pal.ink_dim,
        );
    } else {
        let mut sy = scard.y + 32.0;
        for srv in servers.iter().take(3) {
            let sr = RectF::new(scard.x + 10.0, sy, rw - 20.0, 28.0);
            d.fill_rrect(sr, 9.0, pal.bg_chip.with_alpha(0.55));
            d.draw_text(
                &format!(":{}  {}", srv.port, srv.process),
                RectF::new(sr.x + 8.0, sr.y + 5.0, sr.w - 102.0, 18.0),
                FontSlot::MonoSmall,
                pal.ink,
            );
            draw_btn(
                d,
                st,
                RectF::new(sr.x + sr.w - 92.0, sr.y + 4.0, 44.0, 20.0),
                "Open",
                pal.blue.with_alpha(0.22),
                pal.blue.with_alpha(0.38),
                pal.blue,
                7.0,
                FontSlot::Micro,
                Action::OpenExternal(srv.url.clone()),
            );
            draw_btn(
                d,
                st,
                RectF::new(sr.x + sr.w - 44.0, sr.y + 4.0, 38.0, 20.0),
                "Kill",
                pal.red.with_alpha(0.20),
                pal.red.with_alpha(0.36),
                pal.red,
                7.0,
                FontSlot::Micro,
                Action::KillDevServer(srv.pid),
            );
            sy += 32.0;
        }
    }

    // Saved Commands card
    let ccard = RectF::new(rx, b.y + 156.0, rw, b.h - 156.0);
    d.fill_rrect(ccard, 16.0, pal.bg_card);
    d.stroke_rrect(ccard, 16.0, 1.0, pal.border);
    d.draw_text("Quick Commands", RectF::new(ccard.x + 12.0, ccard.y + 8.0, 160.0, 16.0), FontSlot::BodySemi, pal.ink);
    let cmds = st.prefs.saved_commands.clone();
    let mut cy = ccard.y + 28.0;
    for (name, cmd) in cmds.iter().take(3) {
        if cy + 23.0 > ccard.y + ccard.h {
            break;
        }
        draw_btn(
            d,
            st,
            RectF::new(ccard.x + 10.0, cy, rw - 20.0, 22.0),
            &format!("▶  {}", name),
            pal.bg_chip.with_alpha(0.65),
            pal.accent.with_alpha(0.24),
            pal.ink,
            8.0,
            FontSlot::Micro,
            Action::RunSavedCmd(cmd.clone()),
        );
        cy += 25.0;
    }
}

fn render_sub_search(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let inp = RectF::new(b.x, b.y, b.w, 34.0);
    let focused = st.focus == FocusInput::Search;
    d.fill_rrect(inp, 12.0, pal.bg_card);
    d.stroke_rrect(inp, 12.0, 1.2, if focused { pal.accent } else { pal.border });
    draw_glyph(d, Glyph::Search, inp.x + 18.0, inp.y + 17.0, 13.0, pal.accent);
    let txt = if st.search_query.is_empty() {
        if focused { "|" } else { "Search apps, Windows settings, recent files, or math (= 42*1.15)..." }
    } else {
        &st.search_query
    };
    d.draw_text(
        txt,
        RectF::new(inp.x + 34.0, inp.y, inp.w - 46.0, 34.0),
        FontSlot::Body,
        if st.search_query.is_empty() && !focused { pal.ink_dim } else { pal.ink },
    );
    push_hit(st, inp, Action::FocusInput(FocusInput::Search));

    // Filter chips
    let filters: &[(&str, &str)] = &[
        ("all", "All"),
        ("app", "Apps"),
        ("settings", "Settings"),
        ("recent", "Recent"),
        ("file", "Files"),
    ];
    let mut fx = b.x;
    for &(id, lbl) in filters {
        let active = st.search_filter == id;
        draw_btn(
            d,
            st,
            RectF::new(fx, b.y + 42.0, 62.0, 22.0),
            lbl,
            if active { pal.accent.with_alpha(0.24) } else { pal.bg_chip },
            pal.bg_card_hover,
            if active { pal.accent } else { pal.ink_muted },
            11.0,
            FontSlot::Micro,
            Action::SetSearchFilter(id),
        );
        fx += 68.0;
    }

    let mut y = b.y + 74.0;
    if let Some(ans) = eval_quick_calc(&st.search_query) {
        let cr = RectF::new(b.x, y, b.w, 38.0);
        d.fill_rrect(cr, 12.0, pal.amber.with_alpha(0.16));
        d.stroke_rrect(cr, 12.0, 1.0, pal.amber.with_alpha(0.45));
        d.draw_text(
            &format!("=  {}", ans),
            RectF::new(cr.x + 14.0, cr.y, cr.w - 110.0, 38.0),
            FontSlot::Title,
            pal.amber,
        );
        d.draw_text_right(
            "Click to copy",
            RectF::new(cr.x + cr.w - 104.0, cr.y, 92.0, 38.0),
            FontSlot::Micro,
            pal.ink_muted,
        );
        push_hit(st, cr, Action::CopyText(ans));
        y += 46.0;
    }

    let hits = st.search_hits.clone();
    for hit in hits.iter().take(6) {
        if y + 36.0 > b.y + b.h {
            break;
        }
        let hr = RectF::new(b.x, y, b.w, 34.0);
        let hov = is_hovered(st, hr);
        d.fill_rrect(hr, 10.0, if hov { pal.bg_card_hover } else { pal.bg_card });
        let kc = match hit.kind.as_str() {
            "settings" => pal.purple,
            "app" => pal.blue,
            "recent" => pal.amber,
            _ => pal.green,
        };
        d.fill_rrect(RectF::new(hr.x + 10.0, hr.y + 8.0, 56.0, 18.0), 6.0, kc.with_alpha(0.20));
        d.draw_text_center(&hit.kind.to_uppercase(), RectF::new(hr.x + 10.0, hr.y + 8.0, 56.0, 18.0), FontSlot::Micro, kc);
        d.draw_text(&hit.name, RectF::new(hr.x + 74.0, hr.y + 7.0, 250.0, 20.0), FontSlot::BodySemi, pal.ink);
        d.draw_text_right(&hit.path, RectF::new(hr.x + 330.0, hr.y + 7.0, hr.w - 342.0, 20.0), FontSlot::Micro, pal.ink_dim);
        push_hit(st, hr, Action::OpenExternal(hit.path.clone()));
        y += 38.0;
    }
}

fn render_sub_volume(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    // Top: Master Volume & Brightness interactive 14-segment scrub bars
    let vc = RectF::new(b.x, b.y, b.w, 82.0);
    d.fill_rrect(vc, 15.0, pal.bg_card);
    d.stroke_rrect(vc, 15.0, 1.0, pal.border);

    draw_icon_btn(
        d,
        st,
        RectF::new(vc.x + 10.0, vc.y + 10.0, 26.0, 26.0),
        if st.volume.muted { Glyph::SpeakerMute } else { Glyph::Speaker },
        13.0,
        st.volume.muted,
        pal,
        Action::ToggleMute,
    );
    d.draw_text("Master Volume", RectF::new(vc.x + 42.0, vc.y + 13.0, 96.0, 20.0), FontSlot::Caption, pal.ink);
    let vbar = RectF::new(vc.x + 142.0, vc.y + 17.0, vc.w - 196.0, 11.0);
    draw_seg_meter(d, vbar, st.volume.level as f32, 20, if st.volume.muted { pal.ink_dim } else { pal.accent }, pal);
    push_slider(st, RectF::new(vbar.x, vbar.y - 6.0, vbar.w, 24.0), Action::SetVolume(st.volume.level));
    d.draw_text_right(&format!("{}%", st.volume.level), RectF::new(vc.x + vc.w - 48.0, vc.y + 13.0, 36.0, 20.0), FontSlot::BodySemi, pal.ink);

    draw_glyph(d, Glyph::Sun, vc.x + 23.0, vc.y + 58.0, 13.0, pal.amber);
    d.draw_text("Brightness", RectF::new(vc.x + 42.0, vc.y + 48.0, 96.0, 20.0), FontSlot::Caption, pal.ink);
    let bbar = RectF::new(vc.x + 142.0, vc.y + 52.0, vc.w - 196.0, 11.0);
    draw_seg_meter(d, bbar, st.brightness as f32, 20, pal.amber, pal);
    push_slider(st, RectF::new(bbar.x, bbar.y - 6.0, bbar.w, 24.0), Action::SetBrightness(st.brightness));
    d.draw_text_right(&format!("{}%", st.brightness), RectF::new(vc.x + vc.w - 48.0, vc.y + 48.0, 36.0, 20.0), FontSlot::BodySemi, pal.ink);

    // Middle split: Audio Outputs + Mic Inputs + Display Mode
    let my = b.y + 92.0;
    let cw = (b.w - 12.0) * 0.5;
    let lbox = RectF::new(b.x, my, cw, b.h - 92.0);
    d.fill_rrect(lbox, 15.0, pal.bg_card);
    d.stroke_rrect(lbox, 15.0, 1.0, pal.border);

    d.draw_text("Output Devices", RectF::new(lbox.x + 12.0, lbox.y + 8.0, 140.0, 16.0), FontSlot::Micro, pal.ink_muted);
    let mut oy = lbox.y + 26.0;
    for dev in st.outputs.clone().iter().take(3) {
        draw_btn(
            d,
            st,
            RectF::new(lbox.x + 10.0, oy, cw - 20.0, 24.0),
            &format!("{} {}", if dev.is_default { "●" } else { "○" }, dev.name),
            if dev.is_default { pal.accent.with_alpha(0.22) } else { pal.bg_chip.with_alpha(0.5) },
            pal.bg_card_hover,
            if dev.is_default { pal.ink } else { pal.ink_muted },
            8.0,
            FontSlot::Micro,
            Action::SetAudioOutput(dev.id.clone()),
        );
        oy += 28.0;
    }

    d.draw_text("Microphone Input", RectF::new(lbox.x + 12.0, oy + 4.0, 140.0, 16.0), FontSlot::Micro, pal.ink_muted);
    oy += 22.0;
    for dev in st.inputs.clone().iter().take(2) {
        if oy + 24.0 > lbox.y + lbox.h {
            break;
        }
        draw_btn(
            d,
            st,
            RectF::new(lbox.x + 10.0, oy, cw - 20.0, 24.0),
            &format!("{} {}", if dev.is_default { "●" } else { "○" }, dev.name),
            if dev.is_default { pal.green.with_alpha(0.22) } else { pal.bg_chip.with_alpha(0.5) },
            pal.bg_card_hover,
            if dev.is_default { pal.ink } else { pal.ink_muted },
            8.0,
            FontSlot::Micro,
            Action::SetAudioInput(dev.id.clone()),
        );
        oy += 28.0;
    }

    // Right box: Display Switcher + Per-App Volume Mixer
    let rbox = RectF::new(b.x + cw + 12.0, my, cw, b.h - 92.0);
    d.fill_rrect(rbox, 15.0, pal.bg_card);
    d.stroke_rrect(rbox, 15.0, 1.0, pal.border);
    d.draw_text("Display Mode", RectF::new(rbox.x + 12.0, rbox.y + 8.0, 140.0, 16.0), FontSlot::Micro, pal.ink_muted);
    let dmodes = [
        ("internal", "PC Only"),
        ("clone", "Duplicate"),
        ("extend", "Extend"),
        ("external", "2nd Only"),
    ];
    let dw = (cw - 20.0 - 12.0) / 4.0;
    for (i, (m, lbl)) in dmodes.iter().enumerate() {
        draw_btn(
            d,
            st,
            RectF::new(rbox.x + 10.0 + i as f32 * (dw + 4.0), rbox.y + 26.0, dw, 24.0),
            lbl,
            pal.bg_chip,
            pal.accent.with_alpha(0.28),
            pal.ink,
            8.0,
            FontSlot::Micro,
            Action::SwitchDisplay(m),
        );
    }

    d.draw_text("Per-App Volume Mixer", RectF::new(rbox.x + 12.0, rbox.y + 60.0, 180.0, 16.0), FontSlot::Micro, pal.ink_muted);
    let mut ay = rbox.y + 80.0;
    let sessions = st.app_sessions.clone();
    if sessions.is_empty() {
        d.draw_text("No active audio apps", RectF::new(rbox.x + 12.0, ay + 12.0, cw - 24.0, 18.0), FontSlot::Caption, pal.ink_dim);
    } else {
        for s in sessions.iter().take(4) {
            if ay + 28.0 > rbox.y + rbox.h {
                break;
            }
            d.draw_text(&s.name, RectF::new(rbox.x + 12.0, ay, 86.0, 20.0), FontSlot::Micro, pal.ink);
            let ab = RectF::new(rbox.x + 102.0, ay + 6.0, cw - 146.0, 8.0);
            draw_seg_meter(d, ab, s.level as f32, 12, pal.purple, pal);
            push_slider(
                st,
                RectF::new(ab.x, ab.y - 5.0, ab.w, 18.0),
                Action::SetAppVolume {
                    pid: s.pid,
                    level: s.level,
                },
            );
            d.draw_text_right(&format!("{}%", s.level), RectF::new(rbox.x + cw - 40.0, ay, 30.0, 20.0), FontSlot::Micro, pal.ink_muted);
            ay += 28.0;
        }
    }
}

fn render_sub_wifi(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let card = RectF::new(b.x, b.y, b.w, 130.0);
    d.fill_rrect(card, 16.0, pal.bg_card);
    d.stroke_rrect(card, 16.0, 1.0, pal.border);
    draw_glyph(d, Glyph::Wifi, card.x + 30.0, card.y + 38.0, 22.0, if st.wifi.connected { pal.green } else { pal.ink_dim });
    let title = if st.wifi.connected {
        st.wifi.ssid.clone()
    } else {
        "Wi-Fi Disconnected".into()
    };
    d.draw_text(&title, RectF::new(card.x + 56.0, card.y + 20.0, 320.0, 22.0), FontSlot::Title, pal.ink);
    d.draw_text(
        &format!("Signal strength: {}%", st.wifi.signal_pct),
        RectF::new(card.x + 56.0, card.y + 44.0, 240.0, 18.0),
        FontSlot::Caption,
        pal.ink_muted,
    );
    draw_seg_meter(d, RectF::new(card.x + 56.0, card.y + 70.0, 220.0, 8.0), st.wifi.signal_pct as f32, 16, pal.green, pal);

    draw_btn(
        d,
        st,
        RectF::new(card.x + 56.0, card.y + 92.0, 140.0, 26.0),
        "Windows Wi-Fi Settings",
        pal.accent.with_alpha(0.22),
        pal.accent.with_alpha(0.36),
        pal.accent,
        9.0,
        FontSlot::Micro,
        Action::OpenExternal("ms-settings:network-wifi".into()),
    );
    if st.wifi.connected {
        draw_btn(
            d,
            st,
            RectF::new(card.x + 204.0, card.y + 92.0, 96.0, 26.0),
            "Disconnect",
            pal.red.with_alpha(0.18),
            pal.red.with_alpha(0.34),
            pal.red,
            9.0,
            FontSlot::Micro,
            Action::DisconnectWifi,
        );
    }
}

fn render_sub_bt(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    d.draw_text("Bluetooth Devices & Batteries", RectF::new(b.x, b.y, 260.0, 24.0), FontSlot::BodySemi, pal.ink);
    draw_btn(
        d,
        st,
        RectF::new(b.x + b.w - 150.0, b.y, 150.0, 24.0),
        "Bluetooth Settings",
        pal.blue.with_alpha(0.22),
        pal.blue.with_alpha(0.36),
        pal.blue,
        9.0,
        FontSlot::Micro,
        Action::OpenExternal("ms-settings:bluetooth".into()),
    );
    let bts = st.bt_batteries.clone();
    if bts.is_empty() {
        let card = RectF::new(b.x, b.y + 36.0, b.w, 100.0);
        d.fill_rrect(card, 16.0, pal.bg_card);
        d.draw_text_center(
            "No Bluetooth battery devices reported via PnP right now",
            card,
            FontSlot::Caption,
            pal.ink_dim,
        );
        return;
    }
    let mut y = b.y + 36.0;
    for dev in bts.iter().take(5) {
        let cr = RectF::new(b.x, y, b.w, 42.0);
        d.fill_rrect(cr, 12.0, pal.bg_card);
        d.stroke_rrect(cr, 12.0, 1.0, pal.border);
        draw_glyph(d, Glyph::Bluetooth, cr.x + 20.0, cr.y + 21.0, 13.0, pal.blue);
        d.draw_text(&dev.name, RectF::new(cr.x + 36.0, cr.y + 11.0, 280.0, 20.0), FontSlot::BodySemi, pal.ink);
        let col = if dev.battery <= 20 { pal.red } else { pal.green };
        draw_seg_meter(d, RectF::new(cr.x + cr.w - 170.0, cr.y + 17.0, 110.0, 8.0), dev.battery as f32, 12, col, pal);
        d.draw_text_right(&format!("{}%", dev.battery), RectF::new(cr.x + cr.w - 52.0, cr.y + 11.0, 40.0, 20.0), FontSlot::BodySemi, col);
        y += 48.0;
    }
}

fn render_sub_settings(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let card = RectF::new(b.x, b.y, b.w, 298.0);
    d.fill_rrect(card, 16.0, pal.bg_card);
    d.stroke_rrect(card, 16.0, 1.0, pal.border);

    d.draw_text("Surface Material", RectF::new(card.x + 16.0, card.y + 12.0, 180.0, 16.0), FontSlot::BodySemi, pal.ink);
    let themes = [
        (SurfaceTheme::Obsidian, "Obsidian OLED"),
        (SurfaceTheme::Glass, "Liquid Glass"),
        (SurfaceTheme::Light, "Porcelain Light"),
    ];
    for (i, (t, lbl)) in themes.iter().enumerate() {
        let active = st.prefs.theme == *t;
        draw_btn(
            d,
            st,
            RectF::new(card.x + 16.0 + i as f32 * 136.0, card.y + 32.0, 128.0, 28.0),
            lbl,
            if active { pal.accent.with_alpha(0.26) } else { pal.bg_chip },
            pal.accent.with_alpha(0.38),
            if active { pal.ink } else { pal.ink_muted },
            10.0,
            FontSlot::Caption,
            Action::SetTheme(*t),
        );
    }

    d.draw_text("Idle Bar Shape", RectF::new(card.x + 16.0, card.y + 70.0, 180.0, 16.0), FontSlot::BodySemi, pal.ink);
    let styles = [
        (IdleStyle::SlimBar, "Slim Bar (6px)"),
        (IdleStyle::Notch, "MacBook Notch"),
        (IdleStyle::Island, "Floating Island"),
    ];
    for (i, (s, lbl)) in styles.iter().enumerate() {
        let active = st.prefs.idle_style == *s;
        draw_btn(
            d,
            st,
            RectF::new(card.x + 16.0 + i as f32 * 136.0, card.y + 90.0, 128.0, 28.0),
            lbl,
            if active { pal.accent.with_alpha(0.26) } else { pal.bg_chip },
            pal.accent.with_alpha(0.38),
            if active { pal.ink } else { pal.ink_muted },
            10.0,
            FontSlot::Caption,
            Action::SetIdleStyle(*s),
        );
    }

    d.draw_text("Bar Position (Avoids Browser Tabs)", RectF::new(card.x + 16.0, card.y + 128.0, 260.0, 16.0), FontSlot::BodySemi, pal.ink);
    let positions = [
        (BarPosition::Center, "Top-Center"),
        (BarPosition::Right, "Top-Right"),
        (BarPosition::Left, "Top-Left"),
    ];
    for (i, (p, lbl)) in positions.iter().enumerate() {
        let active = st.prefs.position == *p;
        draw_btn(
            d,
            st,
            RectF::new(card.x + 16.0 + i as f32 * 136.0, card.y + 148.0, 128.0, 28.0),
            lbl,
            if active { pal.accent.with_alpha(0.26) } else { pal.bg_chip },
            pal.accent.with_alpha(0.38),
            if active { pal.ink } else { pal.ink_muted },
            10.0,
            FontSlot::Caption,
            Action::SetPosition(*p),
        );
    }

    draw_btn(
        d,
        st,
        RectF::new(card.x + 16.0, card.y + 188.0, 112.0, 26.0),
        if st.prefs.hover_to_peek { "Hover: ON" } else { "Hover: OFF" },
        if st.prefs.hover_to_peek { pal.green.with_alpha(0.22) } else { pal.bg_chip },
        pal.bg_card_hover,
        if st.prefs.hover_to_peek { pal.green } else { pal.ink_muted },
        9.0,
        FontSlot::Micro,
        Action::ToggleHoverPeek,
    );

    draw_btn(
        d,
        st,
        RectF::new(card.x + 134.0, card.y + 188.0, 118.0, 26.0),
        if st.prefs.auto_retract_10s { "10s Tuck: ON" } else { "10s Tuck: OFF" },
        if st.prefs.auto_retract_10s { pal.accent.with_alpha(0.22) } else { pal.bg_chip },
        pal.bg_card_hover,
        if st.prefs.auto_retract_10s { pal.accent } else { pal.ink_muted },
        9.0,
        FontSlot::Micro,
        Action::ToggleAutoRetract,
    );

    draw_btn(
        d,
        st,
        RectF::new(card.x + 258.0, card.y + 188.0, 108.0, 26.0),
        if st.prefs.live_pulses { "Pulses: ON" } else { "Pulses: OFF" },
        if st.prefs.live_pulses { pal.purple.with_alpha(0.24) } else { pal.bg_chip },
        pal.bg_card_hover,
        if st.prefs.live_pulses { pal.purple } else { pal.ink_muted },
        9.0,
        FontSlot::Micro,
        Action::ToggleLivePulses,
    );

    draw_btn(
        d,
        st,
        RectF::new(card.x + 372.0, card.y + 188.0, 110.0, 26.0),
        if st.startup_enabled { "Startup: ON" } else { "Startup: OFF" },
        if st.startup_enabled { pal.green.with_alpha(0.24) } else { pal.bg_chip },
        pal.bg_card_hover,
        if st.startup_enabled { pal.green } else { pal.ink_muted },
        9.0,
        FontSlot::Micro,
        Action::ToggleStartup,
    );

    draw_btn(
        d,
        st,
        RectF::new(card.x + 488.0, card.y + 188.0, 98.0, 26.0),
        if st.prefs.auto_hide_fullscreen { "FS Hide: ON" } else { "FS Hide: OFF" },
        if st.prefs.auto_hide_fullscreen { pal.green.with_alpha(0.22) } else { pal.bg_chip },
        pal.bg_card_hover,
        if st.prefs.auto_hide_fullscreen { pal.green } else { pal.ink_muted },
        9.0,
        FontSlot::Micro,
        Action::ToggleAutoHideFs,
    );

    draw_btn(
        d,
        st,
        RectF::new(card.x + 16.0, card.y + 220.0, 186.0, 26.0),
        if st.prefs.hide_while_playing {
            "Hide While Playing: ON"
        } else {
            "Hide While Playing: OFF"
        },
        if st.prefs.hide_while_playing {
            pal.amber.with_alpha(0.24)
        } else {
            pal.bg_chip
        },
        pal.bg_card_hover,
        if st.prefs.hide_while_playing {
            pal.amber
        } else {
            pal.ink_muted
        },
        9.0,
        FontSlot::Micro,
        Action::ToggleHideWhilePlaying,
    );

    match st.update_state.clone() {
        crate::updater::UpdateState::Available(info) => {
            draw_btn(
                d,
                st,
                RectF::new(card.x + 210.0, card.y + 220.0, 168.0, 26.0),
                &format!("Download {}", info.tag),
                pal.green.with_alpha(0.28),
                pal.green.with_alpha(0.44),
                pal.green,
                9.0,
                FontSlot::Micro,
                Action::DownloadUpdate,
            );
            draw_btn(
                d,
                st,
                RectF::new(card.x + 384.0, card.y + 220.0, 86.0, 26.0),
                "Recheck",
                pal.bg_chip,
                pal.bg_card_hover,
                pal.ink_muted,
                9.0,
                FontSlot::Micro,
                Action::CheckForUpdates,
            );
        }
        crate::updater::UpdateState::Checking => {
            let chip = RectF::new(card.x + 210.0, card.y + 220.0, 148.0, 26.0);
            d.fill_rrect(chip, 9.0, pal.bg_chip);
            d.draw_text_center("Checking GitHub...", chip, FontSlot::Micro, pal.accent);
        }
        crate::updater::UpdateState::UpToDate => {
            draw_btn(
                d,
                st,
                RectF::new(card.x + 210.0, card.y + 220.0, 178.0, 26.0),
                "Up to date ✓  •  Check",
                pal.green.with_alpha(0.18),
                pal.bg_card_hover,
                pal.green,
                9.0,
                FontSlot::Micro,
                Action::CheckForUpdates,
            );
        }
        crate::updater::UpdateState::Idle | crate::updater::UpdateState::Error(_) => {
            draw_btn(
                d,
                st,
                RectF::new(card.x + 210.0, card.y + 220.0, 152.0, 26.0),
                "Check for Updates",
                pal.blue.with_alpha(0.22),
                pal.blue.with_alpha(0.36),
                pal.blue,
                9.0,
                FontSlot::Micro,
                Action::CheckForUpdates,
            );
        }
    }

    d.draw_text(
        &format!(
            "Kuro Native v{}  •  Direct2D  •  RAM: {:.1} MB  •  Hotkey: Ctrl+Alt+Space",
            crate::updater::CURRENT_VERSION,
            st.self_ram_mb
        ),
        RectF::new(card.x + 16.0, card.y + 260.0, card.w - 130.0, 22.0),
        FontSlot::Micro,
        pal.green,
    );

    draw_btn(
        d,
        st,
        RectF::new(card.x + card.w - 108.0, card.y + 256.0, 92.0, 28.0),
        "Quit Kuro",
        pal.red.with_alpha(0.22),
        pal.red.with_alpha(0.38),
        pal.red,
        10.0,
        FontSlot::Caption,
        Action::QuitApp,
    );
}

pub fn slider_kind_for(action: &Action) -> Option<SliderKind> {
    match action {
        Action::SetVolume(_) => Some(SliderKind::MasterVolume),
        Action::SetBrightness(_) => Some(SliderKind::Brightness),
        Action::MediaSeek(_) => Some(SliderKind::MediaSeek),
        Action::SetAppVolume { pid, .. } => Some(SliderKind::AppVolume(*pid)),
        _ => None,
    }
}
