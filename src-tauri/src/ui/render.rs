use super::d2d::{D2dRenderer, FontSlot};
use super::glyphs::{
    draw_album_aura, draw_arc_gauge, draw_battery_icon, draw_glyph, draw_radar_pulse,
    draw_ring_gauge, draw_seg_meter, draw_spectrum_bars, Glyph,
};
use super::{
    clip_smart_transform, eval_quick_calc, extract_otp, extract_url, relative_age, Action,
    BarPosition, ClipFilter, FocusInput, HealthMode, HitRegion, HomeSegment, IdleStyle,
    MotionSpeed, MotionStyle, Palette, RectF, Rgba, ShellMode, SliderKind, SubView, SurfaceTheme,
    Tab, UiState,
};
use crate::clipboard::ClipItem;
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

fn push_hit_rad(st: &mut UiState, rect: RectF, rad: f32, action: Action) {
    st.hit_regions.push(HitRegion {
        rect,
        action,
        is_slider: false,
        slider_track: None,
        clip_rad: rad,
    });
}

fn push_hit(st: &mut UiState, rect: RectF, action: Action) {
    push_hit_rad(st, rect, (rect.h * 0.5).min(14.0), action);
}

fn push_slider(st: &mut UiState, rect: RectF, track: RectF, action: Action) {
    st.hit_regions.push(HitRegion {
        rect,
        action,
        is_slider: true,
        slider_track: Some(track),
        clip_rad: track.h * 0.5,
    });
}

fn is_hovered(st: &UiState, r: RectF) -> bool {
    r.contains(st.hover_x, st.hover_y)
}

fn apply_press(st: &UiState, r: RectF) -> RectF {
    if st.pressed_rect == Some(r) {
        r.inset(1.0, 1.0)
    } else {
        r
    }
}

fn draw_surface(
    d: &D2dRenderer,
    st: &UiState,
    r: RectF,
    rad: f32,
    role_id: f32,
    is_capsule: bool,
    blur_px: f32,
    accent: Rgba,
    accent_str: f32,
    pal: &Palette,
    draw_shadow: bool,
) {
    if pal.is_glass {
        d.draw_liquid_glass_shell(
            r,
            rad,
            role_id,
            pal.is_light,
            is_capsule,
            blur_px,
            st.prefs.glass_tint,
            pal.glass_top,
            pal.glass_bot,
            accent,
            accent_str,
            (st.hover_x, st.hover_y),
            draw_shadow,
        );
    } else {
        d.draw_smoked_glass_shell(
            r,
            rad,
            st.prefs.glass_tint,
            pal.glass_top,
            pal.glass_bot,
            draw_shadow,
        );
        if accent_str > 0.01 {
            d.fill_rrect_gradient(
                RectF::new(r.x, r.y, r.w, (r.h * 0.45).min(130.0)),
                rad,
                accent.with_alpha(0.12 * accent_str),
                Rgba::new(0.0, 0.0, 0.0, 0.0),
                false,
            );
        }
        d.stroke_rrect(r, rad, 1.0, pal.border);
    }
}

fn draw_pill_btn(
    d: &D2dRenderer,
    st: &mut UiState,
    r: RectF,
    label: &str,
    bg: Rgba,
    bg_hover: Rgba,
    fg: Rgba,
    slot: FontSlot,
    action: Action,
) {
    let hov = is_hovered(st, r);
    let dr = apply_press(st, r);
    let rad = dr.h * 0.5;
    d.fill_rrect(dr, rad, if hov { bg_hover } else { bg });
    d.draw_text_center(label, dr, slot, fg);
    push_hit_rad(st, r, r.h * 0.5, action);
}

fn draw_icon_circle(
    d: &D2dRenderer,
    st: &mut UiState,
    r: RectF,
    g: Glyph,
    size: f32,
    active: bool,
    pal: &Palette,
    action: Action,
) {
    let hov = is_hovered(st, r);
    let dr = apply_press(st, r);
    let rad = dr.h * 0.5;
    if active {
        d.fill_rrect(dr, rad, pal.accent);
    } else if hov {
        d.fill_rrect(dr, rad, pal.bg_card_hover);
    }
    draw_glyph(
        d,
        g,
        dr.x + dr.w * 0.5,
        dr.y + dr.h * 0.5,
        size,
        if active {
            pal.on_accent
        } else if hov {
            pal.ink
        } else {
            pal.ink_muted
        },
    );
    push_hit_rad(st, r, r.h * 0.5, action);
}

fn draw_segmented<T: Copy + PartialEq>(
    d: &D2dRenderer,
    st: &mut UiState,
    r: RectF,
    items: &[(T, &str)],
    current: T,
    pal: &Palette,
    make_action: impl Fn(T) -> Action,
) {
    let rad = r.h * 0.5;
    d.fill_rrect(r, rad, pal.well);
    let pad = 3.0;
    let n = items.len().max(1) as f32;
    let iw = (r.w - pad * 2.0) / n;
    for (i, &(val, lbl)) in items.iter().enumerate() {
        let ir = RectF::new(r.x + pad + i as f32 * iw, r.y + pad, iw, r.h - pad * 2.0);
        let active = val == current;
        let hov = is_hovered(st, ir);
        if active {
            d.fill_rrect(ir, ir.h * 0.5, pal.raised);
        } else if hov {
            d.fill_rrect(ir, ir.h * 0.5, pal.glow);
        }
        d.draw_text_center(
            lbl,
            ir,
            FontSlot::Caption,
            if active { pal.ink } else { pal.ink_muted },
        );
        push_hit_rad(st, ir, ir.h * 0.5, make_action(val));
    }
}

/// Smooth-signature thick full-pill slider (`34px` capsule with filled accent bar + inline icon).
fn draw_pill_slider(
    d: &D2dRenderer,
    st: &mut UiState,
    r: RectF,
    pct: f32,
    icon: Glyph,
    col: Rgba,
    pal: &Palette,
    action: Action,
) {
    let p = (pct / 100.0).clamp(0.0, 1.0);
    let rad = r.h * 0.5;
    let hov = is_hovered(st, r);
    d.fill_rrect(r, rad, if hov { pal.bg_card_hover } else { pal.track });

    let min_fill = r.h;
    let fw = min_fill + (r.w - min_fill) * p;
    let fill_col = if hov { col.mix(Rgba::WHITE, 0.08) } else { col };
    d.fill_rrect(RectF::new(r.x, r.y, fw, r.h), rad, fill_col);

    // Subtle specular sheen along top edge of filled bar
    d.fill_rrect(
        RectF::new(r.x + 8.0, r.y + 1.5, (fw - 16.0).max(0.0), 2.0),
        1.0,
        Rgba::new(1.0, 1.0, 1.0, if pal.is_light { 0.35 } else { 0.22 }),
    );

    draw_glyph(
        d,
        icon,
        r.x + r.h * 0.52,
        r.y + r.h * 0.5,
        14.0,
        pal.on_accent,
    );

    let pct_str = format!("{:.0}%", pct.round());
    let right_covered = fw > r.w - 44.0;
    d.draw_text_right(
        &pct_str,
        RectF::new(r.x + r.w - 52.0, r.y, 40.0, r.h),
        FontSlot::Micro,
        if right_covered { pal.on_accent } else { pal.ink_muted },
    );

    let track = RectF::new(r.x + r.h * 0.5, r.y, (r.w - r.h).max(1.0), r.h);
    push_slider(st, r, track, action);
}

/// Clean Smooth media progress scrubber (`4px` slim rail + glowing handle dot).
fn draw_media_scrubber(
    d: &D2dRenderer,
    st: &mut UiState,
    track: RectF,
    pct: f32,
    col: Rgba,
    pal: &Palette,
    action: Action,
) {
    let hit = RectF::new(track.x - 6.0, track.y - 9.0, track.w + 12.0, track.h + 18.0);
    let hov = is_hovered(st, hit);
    let p = (pct / 100.0).clamp(0.0, 1.0);
    let th = if hov { 5.0 } else { 4.0 };
    let ty = track.y + (track.h - th) * 0.5;
    let tr = RectF::new(track.x, ty, track.w, th);
    let rad = th * 0.5;

    d.fill_rrect(tr, rad, pal.track);
    let fw = (tr.w * p).max(0.0);
    if fw > 1.0 {
        d.fill_rrect(RectF::new(tr.x, tr.y, fw, tr.h), rad, col);
    }
    let kx = tr.x + fw;
    let ky = tr.y + tr.h * 0.5;
    let kr = if hov { 6.5 } else { 5.0 };
    d.fill_circle(kx, ky, kr + 3.0, col.with_alpha(0.26));
    d.fill_circle(kx, ky, kr, col.mix(Rgba::WHITE, 0.35));
    push_slider(st, hit, tr, action);
}

fn draw_toggle_row(
    d: &D2dRenderer,
    st: &mut UiState,
    r: RectF,
    label: &str,
    on: bool,
    pal: &Palette,
    action: Action,
) {
    let hov = is_hovered(st, r);
    if hov {
        d.fill_rrect(r, 12.0, pal.bg_card_hover);
    } else {
        d.fill_rrect(r, 12.0, pal.bg_card);
    }
    d.draw_text(
        label,
        RectF::new(r.x + 12.0, r.y, r.w - 58.0, r.h),
        FontSlot::Caption,
        pal.ink,
    );
    let sw = RectF::new(r.x + r.w - 44.0, r.y + (r.h - 20.0) * 0.5, 34.0, 20.0);
    d.fill_rrect(sw, 10.0, if on { pal.accent } else { pal.track });
    let kx = if on { sw.x + sw.w - 18.0 } else { sw.x + 2.0 };
    d.fill_rrect(RectF::new(kx, sw.y + 2.0, 16.0, 16.0), 8.0, Rgba::new(1.0, 1.0, 1.0, 0.98));
    push_hit_rad(st, r, 12.0, action);
}

fn draw_hairline(d: &D2dRenderer, x0: f32, y0: f32, x1: f32, y1: f32, pal: &Palette) {
    d.draw_line(x0, y0, x1, y1, 0.8, pal.border);
}

fn draw_keycap(d: &D2dRenderer, x: f32, y: f32, key: &str, desc: &str, pal: &Palette) -> f32 {
    let kw = (key.len() as f32 * 6.3 + 14.0).max(26.0);
    let kr = RectF::new(x, y, kw, 20.0);
    d.fill_rrect(kr, 6.0, pal.bg_chip);
    d.stroke_rrect(kr, 6.0, 0.7, pal.border);
    d.draw_text_center(key, kr, FontSlot::Micro, pal.ink_muted);
    let dw = desc.len() as f32 * 6.0 + 8.0;
    d.draw_text(desc, RectF::new(x + kw + 6.0, y, dw, 20.0), FontSlot::Micro, pal.ink_dim);
    x + kw + 6.0 + dw + 10.0
}

fn draw_back_pill(d: &D2dRenderer, st: &mut UiState, r: RectF, label: &str, pal: &Palette, action: Action) {
    let hov = is_hovered(st, r);
    let dr = apply_press(st, r);
    d.fill_rrect(dr, dr.h * 0.5, if hov { pal.bg_card_hover } else { pal.bg_chip });
    draw_glyph(d, Glyph::ChevronLeft, dr.x + 15.0, dr.y + dr.h * 0.5, 11.5, pal.ink_muted);
    d.draw_text(label, RectF::new(dr.x + 25.0, dr.y, dr.w - 30.0, dr.h), FontSlot::Caption, pal.ink);
    push_hit_rad(st, r, r.h * 0.5, action);
}

pub fn render_frame(d: &mut D2dRenderer, st: &mut UiState) {
    st.hit_regions.clear();
    d.begin_frame();

    if st.fullscreen_hidden && st.prefs.auto_hide_fullscreen && st.mode == ShellMode::Dormant {
        d.end_frame();
        return;
    }

    let pal = st.palette();
    let pill = st.pill_rect();
    let rad = st.r_spring.value;
    let now = Instant::now();

    if st.mode == ShellMode::Panel {
        render_panel(d, st, pill, &pal);
    } else {
        let tucked = st.is_tucked();
        let flush_top = pill.y <= 1.0 && st.prefs.idle_style != IdleStyle::Island;
        let shell_rect = if flush_top && !tucked {
            RectF::new(pill.x, -rad.min(14.0), pill.w, pill.h + rad.min(14.0))
        } else {
            pill
        };
        let draw_shadow = st.mode != ShellMode::Dormant
            || st.prefs.idle_style != IdleStyle::SlimBar
            || st.has_live_activity();

        if !pal.is_glass
            && flush_top
            && !tucked
            && (st.prefs.idle_style == IdleStyle::Notch || st.mode != ShellMode::Dormant)
        {
            d.draw_notch_ears(pill, 10.0, pal.bg);
        }

        let media_accent = if st.media.is_playing {
            Rgba::from_rgb(
                st.media.accent_rgb[0].max(60),
                st.media.accent_rgb[1].max(60),
                st.media.accent_rgb[2].max(60),
                1.0,
            )
        } else {
            pal.accent
        };

        draw_surface(
            d,
            st,
            shell_rect,
            rad,
            1.0,
            st.mode == ShellMode::Dormant && !st.screenshot_expanded,
            if st.mode == ShellMode::Peek || st.screenshot_expanded { 14.0 } else { 9.0 },
            media_accent,
            if st.media.is_playing && st.mode != ShellMode::Dormant { 0.40 } else { 0.0 },
            &pal,
            draw_shadow,
        );

        let alert_rim = st.pulse_banner.as_ref().and_then(|(p, t)| {
            if *t > now {
                Some(match p.severity {
                    PulseSeverity::Critical => pal.red,
                    PulseSeverity::Warn => pal.amber,
                    PulseSeverity::Good => pal.green,
                    PulseSeverity::Info => pal.accent,
                })
            } else {
                None
            }
        });
        if let Some(rc) = alert_rim {
            d.stroke_rrect(shell_rect, rad, 1.2, rc.with_alpha(0.75));
        } else if st.lan_drop.running {
            d.stroke_rrect(shell_rect, rad, 1.1, pal.green.with_alpha(0.60));
        } else if st.timer_remaining_secs().is_some() {
            d.stroke_rrect(shell_rect, rad, 1.1, pal.amber.with_alpha(0.65));
        }

        d.push_clip(pill);
        match st.mode {
            ShellMode::Dormant => render_dormant(d, st, pill, &pal),
            ShellMode::Peek => render_peek(d, st, pill, &pal),
            ShellMode::Panel => {}
        }
        d.pop_clip();
    }

    // Cursor-origin click light blooms (Smooth signature interaction!)
    for rp in &st.ripples {
        d.draw_click_ripple(rp, now);
    }

    // Floating feedback pill
    if st.mode == ShellMode::Panel {
        if let Some((msg, until)) = &st.feedback_msg {
            if *until > now {
                let fw = (msg.len() as f32 * 6.8 + 30.0).clamp(116.0, 340.0);
                let fr = RectF::new(pill.x + (pill.w - fw) * 0.5, pill.y + pill.h - 44.0, fw, 30.0);
                d.fill_rrect(fr, 15.0, pal.accent);
                d.draw_text_center(msg, fr, FontSlot::Caption, pal.on_accent);
            }
        }
    }

    d.end_frame();
}

fn render_dormant(d: &mut D2dRenderer, st: &mut UiState, r: RectF, pal: &Palette) {
    let now = Instant::now();

    // 0. Smooth-style Screenshot in Pill (with Hover-to-Expand Preview Card!)
    if let Some(shot) = st.screenshot_pill.clone() {
        if shot.until > now {
            if st.screenshot_expanded && r.h > 140.0 {
                let img_r = RectF::new(r.x + 12.0, r.y + 12.0, r.w - 24.0, r.h - 68.0);
                d.fill_rrect(img_r, 14.0, Rgba::new(0.0, 0.0, 0.0, 0.30));
                d.draw_image_file(&shot.path, img_r, 14.0, true);
                let fy = r.y + r.h - 46.0;
                d.draw_text("Screenshot", RectF::new(r.x + 16.0, fy, 130.0, 18.0), FontSlot::BodySemi, pal.ink);
                d.draw_text(
                    &format!("{} × {}", shot.width, shot.height),
                    RectF::new(r.x + 16.0, fy + 18.0, 130.0, 16.0),
                    FontSlot::Micro,
                    pal.ink_muted,
                );
                let bx = r.x + r.w - 148.0;
                draw_icon_circle(d, st, RectF::new(bx, fy + 2.0, 30.0, 30.0), Glyph::Copy, 13.5, false, pal, Action::CopyImageFile(shot.path.clone()));
                draw_icon_circle(d, st, RectF::new(bx + 36.0, fy + 2.0, 30.0, 30.0), Glyph::Drop, 13.5, false, pal, Action::ShareFileDrop(shot.path.clone()));
                draw_icon_circle(d, st, RectF::new(bx + 72.0, fy + 2.0, 30.0, 30.0), Glyph::Folder, 13.5, false, pal, Action::RevealInExplorer(shot.path.clone()));
                draw_icon_circle(d, st, RectF::new(bx + 108.0, fy + 2.0, 30.0, 30.0), Glyph::Close, 12.0, false, pal, Action::DismissScreenshot);
            } else {
                let th = RectF::new(r.x + 8.0, r.y + 7.0, 48.0, 36.0);
                d.fill_rrect(th, 10.0, pal.bg_card);
                d.draw_image_file(&shot.path, th, 10.0, false);
                d.draw_text("Screenshot", RectF::new(r.x + 66.0, r.y + 7.0, 160.0, 18.0), FontSlot::BodySemi, pal.ink);
                d.draw_text("Hover to preview", RectF::new(r.x + 66.0, r.y + 25.0, 160.0, 16.0), FontSlot::Micro, pal.ink_muted);
                draw_icon_circle(d, st, RectF::new(r.x + r.w - 30.0, r.y + 14.0, 22.0, 22.0), Glyph::Close, 10.0, false, pal, Action::DismissScreenshot);
                push_hit(st, r, Action::CopyImageFile(shot.path));
            }
            return;
        }
    }

    // 1. Live Notification / OTP Banner
    if let Some((item, until)) = st.toast_banner.clone() {
        if until > now {
            let full = format!("{} {}", item.title, item.body);
            let otp = extract_otp(&full);
            let url = extract_url(&full);
            let icon_well = RectF::new(r.x + 11.0, r.y + (r.h - 32.0) * 0.5, 32.0, 32.0);
            d.fill_rrect(icon_well, 16.0, pal.accent.with_alpha(0.22));
            draw_glyph(
                d,
                if otp.is_some() { Glyph::Key } else { Glyph::Bell },
                icon_well.x + 16.0,
                icon_well.y + 16.0,
                14.5,
                pal.accent,
            );
            let tx = icon_well.x + 42.0;
            let right_pad = if otp.is_some() { 116.0 } else if url.is_some() { 86.0 } else { 36.0 };
            let tw = (r.w - (tx - r.x) - right_pad).max(60.0);
            d.draw_text(
                &format!("{} · {}", item.app, item.title),
                RectF::new(tx, r.y + 9.0, tw, 18.0),
                FontSlot::BodySemi,
                pal.ink,
            );
            d.draw_text(&item.body, RectF::new(tx, r.y + 28.0, tw, 16.0), FontSlot::Micro, pal.ink_muted);
            if let Some(code) = otp {
                draw_pill_btn(
                    d,
                    st,
                    RectF::new(r.x + r.w - 118.0, r.y + (r.h - 28.0) * 0.5, 86.0, 28.0),
                    &format!("Copy {}", code),
                    pal.accent,
                    pal.accent.mix(Rgba::WHITE, 0.12),
                    pal.on_accent,
                    FontSlot::Micro,
                    Action::CopyText(code),
                );
            } else if let Some(u) = url {
                draw_pill_btn(
                    d,
                    st,
                    RectF::new(r.x + r.w - 86.0, r.y + (r.h - 26.0) * 0.5, 54.0, 26.0),
                    "Open",
                    pal.accent,
                    pal.accent.mix(Rgba::WHITE, 0.12),
                    pal.on_accent,
                    FontSlot::Micro,
                    Action::OpenExternal(u),
                );
            }
            draw_icon_circle(d, st, RectF::new(r.x + r.w - 28.0, r.y + (r.h - 22.0) * 0.5, 22.0, 22.0), Glyph::Close, 10.0, false, pal, Action::DismissNotif(item.id.clone()));
            push_hit(st, r, Action::OpenToastNotif(item.id));
            return;
        }
    }

    // 2. Living Pulse Alert
    if let Some((p, until)) = st.pulse_banner.clone() {
        if until > now {
            let col = match p.severity {
                PulseSeverity::Critical => pal.red,
                PulseSeverity::Warn => pal.amber,
                PulseSeverity::Good => pal.green,
                PulseSeverity::Info => pal.accent,
            };
            let bw = (p.badge.len() as f32 * 6.8 + 16.0).clamp(46.0, 74.0);
            let br = RectF::new(r.x + 12.0, r.y + (r.h - 24.0) * 0.5, bw, 24.0);
            d.fill_rrect(br, 12.0, col.with_alpha(0.20));
            d.draw_text_center(&p.badge, br, FontSlot::Micro, col);

            let act_w = if p.action_label.is_some() { 70.0 } else { 0.0 };
            let tx = br.x + br.w + 10.0;
            let tw = (r.x + r.w - 30.0 - act_w - tx).max(60.0);
            d.draw_text(&p.title, RectF::new(tx, r.y + 7.0, tw, 18.0), FontSlot::BodySemi, pal.ink);
            d.draw_text(&p.detail, RectF::new(tx, r.y + 25.0, tw, 16.0), FontSlot::Micro, pal.ink_muted);

            if let (Some(lbl), Some(act)) = (p.action_label.clone(), p.action.clone()) {
                draw_pill_btn(
                    d,
                    st,
                    RectF::new(r.x + r.w - 94.0, r.y + (r.h - 26.0) * 0.5, 62.0, 26.0),
                    &lbl,
                    col.with_alpha(0.22),
                    col.with_alpha(0.38),
                    col,
                    FontSlot::Micro,
                    Action::RunPulseAction(act),
                );
            }
            draw_icon_circle(d, st, RectF::new(r.x + r.w - 28.0, r.y + (r.h - 22.0) * 0.5, 22.0, 22.0), Glyph::Close, 9.5, false, pal, Action::DismissPulse);
            if let Some(act) = p.action {
                push_hit(st, r, Action::RunPulseAction(act));
            } else {
                push_hit(st, r, Action::ExpandPanel);
            }
            return;
        }
    }

    // 3. Music Toast
    if st.music_toast.map(|t| t > now).unwrap_or(false) && st.media.is_playing {
        let art_r = RectF::new(r.x + 10.0, r.y + (r.h - 30.0) * 0.5, 30.0, 30.0);
        let thumb = st.media.thumbnail_b64.clone();
        d.draw_album_art(thumb.as_deref(), art_r, 9.0, pal.accent);
        draw_spectrum_bars(d, RectF::new(r.x + r.w - 48.0, r.y + (r.h - 16.0) * 0.5, 36.0, 16.0), &st.spectrum, pal.accent, true);
        let tx = art_r.x + art_r.w + 10.0;
        let tw = (r.x + r.w - 58.0 - tx).max(60.0);
        d.draw_text(&st.media.title, RectF::new(tx, r.y + 6.0, tw, 18.0), FontSlot::BodySemi, pal.ink);
        let sub = if st.media.artist.is_empty() { &st.media.app_label } else { &st.media.artist };
        d.draw_text(sub, RectF::new(tx, r.y + 24.0, tw, 15.0), FontSlot::Micro, pal.ink_muted);
        push_hit(st, r, Action::ExpandPanel);
        return;
    }

    // 4. Clipboard Capture Pill
    if let Some((ev, until)) = st.clip_toast.clone() {
        if until > now {
            let mut tx = r.x + 14.0;
            if let Some(img_p) = &ev.image_path {
                let th = RectF::new(r.x + 8.0, r.y + 6.0, 32.0, 30.0);
                d.draw_image_file(img_p, th, 8.0, false);
                tx = r.x + 48.0;
            } else if let Some(hex) = &ev.color_hex {
                if let Some(col) = parse_hex_color(hex) {
                    d.fill_rrect(RectF::new(r.x + 11.0, r.y + 9.0, 24.0, 24.0), 7.0, col);
                    tx = r.x + 44.0;
                }
            } else {
                draw_glyph(d, Glyph::Clipboard, r.x + 22.0, r.y + r.h * 0.5, 13.5, pal.accent);
                tx = r.x + 38.0;
            }
            d.draw_text(&ev.badge, RectF::new(tx, r.y + 5.0, r.w - (tx - r.x) - 14.0, 16.0), FontSlot::BodySemi, pal.ink);
            d.draw_text(&ev.preview, RectF::new(tx, r.y + 21.0, r.w - (tx - r.x) - 14.0, 15.0), FontSlot::Micro, pal.ink_muted);
            push_hit(st, r, Action::SelectTab(Tab::Clipboard));
            return;
        }
    }

    // 5. Volume / Brightness HUD Pill (Smooth-style filled capsule)
    if st.hud_until.map(|t| t > now).unwrap_or(false) {
        let is_bright = st.hud_label.starts_with("Bright");
        let icon = if is_bright {
            Glyph::Sun
        } else if st.hud_value == 0 {
            Glyph::SpeakerMute
        } else {
            Glyph::Speaker
        };
        let col = if is_bright { pal.amber } else { pal.accent };
        draw_glyph(d, icon, r.x + 22.0, r.y + r.h * 0.5, 14.0, col);
        let tr = RectF::new(r.x + 42.0, r.y + (r.h - 10.0) * 0.5, r.w - 92.0, 10.0);
        d.fill_rrect(tr, 5.0, pal.track);
        let fw = (tr.w * (st.hud_value as f32 / 100.0)).max(if st.hud_value > 0 { 10.0 } else { 0.0 });
        if fw > 0.5 {
            d.fill_rrect(RectF::new(tr.x, tr.y, fw, tr.h), 5.0, col);
        }
        d.draw_text_right(
            &format!("{}%", st.hud_value),
            RectF::new(r.x + r.w - 46.0, r.y, 34.0, r.h),
            FontSlot::Micro,
            pal.ink,
        );
        return;
    }

    // 6. Tucked Slim Hairline
    if r.h <= 10.0 {
        let glow = match st.ambient_mood {
            AmbientMood::Critical => pal.red,
            AmbientMood::Warn => pal.amber,
            AmbientMood::Good => pal.green,
            _ => if st.lan_drop.running { pal.green } else { pal.accent },
        };
        let p = 0.5 + 0.5 * st.breath_phase.sin();
        let lw = r.w * (0.34 + 0.16 * p);
        let lx = r.x + (r.w - lw) * 0.5;
        d.fill_rrect(RectF::new(lx, r.y + 1.5, lw, (r.h - 3.0).max(2.5)), 2.0, glow.with_alpha(0.55 + 0.35 * p));
        push_hit(st, r, Action::ExpandPanel);
        return;
    }

    // 7. Compact Now Playing Capsule
    if st.media.is_playing && !st.prefs.hide_while_playing {
        let art_r = RectF::new(r.x + 7.0, r.y + (r.h - 22.0) * 0.5, 22.0, 22.0);
        let thumb = st.media.thumbnail_b64.clone();
        d.draw_album_art(thumb.as_deref(), art_r, 7.0, pal.accent);
        draw_spectrum_bars(d, RectF::new(r.x + r.w - 44.0, r.y + (r.h - 14.0) * 0.5, 34.0, 14.0), &st.spectrum, pal.accent, true);
        d.draw_text(&st.media.title, RectF::new(art_r.x + 30.0, r.y, r.w - 88.0, r.h), FontSlot::Caption, pal.ink);
        push_hit(st, r, Action::ExpandPanel);
        return;
    }

    // 8. Timer Capsule
    if let Some(rem) = st.timer_remaining_secs() {
        draw_glyph(d, Glyph::Clock, r.x + 18.0, r.y + r.h * 0.5, 13.0, pal.amber);
        d.draw_text("Focus", RectF::new(r.x + 34.0, r.y, 70.0, r.h), FontSlot::Caption, pal.ink_muted);
        d.draw_text_right(&fmt_mmss(rem as f64), RectF::new(r.x + r.w - 76.0, r.y, 62.0, r.h), FontSlot::MonoBody, pal.amber);
        push_hit(st, r, Action::ExpandPanel);
        return;
    }

    // 9. Idle Clean Capsule
    if st.lan_drop.running {
        draw_radar_pulse(d, r.x + 18.0, r.y + r.h * 0.5, 6.0, st.breath_phase, pal.green);
    } else if st.privacy.cam_active || st.privacy.mic_active {
        d.fill_circle(r.x + 18.0, r.y + r.h * 0.5, 3.8, if st.privacy.cam_active { pal.green } else { pal.amber });
    }
    d.draw_text_center(&st.clock_time, r, FontSlot::Caption, pal.ink);
    push_hit(st, r, Action::ExpandPanel);
}

fn render_peek(d: &mut D2dRenderer, st: &mut UiState, r: RectF, pal: &Palette) {
    d.draw_text(&st.clock_time, RectF::new(r.x + 18.0, r.y + 10.0, 82.0, 18.0), FontSlot::Caption, pal.ink_muted);
    if st.lan_drop.running {
        draw_pill_btn(
            d,
            st,
            RectF::new(r.x + 98.0, r.y + 9.0, 74.0, 20.0),
            "Drop Live",
            pal.green.with_alpha(0.20),
            pal.green.with_alpha(0.34),
            pal.green,
            FontSlot::Micro,
            Action::SelectTab(Tab::Drop),
        );
    } else if let Some(rem) = st.timer_remaining_secs() {
        d.draw_text(&fmt_mmss(rem as f64), RectF::new(r.x + 98.0, r.y + 10.0, 62.0, 18.0), FontSlot::MonoSmall, pal.amber);
    }
    if st.battery.has_battery {
        draw_battery_icon(d, r.x + r.w - 118.0, r.y + 14.0, st.battery.percent, st.battery.charging, pal);
        d.draw_text(&format!("{}%", st.battery.percent), RectF::new(r.x + r.w - 92.0, r.y + 10.0, 34.0, 18.0), FontSlot::Micro, pal.ink_muted);
    }
    draw_icon_circle(d, st, RectF::new(r.x + r.w - 62.0, r.y + 7.0, 24.0, 24.0), Glyph::Sliders, 12.0, false, pal, Action::ToggleSubView(SubView::Quick));
    draw_icon_circle(d, st, RectF::new(r.x + r.w - 34.0, r.y + 7.0, 24.0, 24.0), Glyph::Layers, 12.0, false, pal, Action::ExpandPanel);

    let art_r = RectF::new(r.x + 18.0, r.y + 38.0, 56.0, 56.0);
    if st.media.is_playing {
        draw_album_aura(d, art_r, 14.0, st.breath_phase, pal.accent);
    }
    let thumb = st.media.thumbnail_b64.clone();
    d.draw_album_art(thumb.as_deref(), art_r, 14.0, pal.accent);
    if !st.media.active {
        draw_glyph(d, Glyph::Sparkle, art_r.x + 28.0, art_r.y + 28.0, 20.0, Rgba::new(1.0, 1.0, 1.0, 0.92));
    }

    let title = if st.media.active { st.media.title.as_str() } else { st.clock_date.as_str() };
    let sub = if st.media.active {
        if st.media.artist.is_empty() { st.media.app_label.as_str() } else { st.media.artist.as_str() }
    } else {
        "Click to open Kuro"
    };
    d.draw_text(title, RectF::new(r.x + 86.0, r.y + 40.0, 198.0, 20.0), FontSlot::BodySemi, pal.ink);
    d.draw_text(sub, RectF::new(r.x + 86.0, r.y + 60.0, 198.0, 16.0), FontSlot::Caption, pal.ink_muted);

    let ratio = if st.media.duration_secs > 1.0 {
        (st.media.position_secs / st.media.duration_secs).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    draw_media_scrubber(d, st, RectF::new(r.x + 86.0, r.y + 84.0, 196.0, 4.0), ratio * 100.0, pal.accent, pal, Action::MediaSeek(0.0));

    let by = r.y + 50.0;
    draw_icon_circle(d, st, RectF::new(r.x + 296.0, by, 30.0, 30.0), Glyph::Prev, 13.0, false, pal, Action::MediaCmd("prev"));
    let play_r = RectF::new(r.x + 332.0, by - 3.0, 36.0, 36.0);
    let pdr = apply_press(st, play_r);
    d.fill_rrect(pdr, 18.0, pal.ink);
    draw_glyph(
        d,
        if st.media.is_playing { Glyph::Pause } else { Glyph::Play },
        pdr.x + pdr.w * 0.5,
        pdr.y + pdr.h * 0.5,
        15.0,
        if pal.is_light { Rgba::WHITE } else { Rgba::rgb_hex(0x101014) },
    );
    push_hit_rad(st, play_r, 18.0, Action::MediaCmd("play_pause"));
    draw_icon_circle(d, st, RectF::new(r.x + 374.0, by, 30.0, 30.0), Glyph::Next, 13.0, false, pal, Action::MediaCmd("next"));

    push_hit(st, r, Action::ExpandPanel);
}

fn render_panel(d: &mut D2dRenderer, st: &mut UiState, bounds: RectF, pal: &Palette) {
    let media_accent = if st.media.is_playing {
        Rgba::from_rgb(
            st.media.accent_rgb[0].max(60),
            st.media.accent_rgb[1].max(60),
            st.media.accent_rgb[2].max(60),
            1.0,
        )
    } else {
        pal.accent
    };

    draw_surface(
        d,
        st,
        bounds,
        26.0,
        2.0,
        false,
        16.0,
        media_accent,
        if st.tab == Tab::Home && st.sub == SubView::None && st.media.is_playing { 0.22 } else { 0.0 },
        pal,
        true,
    );

    // Focused Smooth popovers (Quick Settings, Search, Audio/Wi-Fi/BT, Settings) use their own minimal chrome!
    if st.sub != SubView::None {
        st.top_menu_rect = RectF::new(0.0, 0.0, 0.0, 0.0);
        let body = RectF::new(bounds.x + 18.0, bounds.y + 16.0, bounds.w - 36.0, bounds.h - 32.0);
        d.push_clip(bounds);
        match st.sub {
            SubView::Quick => render_sub_quick(d, st, body, pal),
            SubView::Search => render_sub_search(d, st, body, pal),
            SubView::Volume => render_sub_volume(d, st, body, pal),
            SubView::Wifi => render_sub_wifi(d, st, body, pal),
            SubView::Bluetooth => render_sub_bt(d, st, body, pal),
            SubView::Settings => render_sub_settings(d, st, body, pal),
            SubView::None => {}
        }
        d.pop_clip();
        return;
    }

    // Single-row sleek Smooth navigation header (reclaims 40px of airy space!)
    let pad_x = 20.0;
    let ny = bounds.y + 14.0;
    st.top_menu_rect = RectF::new(bounds.x, bounds.y, bounds.w, 56.0);

    let util_w = 104.0;
    let rail_r = RectF::new(bounds.x + pad_x, ny, bounds.w - pad_x * 2.0 - util_w - 10.0, 34.0);
    d.fill_rrect(rail_r, rail_r.h * 0.5, pal.well);

    let tabs: &[(Tab, Glyph, &str)] = &[
        (Tab::Home, Glyph::Home, "Home"),
        (Tab::Clipboard, Glyph::Clipboard, "Clips"),
        (Tab::Drop, Glyph::Drop, "Drop"),
        (Tab::Limits, Glyph::Gauge, "Limits"),
        (Tab::Health, Glyph::Health, "Health"),
        (Tab::Workspaces, Glyph::Layers, "Work"),
    ];
    let pad = 3.0;
    let tw = (rail_r.w - pad * 2.0) / tabs.len() as f32;
    let mut active_rect = RectF::new(rail_r.x + pad, rail_r.y + pad, tw, rail_r.h - pad * 2.0);

    for (i, &(tab, _, _)) in tabs.iter().enumerate() {
        if st.tab == tab {
            active_rect = RectF::new(rail_r.x + pad + i as f32 * tw, rail_r.y + pad, tw, rail_r.h - pad * 2.0);
        }
    }

    // Gliding spring indicator behind active tab
    let now = Instant::now();
    if !st.tab_spring_init {
        st.tab_x_spring.snap(active_rect.x);
        st.tab_w_spring.snap(active_rect.w);
        st.tab_spring_init = true;
    } else {
        let follow = st.motion().follow();
        st.tab_x_spring.go(now, active_rect.x, follow);
        st.tab_w_spring.go(now, active_rect.w, follow);
    }
    let pill_r = RectF::new(st.tab_x_spring.value, active_rect.y, st.tab_w_spring.value, active_rect.h);
    d.fill_rrect(pill_r, pill_r.h * 0.5, pal.raised);

    for (i, &(tab, icon, lbl)) in tabs.iter().enumerate() {
        let tr = RectF::new(rail_r.x + pad + i as f32 * tw, rail_r.y + pad, tw, rail_r.h - pad * 2.0);
        let active = st.tab == tab;
        if !active && is_hovered(st, tr) {
            d.fill_rrect(tr, tr.h * 0.5, pal.glow);
        }
        let icon_col = if active { pal.accent } else { pal.ink_muted };
        let lbl_col = if active { pal.ink } else { pal.ink_muted };
        let cx = tr.x + tr.w * 0.5;
        let cy = tr.y + tr.h * 0.5;
        draw_glyph(d, icon, cx - 22.0, cy, 13.0, icon_col);
        d.draw_text(lbl, RectF::new(cx - 10.0, tr.y, tr.w * 0.5 + 10.0, tr.h), FontSlot::Caption, lbl_col);
        if tab == Tab::Drop && st.lan_drop.running {
            d.fill_circle(tr.x + tr.w - 9.0, cy, 3.0, pal.green);
        }
        push_hit_rad(st, tr, tr.h * 0.5, Action::SelectTab(tab));
    }

    // Right compact utility icons (Search, Quick Settings, Settings)
    let ux = bounds.x + bounds.w - pad_x - util_w;
    draw_icon_circle(d, st, RectF::new(ux, ny + 2.0, 30.0, 30.0), Glyph::Search, 13.5, false, pal, Action::ToggleSubView(SubView::Search));
    draw_icon_circle(d, st, RectF::new(ux + 36.0, ny + 2.0, 30.0, 30.0), Glyph::Sliders, 13.5, false, pal, Action::ToggleSubView(SubView::Quick));
    let set_r = RectF::new(ux + 72.0, ny + 2.0, 30.0, 30.0);
    draw_icon_circle(d, st, set_r, Glyph::Settings, 13.5, false, pal, Action::ToggleSubView(SubView::Settings));
    if matches!(st.update_state, crate::updater::UpdateState::Available(_)) {
        d.fill_circle(set_r.x + set_r.w - 5.0, set_r.y + 5.0, 3.5, pal.green);
    }

    let body = RectF::new(bounds.x + pad_x, bounds.y + 60.0, bounds.w - pad_x * 2.0, bounds.h - 76.0);
    let slide_b = RectF::new(body.x + st.tab_slide_x, body.y, body.w, body.h);
    d.push_clip(body);
    match st.tab {
        Tab::Home => render_tab_home(d, st, slide_b, pal),
        Tab::Clipboard => render_tab_clipboard(d, st, slide_b, pal),
        Tab::Drop => render_tab_drop(d, st, slide_b, pal),
        Tab::Limits => render_tab_limits(d, st, slide_b, pal),
        Tab::Health => render_tab_health(d, st, slide_b, pal),
        Tab::Workspaces => render_tab_workspaces(d, st, slide_b, pal),
    }
    d.pop_clip();
}

// =============================================================================
// HOME TAB — Smooth flagship dashboard: Greeting + Media Card + Timer + Stash/Inbox
// =============================================================================
fn render_tab_home(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    // 1. Greeting & large tabular clock row (matching Smooth dark.jpg/light.jpg!)
    let greet = format!("{}, {}", st.greeting_text, st.user_name);
    d.draw_text(&greet, RectF::new(b.x, b.y, b.w - 130.0, 24.0), FontSlot::Greeting, pal.ink);
    d.draw_text(&st.clock_date, RectF::new(b.x, b.y + 24.0, b.w - 130.0, 18.0), FontSlot::Caption, pal.ink_muted);
    d.draw_text_right(&st.clock_24, RectF::new(b.x + b.w - 126.0, b.y + 2.0, 126.0, 34.0), FontSlot::Clock, pal.ink);

    // 2. Elevated Media Card (r=18, warm album-tinted wash)
    let mc = RectF::new(b.x, b.y + 52.0, b.w, 118.0);
    d.fill_rrect(mc, 18.0, pal.bg_card);
    if st.media.is_playing {
        let m_col = Rgba::from_rgb(
            st.media.accent_rgb[0].max(48),
            st.media.accent_rgb[1].max(48),
            st.media.accent_rgb[2].max(48),
            1.0,
        );
        d.fill_rrect_gradient(mc, 18.0, m_col.with_alpha(if pal.is_light { 0.14 } else { 0.22 }), Rgba::new(0.0, 0.0, 0.0, 0.0), true);
    }

    let art_r = RectF::new(mc.x + 14.0, mc.y + 14.0, 90.0, 90.0);
    if st.media.is_playing {
        draw_album_aura(d, art_r, 14.0, st.breath_phase, pal.accent);
    }
    let thumb = st.media.thumbnail_b64.clone();
    d.draw_album_art(thumb.as_deref(), art_r, 14.0, pal.accent);
    if !st.media.active {
        draw_glyph(d, Glyph::Sparkle, art_r.x + 45.0, art_r.y + 45.0, 24.0, Rgba::new(1.0, 1.0, 1.0, 0.90));
    }

    let tx = mc.x + 118.0;
    let tw = mc.w - 134.0;
    let title = if st.media.active { st.media.title.clone() } else { "Nothing playing".into() };
    let artist = if st.media.active {
        if st.media.artist.is_empty() { st.media.app_label.clone() } else { st.media.artist.clone() }
    } else {
        "Play music in Spotify, YouTube, or any app".into()
    };
    d.draw_text(&title, RectF::new(tx, mc.y + 14.0, tw - 84.0, 22.0), FontSlot::LabelBold, pal.ink);
    d.draw_text(&artist, RectF::new(tx, mc.y + 36.0, tw - 84.0, 18.0), FontSlot::Caption, pal.ink_muted);

    if st.media.is_playing {
        draw_spectrum_bars(d, RectF::new(mc.x + mc.w - 78.0, mc.y + 18.0, 62.0, 18.0), &st.spectrum, pal.accent, true);
    } else if !st.media.app_label.is_empty() {
        d.draw_text_right(&st.media.app_label, RectF::new(mc.x + mc.w - 104.0, mc.y + 16.0, 88.0, 18.0), FontSlot::Micro, pal.ink_dim);
    }

    let ratio = if st.media.duration_secs > 1.0 {
        (st.media.position_secs / st.media.duration_secs).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let scrub_col = if st.media.is_playing {
        Rgba::from_rgb(
            st.media.accent_rgb[0].max(96),
            st.media.accent_rgb[1].max(96),
            st.media.accent_rgb[2].max(96),
            1.0,
        )
    } else {
        pal.accent
    };
    draw_media_scrubber(d, st, RectF::new(tx, mc.y + 64.0, tw, 4.0), ratio * 100.0, scrub_col, pal, Action::MediaSeek(0.0));
    d.draw_text(&fmt_mmss(st.media.position_secs), RectF::new(tx, mc.y + 78.0, 48.0, 16.0), FontSlot::Micro, pal.ink_dim);
    d.draw_text_right(&fmt_mmss(st.media.duration_secs), RectF::new(tx + tw - 48.0, mc.y + 78.0, 48.0, 16.0), FontSlot::Micro, pal.ink_dim);

    let mid_x = tx + tw * 0.5;
    let ty_btn = mc.y + 74.0;
    draw_icon_circle(d, st, RectF::new(mid_x - 62.0, ty_btn + 2.0, 30.0, 30.0), Glyph::Prev, 13.5, false, pal, Action::MediaCmd("prev"));
    let play_r = RectF::new(mid_x - 17.0, ty_btn, 34.0, 34.0);
    let pdr = apply_press(st, play_r);
    d.fill_rrect(pdr, 17.0, pal.ink);
    draw_glyph(
        d,
        if st.media.is_playing { Glyph::Pause } else { Glyph::Play },
        pdr.x + pdr.w * 0.5,
        pdr.y + pdr.h * 0.5,
        14.0,
        if pal.is_light { Rgba::WHITE } else { Rgba::rgb_hex(0x101014) },
    );
    push_hit_rad(st, play_r, 17.0, Action::MediaCmd("play_pause"));
    draw_icon_circle(d, st, RectF::new(mid_x + 32.0, ty_btn + 2.0, 30.0, 30.0), Glyph::Next, 13.5, false, pal, Action::MediaCmd("next"));

    // 3. Smooth Inline Focus Timer Strip (r=16, height 44px)
    let tr = RectF::new(b.x, mc.y + mc.h + 12.0, b.w, 44.0);
    d.fill_rrect(tr, 16.0, pal.bg_card);
    draw_glyph(d, Glyph::Clock, tr.x + 22.0, tr.y + 22.0, 14.5, if st.timer_remaining_secs().is_some() { pal.amber } else { pal.ink_muted });
    if let Some(rem) = st.timer_remaining_secs() {
        d.draw_text(&format!("Focus · {}", fmt_mmss(rem as f64)), RectF::new(tr.x + 40.0, tr.y, 170.0, tr.h), FontSlot::BodySemi, pal.amber);
    } else {
        d.draw_text("Timer", RectF::new(tr.x + 40.0, tr.y, 140.0, tr.h), FontSlot::Caption, pal.ink_muted);
    }
    let rx = tr.x + tr.w - 244.0;
    draw_pill_btn(d, st, RectF::new(rx, tr.y + 7.0, 62.0, 30.0), "5 min", pal.bg_chip, pal.bg_card_hover, pal.ink, FontSlot::Caption, Action::SetTimer(300));
    draw_pill_btn(d, st, RectF::new(rx + 68.0, tr.y + 7.0, 66.0, 30.0), "15 min", pal.bg_chip, pal.bg_card_hover, pal.ink, FontSlot::Caption, Action::SetTimer(900));
    if st.timer_remaining_secs().is_some() {
        draw_pill_btn(d, st, RectF::new(rx + 140.0, tr.y + 7.0, 94.0, 30.0), "Stop", pal.red.with_alpha(0.24), pal.red.with_alpha(0.38), pal.red, FontSlot::BodySemi, Action::StopTimer);
    } else {
        draw_pill_btn(d, st, RectF::new(rx + 140.0, tr.y + 7.0, 94.0, 30.0), "Focus 25", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::BodySemi, Action::SetTimer(1500));
    }

    // 4. Smooth Segmented Hub (Stash | Notifications N | LAN Drop)
    let sy = tr.y + tr.h + 14.0;
    let notif_lbl = if st.notifs.items.is_empty() {
        "Notifications".to_string()
    } else {
        format!("Notifications  {}", st.notifs.items.len())
    };
    let drop_lbl = if st.lan_drop.running { "LAN Drop · Live" } else { "LAN Drop" };
    let seg_r = RectF::new(b.x, sy, b.w, 32.0);
    let segs: &[(HomeSegment, &str)] = &[
        (HomeSegment::Stash, "Stash"),
        (HomeSegment::Inbox, notif_lbl.as_str()),
        (HomeSegment::Drop, drop_lbl),
    ];
    draw_segmented(d, st, seg_r, segs, st.home_seg, pal, Action::SelectHomeSegment);

    let list_r = RectF::new(b.x, sy + 42.0, b.w, b.y + b.h - (sy + 42.0));
    match st.home_seg {
        HomeSegment::Stash => {
            let clips = st.clips.clone();
            if clips.is_empty() {
                d.draw_text_center("Copy anything — text, links, colours, or screenshots", list_r, FontSlot::Caption, pal.ink_dim);
            } else {
                let mut y = list_r.y;
                for item in clips.iter().take(3) {
                    let rr = RectF::new(list_r.x, y, list_r.w, 42.0);
                    let hov = is_hovered(st, rr);
                    d.fill_rrect(rr, 12.0, if hov { pal.bg_card_hover } else { pal.bg_card });
                    draw_clip_icon_well(d, item, RectF::new(rr.x + 8.0, rr.y + 6.0, 30.0, 30.0), pal);
                    let (t1, t2) = clip_row_labels(item);
                    d.draw_text(&t1, RectF::new(rr.x + 48.0, rr.y + 5.0, rr.w - 154.0, 18.0), FontSlot::BodySemi, pal.ink);
                    d.draw_text(&t2, RectF::new(rr.x + 48.0, rr.y + 22.0, rr.w - 154.0, 15.0), FontSlot::Micro, pal.ink_muted);
                    d.draw_text_right(&relative_age(item.created_at), RectF::new(rr.x + rr.w - 102.0, rr.y, 44.0, rr.h), FontSlot::Micro, pal.ink_dim);
                    if item.pinned {
                        draw_glyph(d, Glyph::Pin, rr.x + rr.w - 46.0, rr.y + 21.0, 11.5, pal.accent);
                    }
                    draw_icon_circle(d, st, RectF::new(rr.x + rr.w - 30.0, rr.y + 10.0, 22.0, 22.0), Glyph::Close, 10.0, false, pal, Action::DeleteClip(item.id));
                    push_hit_rad(st, rr, 12.0, Action::PasteClip { content: item.content.clone(), kind: item.kind.clone(), plain: false });
                    y += 47.0;
                }
                let all_r = RectF::new(list_r.x + list_r.w - 134.0, list_r.y + list_r.h - 26.0, 134.0, 26.0);
                let hov = is_hovered(st, all_r);
                let dr = apply_press(st, all_r);
                d.fill_rrect(dr, dr.h * 0.5, if hov { pal.bg_card_hover } else { pal.bg_chip });
                d.draw_text("All clipboard", RectF::new(dr.x + 14.0, dr.y, dr.w - 34.0, dr.h), FontSlot::Micro, pal.ink_muted);
                draw_glyph(d, Glyph::ChevronRight, dr.x + dr.w - 15.0, dr.y + dr.h * 0.5, 10.5, pal.ink_muted);
                push_hit_rad(st, all_r, all_r.h * 0.5, Action::SelectTab(Tab::Clipboard));
            }
        }
        HomeSegment::Inbox => {
            let items = st.notifs.items.clone();
            if items.is_empty() {
                d.draw_text_center("All caught up — notifications & OTP codes appear here", RectF::new(list_r.x, list_r.y, list_r.w, list_r.h - 32.0), FontSlot::Caption, pal.ink_dim);
                draw_pill_btn(d, st, RectF::new(list_r.x + list_r.w * 0.5 - 64.0, list_r.y + list_r.h - 34.0, 128.0, 28.0), "Send Test OTP", pal.bg_chip, pal.bg_card_hover, pal.ink_muted, FontSlot::Micro, Action::PushTestNotif);
            } else {
                let mut y = list_r.y;
                for item in items.iter().take(3) {
                    let rr = RectF::new(list_r.x, y, list_r.w, 46.0);
                    d.fill_rrect(rr, 12.0, if is_hovered(st, rr) { pal.bg_card_hover } else { pal.bg_card });
                    let full = format!("{} {}", item.title, item.body);
                    let otp = extract_otp(&full);
                    let well = RectF::new(rr.x + 8.0, rr.y + 8.0, 30.0, 30.0);
                    d.fill_rrect(well, 9.0, pal.accent.with_alpha(0.18));
                    draw_glyph(d, if otp.is_some() { Glyph::Key } else { Glyph::Bell }, well.x + 15.0, well.y + 15.0, 13.0, pal.accent);
                    d.draw_text(&format!("{} · {}", item.app, item.title), RectF::new(rr.x + 48.0, rr.y + 6.0, rr.w - 166.0, 18.0), FontSlot::BodySemi, pal.ink);
                    d.draw_text(&item.body, RectF::new(rr.x + 48.0, rr.y + 24.0, rr.w - 166.0, 15.0), FontSlot::Micro, pal.ink_muted);
                    if let Some(code) = otp {
                        draw_pill_btn(d, st, RectF::new(rr.x + rr.w - 116.0, rr.y + 11.0, 80.0, 24.0), &format!("Copy {}", code), pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::Micro, Action::CopyText(code));
                    }
                    draw_icon_circle(d, st, RectF::new(rr.x + rr.w - 30.0, rr.y + 12.0, 22.0, 22.0), Glyph::Close, 10.0, false, pal, Action::DismissNotif(item.id.clone()));
                    push_hit_rad(st, rr, 12.0, Action::ToggleNotifExpand(item.id.clone()));
                    y += 52.0;
                }
                draw_pill_btn(d, st, RectF::new(list_r.x + list_r.w - 86.0, list_r.y + list_r.h - 26.0, 86.0, 26.0), "Clear all", pal.bg_chip, pal.red.with_alpha(0.22), pal.ink_muted, FontSlot::Micro, Action::ClearNotifs);
            }
        }
        HomeSegment::Drop => {
            let drop = st.lan_drop.clone();
            let card = RectF::new(list_r.x, list_r.y, list_r.w, 84.0);
            d.fill_rrect(card, 16.0, pal.bg_card);
            if drop.running {
                draw_radar_pulse(d, card.x + 26.0, card.y + 42.0, 12.0, st.breath_phase, pal.green);
                d.draw_text("LAN Drop Live on Wi-Fi", RectF::new(card.x + 50.0, card.y + 18.0, 260.0, 20.0), FontSlot::BodySemi, pal.ink);
                d.draw_text(&drop.url, RectF::new(card.x + 50.0, card.y + 40.0, 260.0, 18.0), FontSlot::MonoSmall, pal.accent);
                draw_pill_btn(d, st, RectF::new(card.x + card.w - 190.0, card.y + 26.0, 96.0, 32.0), "Open QR", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::Caption, Action::SelectTab(Tab::Drop));
                draw_pill_btn(d, st, RectF::new(card.x + card.w - 86.0, card.y + 26.0, 72.0, 32.0), "Stop", pal.red.with_alpha(0.20), pal.red.with_alpha(0.35), pal.red, FontSlot::Caption, Action::ToggleLanDrop);
            } else {
                draw_glyph(d, Glyph::Drop, card.x + 28.0, card.y + 42.0, 20.0, pal.accent);
                d.draw_text("PC ↔ Phone Drop", RectF::new(card.x + 54.0, card.y + 18.0, 280.0, 20.0), FontSlot::BodySemi, pal.ink);
                d.draw_text("Share files or clipboard over local Wi-Fi — no cloud", RectF::new(card.x + 54.0, card.y + 40.0, 340.0, 18.0), FontSlot::Caption, pal.ink_muted);
                draw_pill_btn(d, st, RectF::new(card.x + card.w - 118.0, card.y + 26.0, 104.0, 32.0), "Start Drop", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::BodySemi, Action::ToggleLanDrop);
            }
            d.draw_text(
                &format!("CPU {:.0}%  ·  RAM {:.1}/{:.0} GB  ·  Kuro {:.0} MB", st.vitals.cpu_pct, st.vitals.mem_used_gb, st.vitals.mem_total_gb, st.self_ram_mb),
                RectF::new(list_r.x, list_r.y + list_r.h - 22.0, list_r.w, 18.0),
                FontSlot::Micro,
                pal.ink_dim,
            );
        }
    }
}

// =============================================================================
// CLIPBOARD TAB — 1:1 Master-Detail Two-Pane (matching Smooth clipboard.jpg!)
// =============================================================================
fn clip_row_labels(item: &ClipItem) -> (String, String) {
    match item.kind.as_str() {
        "image" => {
            let (p, dims) = item.image_info().unwrap_or((&item.content, None));
            let is_shot = p.contains("shot_");
            let t1 = if is_shot { "Screenshot".into() } else { "Picture".into() };
            let t2 = dims.map(|d| d.replace('x', " × ")).unwrap_or_else(|| "Image".into());
            (t1, t2)
        }
        "file" => {
            let lines: Vec<&str> = item.content.lines().filter(|l| !l.trim().is_empty()).collect();
            let first = lines.first().copied().unwrap_or("");
            let fname = std::path::Path::new(first)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(first);
            let t1 = if lines.len() > 1 {
                format!("{} +{}", fname, lines.len() - 1)
            } else {
                fname.to_string()
            };
            let parent = std::path::Path::new(first)
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("File");
            (t1, parent.to_string())
        }
        "url" => {
            let clean = item.content.trim().strip_prefix("https://").or_else(|| item.content.trim().strip_prefix("http://")).unwrap_or(item.content.trim());
            (clean.chars().take(42).collect(), "Link".into())
        }
        "color" => (item.content.trim().to_uppercase(), "Colour".into()),
        _ => {
            let one: String = item.content.replace(['\r', '\n', '\t'], " ").chars().take(48).collect();
            let sub = format!("{} characters", item.content.chars().count());
            (one, sub)
        }
    }
}

fn draw_clip_icon_well(d: &mut D2dRenderer, item: &ClipItem, r: RectF, pal: &Palette) {
    match item.kind.as_str() {
        "image" => {
            let (p, _) = item.image_info().unwrap_or((&item.content, None));
            d.fill_rrect(r, 9.0, pal.bg_chip);
            if !d.draw_image_file(p, r, 9.0, false) {
                draw_glyph(d, Glyph::Image, r.x + r.w * 0.5, r.y + r.h * 0.5, 14.0, pal.ink_muted);
            }
        }
        "color" => {
            let col = parse_hex_color(&item.content).unwrap_or(pal.accent);
            d.fill_rrect(r, 9.0, col);
            d.stroke_rrect(r, 9.0, 0.8, Rgba::new(1.0, 1.0, 1.0, 0.25));
        }
        "url" => {
            d.fill_rrect(r, 9.0, pal.bg_chip);
            draw_glyph(d, Glyph::Link, r.x + r.w * 0.5, r.y + r.h * 0.5, 13.5, pal.ink_muted);
        }
        "file" => {
            d.fill_rrect(r, 9.0, pal.bg_chip);
            draw_glyph(d, Glyph::File, r.x + r.w * 0.5, r.y + r.h * 0.5, 13.5, pal.accent);
        }
        _ => {
            d.fill_rrect(r, 9.0, pal.bg_chip);
            draw_glyph(d, Glyph::Text, r.x + r.w * 0.5, r.y + r.h * 0.5, 13.0, pal.ink_muted);
        }
    }
}

fn render_tab_clipboard(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    // Top row: Search pill + Filter segmented control (All | Pictures | Texts | Files)
    let filter_w = 276.0;
    let sr = RectF::new(b.x, b.y, b.w - filter_w - 12.0, 36.0);
    let focused = st.focus == FocusInput::Clipboard;
    d.fill_rrect(sr, 12.0, pal.well);
    if focused {
        d.stroke_rrect(sr, 12.0, 1.2, pal.accent);
    }
    draw_glyph(d, Glyph::Search, sr.x + 18.0, sr.y + 18.0, 13.5, pal.ink_muted);
    let q_txt = if st.clip_query.is_empty() {
        if focused { "|" } else { "Search what you copied" }
    } else {
        st.clip_query.as_str()
    };
    d.draw_text(
        q_txt,
        RectF::new(sr.x + 36.0, sr.y, sr.w - 46.0, sr.h),
        FontSlot::Body,
        if st.clip_query.is_empty() { pal.ink_dim } else { pal.ink },
    );
    push_hit_rad(st, sr, 12.0, Action::FocusInput(FocusInput::Clipboard));

    let filters = [
        (ClipFilter::All, "All"),
        (ClipFilter::Pictures, "Pictures"),
        (ClipFilter::Texts, "Texts"),
        (ClipFilter::Files, "Files"),
    ];
    draw_segmented(d, st, RectF::new(b.x + b.w - filter_w, b.y, filter_w, 36.0), &filters, st.clip_filter, pal, Action::SelectClipFilter);

    let filtered = st.filtered_clips();
    if st.clip_selected >= filtered.len() {
        st.clip_selected = filtered.len().saturating_sub(1);
    }

    // Master-detail area (above 28px keyboard shortcut footer)
    let content_y = b.y + 48.0;
    let content_h = b.h - 48.0 - 30.0;
    let left_w = (b.w * 0.48).round();
    let right_x = b.x + left_w + 14.0;
    let right_w = b.w - left_w - 14.0;

    if filtered.is_empty() {
        draw_glyph(d, Glyph::Clipboard, b.x + b.w * 0.5, content_y + content_h * 0.42, 26.0, pal.ink_dim);
        d.draw_text_center("Nothing copied in this filter yet", RectF::new(b.x, content_y + content_h * 0.54, b.w, 22.0), FontSlot::Caption, pal.ink_dim);
    } else {
        // LEFT LIST (Kept + Recent sections)
        let list_clip = RectF::new(b.x, content_y, left_w, content_h);
        d.push_clip(list_clip);
        let mut y = list_clip.y - st.scroll_y;
        let mut drawn_kept = false;
        let mut drawn_recent = false;

        for (idx, item) in filtered.iter().enumerate() {
            if item.pinned && !drawn_kept {
                drawn_kept = true;
                d.draw_text("Kept", RectF::new(list_clip.x + 4.0, y, 100.0, 18.0), FontSlot::Micro, pal.ink_dim);
                y += 22.0;
            } else if !item.pinned && !drawn_recent {
                drawn_recent = true;
                if drawn_kept {
                    y += 4.0;
                }
                d.draw_text("Recent", RectF::new(list_clip.x + 4.0, y, 100.0, 18.0), FontSlot::Micro, pal.ink_dim);
                y += 22.0;
            }

            let rr = RectF::new(list_clip.x, y, list_clip.w, 50.0);
            if rr.y + rr.h >= list_clip.y && rr.y <= list_clip.y + list_clip.h {
                let selected = idx == st.clip_selected;
                let hov = is_hovered(st, rr);
                if selected {
                    d.fill_rrect(rr, 13.0, pal.bg_card_hover);
                    d.stroke_rrect(rr, 13.0, 1.5, pal.accent);
                } else if hov {
                    d.fill_rrect(rr, 13.0, pal.bg_card);
                }
                draw_clip_icon_well(d, item, RectF::new(rr.x + 8.0, rr.y + 8.0, 34.0, 34.0), pal);
                let (t1, t2) = clip_row_labels(item);
                let age = relative_age(item.created_at);
                d.draw_text(&t1, RectF::new(rr.x + 52.0, rr.y + 7.0, rr.w - 86.0, 18.0), FontSlot::BodySemi, pal.ink);
                d.draw_text(&format!("{} · {}", age, t2), RectF::new(rr.x + 52.0, rr.y + 26.0, rr.w - 86.0, 16.0), FontSlot::Micro, pal.ink_muted);
                if item.pinned {
                    draw_glyph(d, Glyph::Pin, rr.x + rr.w - 20.0, rr.y + 25.0, 12.0, pal.accent);
                }
                push_hit_rad(st, rr, 13.0, Action::SelectClipIndex(idx));
            }
            y += 54.0;
        }
        d.pop_clip();

        // RIGHT LIVE PREVIEW CARD (matching Smooth clipboard.jpg right pane!)
        if let Some(sel) = filtered.get(st.clip_selected).cloned() {
            let pr = RectF::new(right_x, content_y, right_w, content_h);
            d.fill_rrect(pr, 18.0, pal.bg_card);

            let stage = RectF::new(pr.x + 16.0, pr.y + 16.0, pr.w - 32.0, pr.h - 92.0);
            match sel.kind.as_str() {
                "image" => {
                    let (p, dims) = sel.image_info().unwrap_or((&sel.content, None));
                    d.fill_rrect(stage, 12.0, Rgba::new(0.0, 0.0, 0.0, 0.22));
                    d.draw_image_file(p, stage.inset(6.0, 6.0), 10.0, true);
                    if let Some(dm) = dims {
                        d.draw_text_center(&dm.replace('x', " × "), RectF::new(pr.x, pr.y + pr.h - 68.0, pr.w, 16.0), FontSlot::Micro, pal.ink_muted);
                    }
                }
                "color" => {
                    let col = parse_hex_color(&sel.content).unwrap_or(pal.accent);
                    let sw = RectF::new(stage.x + (stage.w - 88.0) * 0.5, stage.y + 34.0, 88.0, 88.0);
                    d.fill_rrect(sw, 22.0, col);
                    d.stroke_rrect(sw, 22.0, 1.0, Rgba::new(1.0, 1.0, 1.0, 0.28));
                    d.draw_text_center(&sel.content.trim().to_uppercase(), RectF::new(stage.x, sw.y + 100.0, stage.w, 22.0), FontSlot::Title, pal.ink);
                    let [r8, g8, b8] = col.to_rgb_u8();
                    d.draw_text_center(&format!("rgb({}, {}, {})", r8, g8, b8), RectF::new(stage.x, sw.y + 124.0, stage.w, 18.0), FontSlot::MonoSmall, pal.ink_muted);
                }
                "url" => {
                    let icon_box = RectF::new(stage.x + (stage.w - 56.0) * 0.5, stage.y + 42.0, 56.0, 56.0);
                    d.fill_rrect(icon_box, 16.0, pal.bg_chip);
                    draw_glyph(d, Glyph::Link, icon_box.x + 28.0, icon_box.y + 28.0, 20.0, pal.ink_muted);
                    let clean = sel.content.trim().strip_prefix("https://").or_else(|| sel.content.trim().strip_prefix("http://")).unwrap_or(sel.content.trim());
                    let host = clean.split('/').next().unwrap_or(clean);
                    d.draw_text_center(host, RectF::new(stage.x, icon_box.y + 70.0, stage.w, 24.0), FontSlot::Title, pal.ink);
                    d.draw_text_center(sel.content.trim(), RectF::new(stage.x, icon_box.y + 96.0, stage.w, 20.0), FontSlot::Caption, pal.accent);
                }
                "file" => {
                    let icon_box = RectF::new(stage.x + (stage.w - 56.0) * 0.5, stage.y + 42.0, 56.0, 56.0);
                    d.fill_rrect(icon_box, 16.0, pal.bg_chip);
                    draw_glyph(d, Glyph::File, icon_box.x + 28.0, icon_box.y + 28.0, 20.0, pal.accent);
                    let first = sel.content.lines().next().unwrap_or(&sel.content);
                    let fname = std::path::Path::new(first).file_name().and_then(|n| n.to_str()).unwrap_or(first);
                    d.draw_text_center(fname, RectF::new(stage.x, icon_box.y + 70.0, stage.w, 24.0), FontSlot::Title, pal.ink);
                    d.draw_text_center(first, RectF::new(stage.x, icon_box.y + 98.0, stage.w, 36.0), FontSlot::CaptionWrap, pal.ink_muted);
                }
                _ => {
                    let smart = clip_smart_transform(&sel.kind, &sel.content);
                    let body_h = if smart.is_some() { stage.h - 32.0 } else { stage.h };
                    d.draw_text(&sel.content, RectF::new(stage.x, stage.y + 4.0, stage.w, body_h), FontSlot::BodyWrap, pal.ink);
                    if let Some((slbl, sval)) = smart {
                        draw_pill_btn(
                            d,
                            st,
                            RectF::new(stage.x, stage.y + stage.h - 26.0, 132.0, 26.0),
                            slbl,
                            pal.accent.with_alpha(0.20),
                            pal.accent.with_alpha(0.36),
                            pal.accent,
                            FontSlot::Micro,
                            Action::CopyText(sval),
                        );
                    }
                }
            }

            if sel.kind != "image" {
                d.draw_text_center(
                    &relative_age(sel.created_at),
                    RectF::new(pr.x, pr.y + pr.h - 68.0, pr.w, 16.0),
                    FontSlot::Micro,
                    pal.ink_dim,
                );
            }

            // Bottom Action Bar: Primary Accent Paste Button + Icon Actions
            let ay = pr.y + pr.h - 46.0;
            draw_pill_btn(
                d,
                st,
                RectF::new(pr.x + 14.0, ay, 128.0, 34.0),
                "Paste",
                pal.accent,
                pal.accent.mix(Rgba::WHITE, 0.12),
                pal.on_accent,
                FontSlot::BodySemi,
                Action::PasteClip {
                    content: sel.content.clone(),
                    kind: sel.kind.clone(),
                    plain: false,
                },
            );

            let mut ix = pr.x + 154.0;
            let copy_act = if sel.kind == "image" {
                let p = sel.image_info().map(|(p, _)| p.to_string()).unwrap_or_default();
                Action::CopyImageFile(p)
            } else {
                Action::CopyText(sel.content.clone())
            };
            draw_icon_circle(d, st, RectF::new(ix, ay + 1.0, 32.0, 32.0), Glyph::Copy, 13.5, false, pal, copy_act);
            ix += 38.0;

            if sel.kind == "url" {
                draw_icon_circle(d, st, RectF::new(ix, ay + 1.0, 32.0, 32.0), Glyph::Globe, 13.5, false, pal, Action::OpenExternal(sel.content.trim().to_string()));
                ix += 38.0;
            } else if sel.kind == "image" || sel.kind == "file" {
                let p = if sel.kind == "image" {
                    sel.image_info().map(|(p, _)| p.to_string()).unwrap_or_default()
                } else {
                    sel.content.lines().next().unwrap_or("").to_string()
                };
                draw_icon_circle(d, st, RectF::new(ix, ay + 1.0, 32.0, 32.0), Glyph::Folder, 13.5, false, pal, Action::RevealInExplorer(p.clone()));
                ix += 38.0;
                draw_icon_circle(d, st, RectF::new(ix, ay + 1.0, 32.0, 32.0), Glyph::Drop, 13.5, false, pal, Action::ShareFileDrop(p));
                ix += 38.0;
            }
            draw_icon_circle(d, st, RectF::new(ix, ay + 1.0, 32.0, 32.0), Glyph::Pin, 13.5, sel.pinned, pal, Action::TogglePinClip(sel.id));
            ix += 38.0;
            draw_icon_circle(d, st, RectF::new(ix, ay + 1.0, 32.0, 32.0), Glyph::Trash, 13.5, false, pal, Action::DeleteClip(sel.id));
        }
    }

    // Bottom Smooth Keyboard Shortcut Legend Footer
    let fy = b.y + b.h - 22.0;
    let mut kx = b.x;
    kx = draw_keycap(d, kx, fy, "Enter", "Paste", pal);
    kx = draw_keycap(d, kx, fy, "Ctrl+Enter", "Copy", pal);
    kx = draw_keycap(d, kx, fy, "Ctrl+P", "Keep", pal);
    kx = draw_keycap(d, kx, fy, "Del", "Delete", pal);
    let _ = draw_keycap(d, kx, fy, "Esc", "Close", pal);
    if !filtered.is_empty() {
        draw_pill_btn(
            d,
            st,
            RectF::new(b.x + b.w - 156.0, fy - 1.0, 62.0, 22.0),
            "Clear",
            pal.bg_chip,
            pal.red.with_alpha(0.24),
            pal.ink_muted,
            FontSlot::Micro,
            Action::ClearUnpinnedClips,
        );
    }
    d.draw_text_right(
        &format!("{} items", filtered.len()),
        RectF::new(b.x + b.w - 86.0, fy, 86.0, 20.0),
        FontSlot::Micro,
        pal.ink_dim,
    );
}

// =============================================================================
// QUICK SETTINGS POPOVER — 1:1 Smooth Control Center (left panel of dark.jpg!)
// =============================================================================
fn draw_qs_tile(
    d: &D2dRenderer,
    st: &mut UiState,
    r: RectF,
    icon: Glyph,
    title: &str,
    sub: &str,
    active: bool,
    pal: &Palette,
    action: Action,
) {
    let hov = is_hovered(st, r);
    let dr = apply_press(st, r);
    let bg = if active {
        pal.accent.with_alpha(if pal.is_light { 0.18 } else { 0.24 })
    } else if hov {
        pal.bg_card_hover
    } else {
        pal.bg_card
    };
    d.fill_rrect(dr, 16.0, bg);
    let well = RectF::new(dr.x + 12.0, dr.y + (dr.h - 34.0) * 0.5, 34.0, 34.0);
    d.fill_rrect(well, 17.0, if active { pal.accent } else { pal.bg_chip });
    draw_glyph(d, icon, well.x + 17.0, well.y + 17.0, 15.0, if active { pal.on_accent } else { pal.ink_muted });
    d.draw_text(title, RectF::new(dr.x + 56.0, dr.y + 12.0, dr.w - 78.0, 18.0), FontSlot::BodySemi, pal.ink);
    d.draw_text(sub, RectF::new(dr.x + 56.0, dr.y + 30.0, dr.w - 78.0, 16.0), FontSlot::Micro, pal.ink_muted);
    draw_glyph(d, Glyph::ChevronRight, dr.x + dr.w - 16.0, dr.y + dr.h * 0.5, 11.0, pal.ink_dim);
    push_hit_rad(st, r, 16.0, action);
}

fn draw_qs_small_tile(
    d: &D2dRenderer,
    st: &mut UiState,
    r: RectF,
    icon: Glyph,
    label: &str,
    active: bool,
    pal: &Palette,
    action: Action,
) {
    let hov = is_hovered(st, r);
    let dr = apply_press(st, r);
    let bg = if active {
        pal.accent
    } else if hov {
        pal.bg_card_hover
    } else {
        pal.bg_card
    };
    d.fill_rrect(dr, 14.0, bg);
    let fg = if active { pal.on_accent } else { pal.ink };
    draw_glyph(d, icon, dr.x + dr.w * 0.5, dr.y + 24.0, 15.5, fg);
    d.draw_text_center(label, RectF::new(dr.x + 4.0, dr.y + 42.0, dr.w - 8.0, 18.0), FontSlot::Micro, if active { pal.on_accent } else { pal.ink_muted });
    push_hit_rad(st, r, 14.0, action);
}

fn render_sub_quick(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    // Top minimal header
    draw_back_pill(d, st, RectF::new(b.x, b.y, 78.0, 28.0), "Home", pal, Action::ToggleSubView(SubView::Quick));
    d.draw_text_center("Quick Settings", RectF::new(b.x + 84.0, b.y, b.w - 168.0, 28.0), FontSlot::BodySemi, pal.ink);
    draw_icon_circle(d, st, RectF::new(b.x + b.w - 28.0, b.y, 28.0, 28.0), Glyph::Close, 11.5, false, pal, Action::CollapseDormant);

    // 2x2 Tactile Pill Tiles (Wi-Fi, Bluetooth, Sound, Keep Awake)
    let y0 = b.y + 42.0;
    let gap = 10.0;
    let tw = (b.w - gap) * 0.5;
    let th = 58.0;

    let wifi_sub = if st.wifi.connected {
        if st.wifi.ssid.is_empty() { "Connected".into() } else { st.wifi.ssid.clone() }
    } else {
        "Disconnected".into()
    };
    let bt_sub = st.bt_batteries.first().map(|d| d.name.clone()).unwrap_or_else(|| "Devices".into());
    let snd_sub = st.outputs.iter().find(|o| o.is_default).map(|o| o.name.clone()).unwrap_or_else(|| format!("{}%", st.volume.level));
    let awake_on = st.caffeine.mode != "off";
    let awake_sub = if awake_on { st.caffeine.mode.clone() } else { "Normal".into() };

    draw_qs_tile(d, st, RectF::new(b.x, y0, tw, th), Glyph::Wifi, "Wi-Fi", &wifi_sub, st.wifi.connected, pal, Action::ToggleSubView(SubView::Wifi));
    draw_qs_tile(d, st, RectF::new(b.x + tw + gap, y0, tw, th), Glyph::Bluetooth, "Bluetooth", &bt_sub, !st.bt_batteries.is_empty(), pal, Action::ToggleSubView(SubView::Bluetooth));
    draw_qs_tile(d, st, RectF::new(b.x, y0 + th + gap, tw, th), if st.volume.muted { Glyph::SpeakerMute } else { Glyph::Speaker }, "Sound", &snd_sub, !st.volume.muted, pal, Action::ToggleSubView(SubView::Volume));
    draw_qs_tile(d, st, RectF::new(b.x + tw + gap, y0 + th + gap, tw, th), Glyph::Bolt, "Keep Awake", &awake_sub, awake_on, pal, Action::SetCaffeine(if awake_on { "off".into() } else { "2h".into() }));

    // Smooth Thick Full-Pill Sliders (Brightness + Volume)
    let sy = y0 + (th + gap) * 2.0 + 6.0;
    draw_pill_slider(d, st, RectF::new(b.x, sy, b.w, 36.0), st.brightness as f32, Glyph::Sun, pal.accent, pal, Action::SetBrightness(st.brightness));
    draw_pill_slider(
        d,
        st,
        RectF::new(b.x, sy + 46.0, b.w, 36.0),
        if st.volume.muted { 0.0 } else { st.volume.level as f32 },
        if st.volume.muted { Glyph::SpeakerMute } else { Glyph::Speaker },
        pal.accent,
        pal,
        Action::SetVolume(st.volume.level),
    );

    // 4x2 Quick Action Tile Grid (matching Smooth dark.jpg bottom grid!)
    let gy = sy + 96.0;
    let gw = (b.w - gap * 3.0) / 4.0;
    let gh = 66.0;
    let row1: &[(Glyph, &str, bool, Action)] = &[
        (if st.mic.muted { Glyph::MicMute } else { Glyph::Mic }, if st.mic.muted { "Muted" } else { "Mic" }, st.mic.muted, Action::ToggleMic),
        (Glyph::Clock, "Focus 25", st.timer_remaining_secs().is_some(), if st.timer_remaining_secs().is_some() { Action::StopTimer } else { Action::SetTimer(1500) }),
        (if pal.is_light { Glyph::Sun } else { Glyph::Moon }, if pal.is_light { "Light" } else { "Dark" }, true, Action::ToggleDarkLight),
        (Glyph::Scissors, "Screenshot", false, Action::TakeScreenshot),
    ];
    for (i, (g, lbl, act_on, act)) in row1.iter().enumerate() {
        draw_qs_small_tile(d, st, RectF::new(b.x + i as f32 * (gw + gap), gy, gw, gh), *g, lbl, *act_on, pal, act.clone());
    }

    let row2: &[(Glyph, &str, bool, Action)] = &[
        (Glyph::Drop, "LAN Drop", st.lan_drop.running, Action::ToggleLanDrop),
        (Glyph::Clipboard, "Clips", false, Action::SelectTab(Tab::Clipboard)),
        (Glyph::Monitor, "Extend", false, Action::SwitchDisplay("extend")),
        (Glyph::Search, "Search", false, Action::ToggleSubView(SubView::Search)),
    ];
    for (i, (g, lbl, act_on, act)) in row2.iter().enumerate() {
        draw_qs_small_tile(d, st, RectF::new(b.x + i as f32 * (gw + gap), gy + gh + gap, gw, gh), *g, lbl, *act_on, pal, act.clone());
    }

    // Footer (Battery + Lock + Settings + Quit)
    let fy = b.y + b.h - 32.0;
    if st.battery.has_battery {
        draw_battery_icon(d, b.x + 2.0, fy + 11.0, st.battery.percent, st.battery.charging, pal);
        d.draw_text(
            &format!("{}%{}", st.battery.percent, if st.battery.charging { " · Charging" } else { "" }),
            RectF::new(b.x + 30.0, fy + 6.0, 150.0, 20.0),
            FontSlot::Caption,
            pal.ink_muted,
        );
    } else {
        d.draw_text(&format!("Kuro · {:.0} MB", st.self_ram_mb), RectF::new(b.x + 4.0, fy + 6.0, 150.0, 20.0), FontSlot::Caption, pal.ink_muted);
    }
    draw_icon_circle(d, st, RectF::new(b.x + b.w - 98.0, fy + 1.0, 30.0, 30.0), Glyph::Lock, 13.5, false, pal, Action::LockWorkstation);
    draw_icon_circle(d, st, RectF::new(b.x + b.w - 64.0, fy + 1.0, 30.0, 30.0), Glyph::Settings, 13.5, false, pal, Action::ToggleSubView(SubView::Settings));
    draw_icon_circle(d, st, RectF::new(b.x + b.w - 30.0, fy + 1.0, 30.0, 30.0), Glyph::Power, 13.5, false, pal, Action::QuitApp);
}

// =============================================================================
// LAN DROP TAB
// =============================================================================
fn render_tab_drop(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let drop_snap = st.lan_drop.clone();
    let lw = 228.0;

    let left_card = RectF::new(b.x, b.y, lw, b.h);
    d.fill_rrect(left_card, 18.0, pal.bg_card);

    if drop_snap.running {
        draw_radar_pulse(d, b.x + 22.0, b.y + 24.0, 8.0, st.breath_phase, pal.green);
    } else {
        d.fill_circle(b.x + 22.0, b.y + 24.0, 4.0, pal.ink_dim);
    }
    d.draw_text(
        if drop_snap.running { "Live on Wi-Fi" } else { "Offline" },
        RectF::new(b.x + 36.0, b.y + 14.0, 150.0, 20.0),
        FontSlot::BodySemi,
        pal.ink,
    );

    if drop_snap.running && drop_snap.qr_size > 0 {
        let qr_sz = 166.0;
        let qr_r = RectF::new(b.x + (lw - qr_sz) * 0.5, b.y + 48.0, qr_sz, qr_sz);
        d.draw_qr_matrix(qr_r, drop_snap.qr_size, &drop_snap.qr_modules);

        let url_r = RectF::new(b.x + 14.0, b.y + 226.0, lw - 28.0, 30.0);
        d.fill_rrect(url_r, 15.0, if is_hovered(st, url_r) { pal.bg_card_hover } else { pal.well });
        d.draw_text_center(&drop_snap.url, url_r, FontSlot::MonoSmall, pal.accent);
        push_hit_rad(st, url_r, 15.0, Action::CopyText(drop_snap.url.clone()));

        let bw = (lw - 36.0) * 0.5;
        draw_pill_btn(d, st, RectF::new(b.x + 14.0, b.y + 266.0, bw, 32.0), "Copy Link", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::Caption, Action::CopyText(drop_snap.url.clone()));
        draw_pill_btn(d, st, RectF::new(b.x + 22.0 + bw, b.y + 266.0, bw, 32.0), "Stop", pal.red.with_alpha(0.20), pal.red.with_alpha(0.36), pal.red, FontSlot::Caption, Action::ToggleLanDrop);

        let sub = if drop_snap.total_received > 0 {
            format!("Scan with phone · {} received", drop_snap.total_received)
        } else {
            "Scan with phone camera".into()
        };
        d.draw_text_center(&sub, RectF::new(b.x + 12.0, b.y + 312.0, lw - 24.0, 18.0), FontSlot::Micro, pal.ink_dim);
    } else {
        draw_glyph(d, Glyph::Drop, b.x + lw * 0.5, b.y + 126.0, 28.0, pal.accent);
        d.draw_text_center("PC ↔ Phone", RectF::new(b.x, b.y + 162.0, lw, 22.0), FontSlot::LabelBold, pal.ink);
        d.draw_text_center("Same Wi-Fi, zero cloud", RectF::new(b.x, b.y + 186.0, lw, 18.0), FontSlot::Caption, pal.ink_muted);
        draw_pill_btn(d, st, RectF::new(b.x + 32.0, b.y + 222.0, lw - 64.0, 36.0), "Start Drop", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::BodySemi, Action::ToggleLanDrop);
        if let Some(err) = &drop_snap.error {
            d.draw_text_center(err, RectF::new(b.x + 12.0, b.y + 272.0, lw - 24.0, 24.0), FontSlot::Micro, pal.red);
        } else {
            d.draw_text_center("Or drag files onto Kuro", RectF::new(b.x, b.y + 272.0, lw, 18.0), FontSlot::Micro, pal.ink_dim);
        }
    }

    let rx = b.x + lw + 16.0;
    let rw = b.x + b.w - rx;
    draw_pill_btn(d, st, RectF::new(rx, b.y, 92.0, 32.0), "+ File", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::Caption, Action::PickDropFiles);
    draw_pill_btn(d, st, RectF::new(rx + 100.0, b.y, 88.0, 32.0), "+ Clip", pal.bg_chip, pal.bg_card_hover, pal.ink, FontSlot::Caption, Action::ShareClipboardDrop);
    draw_pill_btn(d, st, RectF::new(rx + 196.0, b.y, 84.0, 32.0), "Folder", pal.bg_chip, pal.bg_card_hover, pal.ink_muted, FontSlot::Caption, Action::OpenDropFolder);
    if !drop_snap.items.is_empty() {
        draw_pill_btn(d, st, RectF::new(rx + rw - 62.0, b.y, 62.0, 32.0), "Clear", pal.bg_chip, pal.red.with_alpha(0.24), pal.ink_muted, FontSlot::Caption, Action::ClearDropItems);
    }

    let clip = RectF::new(rx, b.y + 44.0, rw, b.h - 44.0);
    if drop_snap.items.is_empty() {
        d.fill_rrect(clip, 18.0, pal.bg_card);
        draw_glyph(d, Glyph::Folder, clip.x + clip.w * 0.5, clip.y + clip.h * 0.42, 26.0, pal.ink_dim);
        d.draw_text_center("Drop files here", RectF::new(clip.x, clip.y + clip.h * 0.52, clip.w, 22.0), FontSlot::BodySemi, pal.ink_muted);
        d.draw_text_center("Phone uploads save to Downloads\\KuroDrop", RectF::new(clip.x, clip.y + clip.h * 0.60, clip.w, 18.0), FontSlot::Caption, pal.ink_dim);
    } else {
        d.push_clip(clip);
        let mut iy = clip.y - st.scroll_y;
        for it in &drop_snap.items {
            let rh = 52.0;
            if iy + rh >= clip.y - 2.0 && iy <= clip.y + clip.h + 2.0 {
                let row = RectF::new(clip.x, iy, clip.w, rh);
                d.fill_rrect(row, 14.0, if is_hovered(st, row) { pal.bg_card_hover } else { pal.bg_card });
                let b_col = if it.is_incoming { pal.green } else if it.is_text { pal.purple } else { pal.accent };
                let badge = RectF::new(row.x + 10.0, row.y + 13.0, 44.0, 26.0);
                d.fill_rrect(badge, 9.0, b_col.with_alpha(0.20));
                d.draw_text_center(if it.is_incoming { "IN" } else if it.is_text { "TXT" } else { "FILE" }, badge, FontSlot::Micro, b_col);

                d.draw_text(&it.name, RectF::new(row.x + 64.0, row.y + 7.0, row.w - 160.0, 18.0), FontSlot::BodySemi, pal.ink);
                let meta = if it.is_incoming {
                    format!("{} · From phone", it.size_label)
                } else if it.downloads > 0 {
                    format!("{} · ↓{}", it.size_label, it.downloads)
                } else {
                    format!("{} · Ready", it.size_label)
                };
                d.draw_text(&meta, RectF::new(row.x + 64.0, row.y + 27.0, row.w - 160.0, 16.0), FontSlot::Micro, pal.ink_muted);

                if let Some(p) = &it.path {
                    draw_pill_btn(d, st, RectF::new(row.x + row.w - 88.0, row.y + 13.0, 52.0, 26.0), "Show", pal.bg_chip, pal.accent.with_alpha(0.26), pal.ink, FontSlot::Micro, Action::RevealInExplorer(p.clone()));
                } else if let Some(txt) = &it.text {
                    draw_pill_btn(d, st, RectF::new(row.x + row.w - 88.0, row.y + 13.0, 52.0, 26.0), "Copy", pal.bg_chip, pal.accent.with_alpha(0.26), pal.ink, FontSlot::Micro, Action::CopyText(txt.clone()));
                }
                draw_icon_circle(d, st, RectF::new(row.x + row.w - 30.0, row.y + 15.0, 22.0, 22.0), Glyph::Close, 10.0, false, pal, Action::RemoveDropItem(it.id.clone()));
            }
            iy += rh + 8.0;
        }
        d.pop_clip();
    }
}

// =============================================================================
// AI LIMITS TAB — Clean Smooth-grade Ring Cards
// =============================================================================
fn render_tab_limits(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let summary = if let Some(u) = &st.ai_usage {
        format!("30d ${:.2}  ·  Forecast ${:.0}/mo  ·  Today ${:.2}", u.month_spend_usd, u.month_forecast_usd, u.today_spend_usd)
    } else {
        "Scanning local AI logs...".into()
    };
    d.draw_text(&summary, RectF::new(b.x, b.y + 4.0, b.w - 94.0, 22.0), FontSlot::Caption, pal.ink_muted);
    draw_pill_btn(d, st, RectF::new(b.x + b.w - 84.0, b.y, 84.0, 28.0), "Refresh", pal.bg_chip, pal.bg_card_hover, pal.ink, FontSlot::Caption, Action::RefreshAiUsage);

    let Some(usage) = st.ai_usage.clone() else {
        return;
    };
    let mut y = b.y + 42.0;
    let rh = 72.0;
    for t in usage.tools.iter().take(4) {
        let card = RectF::new(b.x, y, b.w, rh);
        d.fill_rrect(card, 16.0, pal.bg_card);
        let pct5 = t.primary.pct as f32;
        let ring_col = if pct5 >= 85.0 { pal.red } else if pct5 >= 65.0 { pal.amber } else { pal.accent };
        draw_ring_gauge(d, card.x + 36.0, card.y + 36.0, 22.0, 4.5, pct5, &format!("{:.0}%", pct5), ring_col, pal);

        d.draw_text(&t.name, RectF::new(card.x + 72.0, card.y + 14.0, 160.0, 20.0), FontSlot::BodySemi, pal.ink);
        d.draw_text(&t.subtitle, RectF::new(card.x + 72.0, card.y + 36.0, 180.0, 16.0), FontSlot::Micro, pal.ink_muted);

        let bar_x = card.x + 260.0;
        let bar_w = card.w - 368.0;
        d.draw_text(&t.secondary.label, RectF::new(bar_x, card.y + 16.0, 120.0, 16.0), FontSlot::Micro, pal.ink_muted);
        d.draw_text_right(&format!("{:.0}%", t.secondary.pct), RectF::new(bar_x + bar_w - 46.0, card.y + 16.0, 46.0, 16.0), FontSlot::Micro, pal.ink);
        draw_seg_meter(d, RectF::new(bar_x, card.y + 38.0, bar_w, 8.0), t.secondary.pct as f32, 16, pal.accent, pal);

        d.draw_text_right(&format!("${:.2}", t.today_usd), RectF::new(card.x + card.w - 94.0, card.y + 14.0, 78.0, 20.0), FontSlot::BodySemi, pal.ink);
        d.draw_text_right("today", RectF::new(card.x + card.w - 94.0, card.y + 36.0, 78.0, 16.0), FontSlot::Micro, pal.ink_dim);
        y += rh + 10.0;
    }
}

// =============================================================================
// HEALTH TAB
// =============================================================================
fn render_tab_health(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let modes = [
        (HealthMode::Vitals, "Vitals"),
        (HealthMode::Storage, "Storage"),
        (HealthMode::BehindBack, "Privacy"),
    ];
    draw_segmented(d, st, RectF::new(b.x, b.y, 288.0, 32.0), &modes, st.health_mode, pal, Action::SelectHealthMode);

    let (lbl, act) = match st.health_mode {
        HealthMode::Vitals => ("Refresh", Action::RefreshHealth),
        HealthMode::Storage => (if st.storage_scanning { "Scanning..." } else { "Rescan" }, Action::RefreshStorageRadar),
        HealthMode::BehindBack => (if st.behind_scanning { "Scanning..." } else { "Refresh" }, Action::RefreshBehindBack),
    };
    draw_pill_btn(d, st, RectF::new(b.x + b.w - 88.0, b.y + 1.0, 88.0, 30.0), lbl, pal.bg_chip, pal.bg_card_hover, pal.ink, FontSlot::Caption, act);

    let sub_b = RectF::new(b.x, b.y + 44.0, b.w, b.h - 44.0);
    match st.health_mode {
        HealthMode::Vitals => render_health_vitals(d, st, sub_b, pal),
        HealthMode::Storage => render_health_storage(d, st, sub_b, pal),
        HealthMode::BehindBack => render_health_behind_back(d, st, sub_b, pal),
    }
}

fn render_health_vitals(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let (status, summary, disk_pct) = if let Some(h) = &st.health {
        let dp = if h.disk_c_total_gb > 0.1 {
            ((h.disk_c_total_gb - h.disk_c_free_gb) / h.disk_c_total_gb * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        (h.headline.clone(), h.suggestion.clone(), dp)
    } else {
        ("Checking...".into(), "Reading live system vitals".into(), 0.0)
    };
    let banner = RectF::new(b.x, b.y, b.w, 48.0);
    d.fill_rrect(banner, 14.0, pal.bg_card);
    d.draw_text(&status, RectF::new(banner.x + 14.0, banner.y + 6.0, banner.w - 134.0, 18.0), FontSlot::BodySemi, pal.ink);
    d.draw_text(&summary, RectF::new(banner.x + 14.0, banner.y + 25.0, banner.w - 134.0, 16.0), FontSlot::Micro, pal.ink_muted);
    draw_pill_btn(d, st, RectF::new(banner.x + banner.w - 110.0, banner.y + 10.0, 98.0, 28.0), "Task Mgr", pal.bg_chip, pal.bg_card_hover, pal.ink, FontSlot::Micro, Action::OpenExternal("taskmgr.exe".into()));

    let gw = (b.w - 20.0) / 3.0;
    let gy = b.y + 60.0;
    let gh = 114.0;
    let cpu = st.vitals.cpu_pct;
    let mem = st.vitals.mem_pct;
    for i in 0..3 {
        d.fill_rrect(RectF::new(b.x + i as f32 * (gw + 10.0), gy, gw, gh), 16.0, pal.bg_card);
    }
    draw_arc_gauge(
        d,
        b.x + gw * 0.5,
        gy + 58.0,
        42.0,
        cpu,
        &format!("{:.0}%", cpu),
        "CPU",
        &format!("↓{:.0} ↑{:.0} KB/s", st.vitals.net_rx_kbps, st.vitals.net_tx_kbps),
        if cpu > 80.0 { pal.red } else if cpu > 55.0 { pal.amber } else { pal.accent },
        pal,
    );
    draw_arc_gauge(
        d,
        b.x + gw + 10.0 + gw * 0.5,
        gy + 58.0,
        42.0,
        mem,
        &format!("{:.0}%", mem),
        "Memory",
        &format!("{:.1}/{:.0} GB", st.vitals.mem_used_gb, st.vitals.mem_total_gb),
        if mem > 85.0 { pal.red } else if mem > 70.0 { pal.amber } else { pal.accent },
        pal,
    );
    draw_arc_gauge(
        d,
        b.x + (gw + 10.0) * 2.0 + gw * 0.5,
        gy + 58.0,
        42.0,
        disk_pct,
        &format!("{:.0}%", disk_pct),
        "C: Drive",
        "Storage",
        if disk_pct > 90.0 { pal.red } else { pal.green },
        pal,
    );

    let by = gy + gh + 14.0;
    let bh = b.y + b.h - by;
    let lw = b.w * 0.55;
    let lc = RectF::new(b.x, by, lw, bh);
    d.fill_rrect(lc, 16.0, pal.bg_card);
    d.draw_text("Heavy Apps", RectF::new(lc.x + 14.0, lc.y + 12.0, 140.0, 18.0), FontSlot::BodySemi, pal.ink);
    if let Some(h) = st.health.clone() {
        for (i, c) in h.top_mem.iter().take(3).enumerate() {
            let ry = lc.y + 38.0 + i as f32 * 34.0;
            d.draw_text(&c.name, RectF::new(lc.x + 14.0, ry + 3.0, 140.0, 18.0), FontSlot::Caption, pal.ink);
            d.draw_text_right(&format!("{:.0} MB · {:.0}%", c.mem_mb, c.cpu_pct), RectF::new(lc.x + 156.0, ry + 3.0, lc.w - 230.0, 18.0), FontSlot::Micro, pal.ink_muted);
            draw_pill_btn(d, st, RectF::new(lc.x + lc.w - 64.0, ry, 52.0, 24.0), "End", pal.red.with_alpha(0.18), pal.red.with_alpha(0.35), pal.red, FontSlot::Micro, Action::EndAppProcess(c.name.clone()));
        }
    }

    let rx = b.x + lw + 12.0;
    let rw = b.x + b.w - rx;
    let rc = RectF::new(rx, by, rw, bh);
    d.fill_rrect(rc, 16.0, pal.bg_card);
    d.draw_text("Controls", RectF::new(rc.x + 14.0, rc.y + 12.0, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    draw_pill_btn(
        d,
        st,
        RectF::new(rc.x + 14.0, rc.y + 38.0, rc.w - 28.0, 32.0),
        if st.mic.muted { "Mic: Muted" } else { "Mic: Live" },
        if st.mic.muted { pal.red.with_alpha(0.24) } else { pal.green.with_alpha(0.20) },
        pal.bg_card_hover,
        if st.mic.muted { pal.red } else { pal.green },
        FontSlot::Caption,
        Action::ToggleMic,
    );
    d.draw_text("Keep Awake", RectF::new(rc.x + 14.0, rc.y + 80.0, 120.0, 16.0), FontSlot::Micro, pal.ink_muted);
    let cm = [("off", "Off"), ("30m", "30m"), ("2h", "2h"), ("indefinite", "∞")];
    let cur_c = match st.caffeine.mode.as_str() {
        "30m" => "30m",
        "2h" => "2h",
        "indefinite" => "indefinite",
        _ => "off",
    };
    draw_segmented(d, st, RectF::new(rc.x + 14.0, rc.y + 100.0, rc.w - 28.0, 30.0), &cm, cur_c, pal, |m| Action::SetCaffeine(m.into()));
}

fn render_health_storage(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let Some(rep) = st.storage_radar.clone() else {
        d.draw_text_center("Scanning user folders...", b, FontSlot::Caption, pal.ink_muted);
        return;
    };
    d.draw_text(
        &format!("Scanned {:.2} GB  ·  {} large files  ·  Reclaimable {}", rep.scanned_gb, rep.large_files.len(), fmt_size_mb(rep.reclaimable_mb)),
        RectF::new(b.x, b.y, b.w, 18.0),
        FontSlot::Micro,
        pal.ink_muted,
    );
    let lw = (b.w - 14.0) * 0.48;
    let lc = RectF::new(b.x, b.y + 26.0, lw, b.h - 26.0);
    d.fill_rrect(lc, 16.0, pal.bg_card);
    d.draw_text("Heavy Folders", RectF::new(lc.x + 14.0, lc.y + 12.0, 140.0, 18.0), FontSlot::BodySemi, pal.ink);
    let max_mb = rep.folders.first().map(|f| f.size_mb).unwrap_or(1.0).max(1.0);
    for (i, f) in rep.folders.iter().take(5).enumerate() {
        let y = lc.y + 40.0 + i as f32 * 44.0;
        let iw = lc.w - 28.0;
        d.draw_text(&f.name, RectF::new(lc.x + 14.0, y, iw - 78.0, 18.0), FontSlot::Caption, pal.ink);
        d.draw_text_right(&fmt_size_mb(f.size_mb), RectF::new(lc.x + 14.0 + iw - 74.0, y, 74.0, 18.0), FontSlot::Micro, pal.accent);
        let pct = (f.size_mb / max_mb) as f32;
        d.fill_rrect(RectF::new(lc.x + 14.0, y + 22.0, iw, 6.0), 3.0, pal.track);
        d.fill_rrect(RectF::new(lc.x + 14.0, y + 22.0, iw * pct, 6.0), 3.0, pal.accent);
        push_hit(st, RectF::new(lc.x + 10.0, y - 2.0, lc.w - 20.0, 34.0), Action::OpenExternal(f.path.clone()));
    }

    let rx = b.x + lw + 14.0;
    let rc = RectF::new(rx, b.y + 26.0, b.w - lw - 14.0, b.h - 26.0);
    d.fill_rrect(rc, 16.0, pal.bg_card);
    d.draw_text("Largest Files", RectF::new(rc.x + 14.0, rc.y + 12.0, 140.0, 18.0), FontSlot::BodySemi, pal.ink);
    if rep.large_files.is_empty() {
        d.draw_text("No files over 20 MB", RectF::new(rc.x + 14.0, rc.y + 44.0, rc.w - 28.0, 18.0), FontSlot::Caption, pal.ink_dim);
    } else {
        for (i, lf) in rep.large_files.iter().take(6).enumerate() {
            let y = rc.y + 40.0 + i as f32 * 36.0;
            let rr = RectF::new(rc.x + 10.0, y, rc.w - 20.0, 30.0);
            if is_hovered(st, rr) {
                d.fill_rrect(rr, 9.0, pal.bg_card_hover);
            }
            d.draw_text(&lf.name, RectF::new(rr.x + 8.0, y + 6.0, rr.w - 82.0, 18.0), FontSlot::Caption, pal.ink);
            d.draw_text_right(&fmt_size_mb(lf.size_mb), RectF::new(rr.x + rr.w - 72.0, y + 6.0, 64.0, 18.0), FontSlot::Micro, pal.amber);
            push_hit_rad(st, rr, 9.0, Action::RevealInExplorer(lf.path.clone()));
        }
    }
}

fn render_health_behind_back(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let Some(rep) = st.behind_back.clone() else {
        d.draw_text_center("Auditing privacy & network...", b, FontSlot::Caption, pal.ink_muted);
        return;
    };
    let lw = (b.w - 14.0) * 0.49;
    let rx = b.x + lw + 14.0;
    let rw = b.w - lw - 14.0;
    let top_h = (b.h - 14.0) * 0.52;
    let bot_y = b.y + top_h + 14.0;
    let bot_h = b.h - top_h - 14.0;

    let c1 = RectF::new(b.x, b.y, lw, top_h);
    d.fill_rrect(c1, 16.0, pal.bg_card);
    d.draw_text("Mic & Camera Access", RectF::new(c1.x + 14.0, c1.y + 12.0, 180.0, 18.0), FontSlot::BodySemi, pal.ink);
    if rep.timeline.is_empty() {
        d.draw_text("No recent mic or cam use", RectF::new(c1.x + 14.0, c1.y + 40.0, c1.w - 28.0, 18.0), FontSlot::Caption, pal.ink_dim);
    } else {
        for (i, ev) in rep.timeline.iter().take(4).enumerate() {
            let y = c1.y + 38.0 + i as f32 * 28.0;
            let col = if ev.active_now { pal.red } else if ev.device == "Camera" { pal.green } else { pal.amber };
            d.fill_circle(c1.x + 20.0, y + 10.0, 3.4, col);
            d.draw_text(&format!("{} · {}", ev.device, ev.app), RectF::new(c1.x + 32.0, y + 1.0, c1.w - 104.0, 18.0), FontSlot::Caption, pal.ink);
            d.draw_text_right(&ev.ago_text, RectF::new(c1.x + c1.w - 72.0, y + 1.0, 58.0, 18.0), FontSlot::Micro, col);
        }
    }

    let c2 = RectF::new(b.x, bot_y, lw, bot_h);
    d.fill_rrect(c2, 16.0, pal.bg_card);
    d.draw_text("Sleep Blockers", RectF::new(c2.x + 14.0, c2.y + 12.0, 150.0, 18.0), FontSlot::BodySemi, pal.ink);
    if rep.wake_blockers.is_empty() {
        d.draw_text("Nothing blocking sleep", RectF::new(c2.x + 14.0, c2.y + 40.0, c2.w - 28.0, 18.0), FontSlot::Caption, pal.ink_dim);
    } else {
        for (i, wb) in rep.wake_blockers.iter().take(3).enumerate() {
            d.draw_text(&format!("{} — {}", wb.app, wb.reason), RectF::new(c2.x + 14.0, c2.y + 38.0 + i as f32 * 24.0, c2.w - 28.0, 18.0), FontSlot::Micro, pal.amber);
        }
    }

    let c3 = RectF::new(rx, b.y, rw, top_h);
    d.fill_rrect(c3, 16.0, pal.bg_card);
    d.draw_text("Network Connections", RectF::new(c3.x + 14.0, c3.y + 12.0, 180.0, 18.0), FontSlot::BodySemi, pal.ink);
    if rep.net_talkers.is_empty() {
        d.draw_text("No external TCP connections", RectF::new(c3.x + 14.0, c3.y + 40.0, c3.w - 28.0, 18.0), FontSlot::Caption, pal.ink_dim);
    } else {
        for (i, nt) in rep.net_talkers.iter().take(4).enumerate() {
            let y = c3.y + 38.0 + i as f32 * 28.0;
            d.draw_text(&nt.app, RectF::new(c3.x + 14.0, y + 1.0, c3.w - 92.0, 18.0), FontSlot::Caption, pal.ink);
            d.draw_text_right(&format!("{} conn", nt.conns), RectF::new(c3.x + c3.w - 76.0, y + 1.0, 62.0, 18.0), FontSlot::Micro, pal.accent);
        }
    }

    let c4 = RectF::new(rx, bot_y, rw, bot_h);
    d.fill_rrect(c4, 16.0, pal.bg_card);
    d.draw_text(&format!("Startup ({})", rep.startup_apps.len()), RectF::new(c4.x + 14.0, c4.y + 12.0, 130.0, 18.0), FontSlot::BodySemi, pal.ink);
    draw_pill_btn(d, st, RectF::new(c4.x + c4.w - 86.0, c4.y + 10.0, 72.0, 24.0), "Manage", pal.bg_chip, pal.bg_card_hover, pal.ink_muted, FontSlot::Micro, Action::OpenExternal("ms-settings:startupapps".into()));
    for (i, sa) in rep.startup_apps.iter().take(3).enumerate() {
        d.draw_text(&sa.name, RectF::new(c4.x + 14.0, c4.y + 40.0 + i as f32 * 24.0, c4.w - 28.0, 18.0), FontSlot::Micro, pal.ink_muted);
    }
}

// =============================================================================
// WORKSPACES TAB
// =============================================================================
fn render_tab_workspaces(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    d.draw_text("Snap Windows", RectF::new(b.x, b.y, 140.0, 18.0), FontSlot::BodySemi, pal.ink);
    let layouts: &[(&str, &str)] = &[
        ("split50", "50 / 50"),
        ("split65", "65 / 35"),
        ("focus", "Focus"),
        ("tri", "Tri-Pane"),
        ("grid", "2 × 2"),
    ];
    let lw = (b.w - 32.0) / layouts.len() as f32;
    for (i, &(id, lbl)) in layouts.iter().enumerate() {
        draw_pill_btn(d, st, RectF::new(b.x + i as f32 * (lw + 8.0), b.y + 24.0, lw, 34.0), lbl, pal.bg_card, pal.accent.with_alpha(0.28), pal.ink, FontSlot::Caption, Action::ApplySmartLayout(id));
    }

    let my = b.y + 72.0;
    let mh = b.y + b.h - my;
    let col_w = (b.w - 14.0) * 0.5;

    let lc = RectF::new(b.x, my, col_w, mh);
    d.fill_rrect(lc, 16.0, pal.bg_card);
    let focused = st.focus == FocusInput::WorkspaceName;
    let nr = RectF::new(lc.x + 12.0, lc.y + 12.0, lc.w - 88.0, 32.0);
    d.fill_rrect(nr, 12.0, pal.well);
    if focused {
        d.stroke_rrect(nr, 12.0, 1.2, pal.accent);
    }
    let name_txt = if st.ws_name_input.is_empty() {
        if focused { "|" } else { "Workspace name..." }
    } else {
        st.ws_name_input.as_str()
    };
    d.draw_text(name_txt, RectF::new(nr.x + 12.0, nr.y, nr.w - 18.0, nr.h), FontSlot::Caption, if st.ws_name_input.is_empty() { pal.ink_dim } else { pal.ink });
    push_hit_rad(st, nr, 12.0, Action::FocusInput(FocusInput::WorkspaceName));
    draw_pill_btn(d, st, RectF::new(lc.x + lc.w - 70.0, lc.y + 12.0, 58.0, 32.0), "Save", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::Caption, Action::SaveWorkspace);

    let ws_list = st.workspaces.clone();
    if ws_list.is_empty() {
        d.draw_text("No saved layouts yet", RectF::new(lc.x + 14.0, lc.y + 58.0, lc.w - 28.0, 18.0), FontSlot::Caption, pal.ink_dim);
    } else {
        for (i, w) in ws_list.iter().take(5).enumerate() {
            let wy = lc.y + 54.0 + i as f32 * 40.0;
            let wr = RectF::new(lc.x + 12.0, wy, lc.w - 24.0, 34.0);
            d.fill_rrect(wr, 11.0, if is_hovered(st, wr) { pal.bg_card_hover } else { pal.well });
            d.draw_text(&format!("{} ({})", w.name, w.windows.len()), RectF::new(wr.x + 12.0, wy + 7.0, wr.w - 94.0, 18.0), FontSlot::Caption, pal.ink);
            draw_pill_btn(d, st, RectF::new(wr.x + wr.w - 86.0, wy + 5.0, 54.0, 24.0), "Open", pal.green.with_alpha(0.20), pal.green.with_alpha(0.36), pal.green, FontSlot::Micro, Action::RestoreWorkspace(w.name.clone()));
            draw_icon_circle(d, st, RectF::new(wr.x + wr.w - 26.0, wy + 6.0, 22.0, 22.0), Glyph::Close, 9.5, false, pal, Action::DeleteWorkspace(w.name.clone()));
        }
    }

    let rc = RectF::new(b.x + col_w + 14.0, my, col_w, mh);
    d.fill_rrect(rc, 16.0, pal.bg_card);
    d.draw_text("Dev Servers", RectF::new(rc.x + 14.0, rc.y + 14.0, 120.0, 20.0), FontSlot::BodySemi, pal.ink);
    draw_pill_btn(d, st, RectF::new(rc.x + rc.w - 84.0, rc.y + 12.0, 72.0, 26.0), "Refresh", pal.bg_chip, pal.bg_card_hover, pal.ink_muted, FontSlot::Micro, Action::RefreshServers);
    let servers = st.servers.clone();
    if servers.is_empty() {
        d.draw_text("No local ports listening", RectF::new(rc.x + 14.0, rc.y + 48.0, rc.w - 28.0, 18.0), FontSlot::Caption, pal.ink_dim);
    } else {
        for (i, srv) in servers.iter().take(4).enumerate() {
            let sy = rc.y + 48.0 + i as f32 * 36.0;
            d.draw_text(&format!(":{} · {}", srv.port, srv.process), RectF::new(rc.x + 14.0, sy + 5.0, rc.w - 134.0, 18.0), FontSlot::MonoSmall, pal.ink);
            draw_pill_btn(d, st, RectF::new(rc.x + rc.w - 116.0, sy + 2.0, 50.0, 24.0), "Open", pal.accent.with_alpha(0.22), pal.accent.with_alpha(0.36), pal.accent, FontSlot::Micro, Action::OpenExternal(srv.url.clone()));
            draw_pill_btn(d, st, RectF::new(rc.x + rc.w - 60.0, sy + 2.0, 48.0, 24.0), "Kill", pal.red.with_alpha(0.18), pal.red.with_alpha(0.34), pal.red, FontSlot::Micro, Action::KillDevServer(srv.pid));
        }
    }

    let cy = rc.y + rc.h - 68.0;
    draw_hairline(d, rc.x + 14.0, cy - 8.0, rc.x + rc.w - 14.0, cy - 8.0, pal);
    d.draw_text("Quick Commands", RectF::new(rc.x + 14.0, cy, 140.0, 16.0), FontSlot::Micro, pal.ink_muted);
    let cmds = st.prefs.saved_commands.clone();
    let cw = (rc.w - 40.0) / 3.0;
    for (i, (name, cmd)) in cmds.iter().take(3).enumerate() {
        draw_pill_btn(d, st, RectF::new(rc.x + 14.0 + i as f32 * (cw + 6.0), cy + 22.0, cw, 30.0), name, pal.bg_chip, pal.accent.with_alpha(0.28), pal.ink, FontSlot::Micro, Action::RunSavedCmd(cmd.clone()));
    }
}

// =============================================================================
// SUBVIEWS — Search, Audio/Mixer, Wi-Fi, Bluetooth, Settings
// =============================================================================
fn draw_sub_header(d: &D2dRenderer, st: &mut UiState, b: RectF, back_lbl: &str, back_act: Action, title: &str, pal: &Palette) {
    let clean = back_lbl.trim_start_matches('←').trim();
    draw_back_pill(d, st, RectF::new(b.x, b.y, 82.0, 28.0), clean, pal, back_act);
    d.draw_text_center(title, RectF::new(b.x + 90.0, b.y, b.w - 180.0, 28.0), FontSlot::BodySemi, pal.ink);
    draw_icon_circle(d, st, RectF::new(b.x + b.w - 28.0, b.y, 28.0, 28.0), Glyph::Close, 11.5, false, pal, Action::CollapseDormant);
}

fn render_sub_search(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    let sr = RectF::new(b.x, b.y, b.w - 38.0, 44.0);
    d.fill_rrect(sr, 14.0, pal.well);
    d.stroke_rrect(sr, 14.0, 1.2, pal.accent);
    draw_glyph(d, Glyph::Search, sr.x + 20.0, sr.y + 22.0, 15.0, pal.accent);
    let txt = if st.search_query.is_empty() { "Search apps, files, or calculate (e.g. 14 * 28)..." } else { st.search_query.as_str() };
    d.draw_text(txt, RectF::new(sr.x + 42.0, sr.y, sr.w - 54.0, sr.h), FontSlot::Body, if st.search_query.is_empty() { pal.ink_dim } else { pal.ink });
    push_hit_rad(st, sr, 14.0, Action::FocusInput(FocusInput::Search));
    draw_icon_circle(d, st, RectF::new(b.x + b.w - 30.0, b.y + 7.0, 30.0, 30.0), Glyph::Close, 12.0, false, pal, Action::ToggleSubView(SubView::Search));

    let filters = [("all", "All"), ("apps", "Apps"), ("files", "Files")];
    let cur_f = match st.search_filter.as_str() {
        "apps" => "apps",
        "files" => "files",
        _ => "all",
    };
    draw_segmented(d, st, RectF::new(b.x, b.y + 54.0, 232.0, 30.0), &filters, cur_f, pal, Action::SetSearchFilter);

    let mut y = b.y + 96.0;
    if let Some(calc) = eval_quick_calc(&st.search_query) {
        let cr = RectF::new(b.x, y, b.w, 44.0);
        d.fill_rrect(cr, 14.0, pal.accent.with_alpha(0.20));
        d.draw_text(&format!("= {}", calc), RectF::new(cr.x + 16.0, cr.y, cr.w - 94.0, cr.h), FontSlot::Title, pal.ink);
        draw_pill_btn(d, st, RectF::new(cr.x + cr.w - 76.0, cr.y + 8.0, 64.0, 28.0), "Copy", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::Micro, Action::CopyText(calc));
        y += 54.0;
    }

    let hits = st.search_hits.clone();
    if st.search_selected >= hits.len() {
        st.search_selected = hits.len().saturating_sub(1);
    }
    for (idx, hit) in hits.iter().take(6).enumerate() {
        if y + 38.0 > b.y + b.h - 24.0 {
            break;
        }
        let hr = RectF::new(b.x, y, b.w, 38.0);
        let sel = idx == st.search_selected;
        d.fill_rrect(hr, 12.0, if sel || is_hovered(st, hr) { pal.bg_card_hover } else { pal.bg_card });
        if sel {
            d.stroke_rrect(hr, 12.0, 1.3, pal.accent);
        }
        d.draw_text(&hit.name, RectF::new(hr.x + 14.0, hr.y + 8.0, 240.0, 20.0), FontSlot::BodySemi, pal.ink);
        d.draw_text_right(&hit.path, RectF::new(hr.x + 260.0, hr.y + 9.0, hr.w - 274.0, 18.0), FontSlot::Micro, pal.ink_dim);
        push_hit_rad(st, hr, 12.0, Action::OpenExternal(hit.path.clone()));
        y += 44.0;
    }

    let fy = b.y + b.h - 20.0;
    let kx = draw_keycap(d, b.x, fy, "↑↓", "Choose", pal);
    let kx = draw_keycap(d, kx, fy, "Enter", "Open", pal);
    let _ = draw_keycap(d, kx, fy, "Esc", "Close", pal);
}

fn render_sub_volume(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    draw_sub_header(d, st, b, "←  Quick", Action::ToggleSubView(SubView::Quick), "Sound & Mixer", pal);

    let y0 = b.y + 42.0;
    draw_icon_circle(
        d,
        st,
        RectF::new(b.x, y0, 36.0, 36.0),
        if st.volume.muted { Glyph::SpeakerMute } else { Glyph::Speaker },
        15.0,
        st.volume.muted,
        pal,
        Action::ToggleMute,
    );
    draw_pill_slider(
        d,
        st,
        RectF::new(b.x + 44.0, y0, b.w - 44.0, 36.0),
        if st.volume.muted { 0.0 } else { st.volume.level as f32 },
        if st.volume.muted { Glyph::SpeakerMute } else { Glyph::Speaker },
        pal.accent,
        pal,
        Action::SetVolume(st.volume.level),
    );
    draw_pill_slider(d, st, RectF::new(b.x, y0 + 46.0, b.w, 36.0), st.brightness as f32, Glyph::Sun, pal.amber, pal, Action::SetBrightness(st.brightness));

    let my = y0 + 96.0;
    let mh = b.y + b.h - my;
    let cw = (b.w - 14.0) * 0.5;

    let lc = RectF::new(b.x, my, cw, mh);
    d.fill_rrect(lc, 16.0, pal.bg_card);
    d.draw_text("Output", RectF::new(lc.x + 14.0, lc.y + 12.0, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    let mut oy = lc.y + 38.0;
    for dev in st.outputs.clone().iter().take(3) {
        draw_pill_btn(
            d,
            st,
            RectF::new(lc.x + 12.0, oy, lc.w - 24.0, 28.0),
            &dev.name,
            if dev.is_default { pal.accent } else { pal.well },
            pal.bg_card_hover,
            if dev.is_default { pal.on_accent } else { pal.ink_muted },
            FontSlot::Micro,
            Action::SetAudioOutput(dev.id.clone()),
        );
        oy += 34.0;
    }
    d.draw_text("Input", RectF::new(lc.x + 14.0, oy + 6.0, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    oy += 30.0;
    for dev in st.inputs.clone().iter().take(2) {
        if oy + 28.0 > lc.y + lc.h - 6.0 {
            break;
        }
        draw_pill_btn(
            d,
            st,
            RectF::new(lc.x + 12.0, oy, lc.w - 24.0, 28.0),
            &dev.name,
            if dev.is_default { pal.green.with_alpha(0.24) } else { pal.well },
            pal.bg_card_hover,
            if dev.is_default { pal.ink } else { pal.ink_muted },
            FontSlot::Micro,
            Action::SetAudioInput(dev.id.clone()),
        );
        oy += 34.0;
    }

    let rc = RectF::new(b.x + cw + 14.0, my, cw, mh);
    d.fill_rrect(rc, 16.0, pal.bg_card);
    d.draw_text("Display", RectF::new(rc.x + 14.0, rc.y + 12.0, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    let dm = [("internal", "PC"), ("clone", "Mirror"), ("extend", "Extend"), ("external", "2nd")];
    let dw = (rc.w - 42.0) / 4.0;
    for (i, &(m, lbl)) in dm.iter().enumerate() {
        draw_pill_btn(d, st, RectF::new(rc.x + 12.0 + i as f32 * (dw + 6.0), rc.y + 38.0, dw, 28.0), lbl, pal.well, pal.accent.with_alpha(0.28), pal.ink, FontSlot::Micro, Action::SwitchDisplay(m));
    }

    d.draw_text("App Mixer", RectF::new(rc.x + 14.0, rc.y + 80.0, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    let mut ay = rc.y + 106.0;
    let sessions = st.app_sessions.clone();
    if sessions.is_empty() {
        d.draw_text("No active audio apps", RectF::new(rc.x + 14.0, ay, rc.w - 28.0, 18.0), FontSlot::Caption, pal.ink_dim);
    } else {
        for s in sessions.iter().take(4) {
            if ay + 34.0 > rc.y + rc.h - 6.0 {
                break;
            }
            d.draw_text(&s.name, RectF::new(rc.x + 14.0, ay + 4.0, 74.0, 20.0), FontSlot::Micro, pal.ink);
            draw_pill_slider(d, st, RectF::new(rc.x + 92.0, ay, rc.w - 104.0, 28.0), s.level as f32, Glyph::Speaker, pal.accent, pal, Action::SetAppVolume { pid: s.pid, level: s.level });
            ay += 36.0;
        }
    }
}

fn render_sub_wifi(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    draw_sub_header(d, st, b, "←  Quick", Action::ToggleSubView(SubView::Quick), "Wi-Fi", pal);
    let c = RectF::new(b.x, b.y + 44.0, b.w, b.h - 44.0);
    d.fill_rrect(c, 18.0, pal.bg_card);
    draw_glyph(d, Glyph::Wifi, c.x + 34.0, c.y + 42.0, 24.0, if st.wifi.connected { pal.accent } else { pal.ink_dim });
    let title = if st.wifi.connected { st.wifi.ssid.clone() } else { "Disconnected".into() };
    d.draw_text(&title, RectF::new(c.x + 64.0, c.y + 22.0, c.w - 84.0, 24.0), FontSlot::Title, pal.ink);
    d.draw_text(&format!("Signal {}%", st.wifi.signal_pct), RectF::new(c.x + 64.0, c.y + 48.0, 180.0, 18.0), FontSlot::Caption, pal.ink_muted);
    draw_seg_meter(d, RectF::new(c.x + 24.0, c.y + 84.0, c.w - 48.0, 10.0), st.wifi.signal_pct as f32, 18, pal.accent, pal);
    draw_pill_btn(d, st, RectF::new(c.x + 24.0, c.y + 118.0, 152.0, 34.0), "Wi-Fi Settings", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::Caption, Action::OpenExternal("ms-settings:network-wifi".into()));
    if st.wifi.connected {
        draw_pill_btn(d, st, RectF::new(c.x + 186.0, c.y + 118.0, 112.0, 34.0), "Disconnect", pal.red.with_alpha(0.20), pal.red.with_alpha(0.36), pal.red, FontSlot::Caption, Action::DisconnectWifi);
    }
}

fn render_sub_bt(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    draw_sub_header(d, st, b, "←  Quick", Action::ToggleSubView(SubView::Quick), "Bluetooth", pal);
    draw_pill_btn(d, st, RectF::new(b.x, b.y + 42.0, 160.0, 30.0), "Bluetooth Settings", pal.accent, pal.accent.mix(Rgba::WHITE, 0.12), pal.on_accent, FontSlot::Caption, Action::OpenExternal("ms-settings:bluetooth".into()));
    let bts = st.bt_batteries.clone();
    if bts.is_empty() {
        draw_glyph(d, Glyph::Bluetooth, b.x + b.w * 0.5, b.y + 148.0, 26.0, pal.ink_dim);
        d.draw_text_center("No Bluetooth battery devices reported", RectF::new(b.x, b.y + 178.0, b.w, 22.0), FontSlot::Caption, pal.ink_dim);
        return;
    }
    let mut y = b.y + 84.0;
    for dev in bts.iter().take(4) {
        let cr = RectF::new(b.x, y, b.w, 48.0);
        d.fill_rrect(cr, 14.0, pal.bg_card);
        draw_glyph(d, Glyph::Bluetooth, cr.x + 22.0, cr.y + 24.0, 15.0, pal.accent);
        d.draw_text(&dev.name, RectF::new(cr.x + 42.0, cr.y + 14.0, cr.w - 196.0, 20.0), FontSlot::BodySemi, pal.ink);
        let col = if dev.battery <= 20 { pal.red } else { pal.green };
        draw_seg_meter(d, RectF::new(cr.x + cr.w - 150.0, cr.y + 20.0, 88.0, 8.0), dev.battery as f32, 10, col, pal);
        d.draw_text_right(&format!("{}%", dev.battery), RectF::new(cr.x + cr.w - 54.0, cr.y + 14.0, 40.0, 20.0), FontSlot::BodySemi, col);
        y += 56.0;
    }
}

fn render_sub_settings(d: &mut D2dRenderer, st: &mut UiState, b: RectF, pal: &Palette) {
    draw_sub_header(d, st, b, "←  Home", Action::ToggleSubView(SubView::Settings), "Settings", pal);

    let y0 = b.y + 42.0;
    let lw = 316.0;
    let rx = b.x + lw + 20.0;
    let rw = b.x + b.w - rx;

    // Row 1: Appearance + Glass Opacity Thick Pill Slider
    d.draw_text("Appearance", RectF::new(b.x, y0, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    let themes = [
        (SurfaceTheme::Glass, "Dark Glass"),
        (SurfaceTheme::Light, "Light Glass"),
        (SurfaceTheme::Obsidian, "Obsidian"),
    ];
    draw_segmented(d, st, RectF::new(b.x, y0 + 24.0, lw, 34.0), &themes, st.prefs.theme, pal, Action::SetTheme);

    d.draw_text("Glass Body", RectF::new(rx, y0, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    let tint_pct = (st.prefs.glass_tint * 100.0).round().clamp(0.0, 100.0);
    draw_pill_slider(d, st, RectF::new(rx, y0 + 24.0, rw, 34.0), tint_pct, Glyph::Sparkle, pal.accent, pal, Action::SetGlassTint(tint_pct as u8));

    // Row 2: Accent (Auto Wallpaper + Curated Swatches) & Motion Style/Speed
    let y2 = y0 + 72.0;
    d.draw_text("Accent Colour", RectF::new(b.x, y2, 140.0, 18.0), FontSlot::BodySemi, pal.ink);
    let auto_on = st.prefs.manual_accent.is_none();
    draw_pill_btn(
        d,
        st,
        RectF::new(b.x, y2 + 24.0, 108.0, 30.0),
        "Wallpaper",
        if auto_on { pal.accent } else { pal.bg_chip },
        pal.accent.mix(Rgba::WHITE, 0.12),
        if auto_on { pal.on_accent } else { pal.ink_muted },
        FontSlot::Micro,
        Action::SetAccentOverride(None),
    );
    let swatches: &[[u8; 3]] = &[
        [139, 124, 246], // Violet
        [56, 189, 248],  // Sky
        [52, 211, 153],  // Mint
        [251, 146, 60],  // Warm Amber
        [244, 114, 182], // Rose
    ];
    for (i, &rgb) in swatches.iter().enumerate() {
        let sx = b.x + 118.0 + i as f32 * 36.0;
        let sr = RectF::new(sx, y2 + 25.0, 28.0, 28.0);
        let col = Rgba::from_rgb(rgb[0], rgb[1], rgb[2], 1.0);
        d.fill_circle(sr.x + 14.0, sr.y + 14.0, 12.0, col);
        if st.prefs.manual_accent == Some(rgb) {
            d.stroke_circle(sr.x + 14.0, sr.y + 14.0, 14.0, 1.8, pal.ink);
        }
        push_hit_rad(st, sr, 14.0, Action::SetAccentOverride(Some(rgb)));
    }

    d.draw_text("Motion", RectF::new(rx, y2, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    let m_styles = [(MotionStyle::Springy, "Springy"), (MotionStyle::Calm, "Calm")];
    draw_segmented(d, st, RectF::new(rx, y2 + 24.0, 134.0, 30.0), &m_styles, st.prefs.motion_style, pal, Action::SetMotionStyle);
    let m_speeds = [
        (MotionSpeed::Relaxed, "Slow"),
        (MotionSpeed::Normal, "Std"),
        (MotionSpeed::Snappy, "Fast"),
    ];
    draw_segmented(d, st, RectF::new(rx + 142.0, y2 + 24.0, rw - 142.0, 30.0), &m_speeds, st.prefs.motion_speed, pal, Action::SetMotionSpeed);

    // Row 3: Idle Shape & Position
    let y3 = y2 + 68.0;
    d.draw_text("Idle Shape", RectF::new(b.x, y3, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    let styles = [(IdleStyle::SlimBar, "Slim"), (IdleStyle::Notch, "Notch"), (IdleStyle::Island, "Island")];
    draw_segmented(d, st, RectF::new(b.x, y3 + 24.0, lw, 30.0), &styles, st.prefs.idle_style, pal, Action::SetIdleStyle);

    d.draw_text("Position", RectF::new(rx, y3, 120.0, 18.0), FontSlot::BodySemi, pal.ink);
    let positions = [(BarPosition::Center, "Center"), (BarPosition::Right, "Right"), (BarPosition::Left, "Left")];
    draw_segmented(d, st, RectF::new(rx, y3 + 24.0, rw, 30.0), &positions, st.prefs.position, pal, Action::SetPosition);

    // Row 4: Switches (3x2)
    let y4 = y3 + 70.0;
    let tw = (b.w - 20.0) / 3.0;
    draw_toggle_row(d, st, RectF::new(b.x, y4, tw, 36.0), "Hover Peek", st.prefs.hover_to_peek, pal, Action::ToggleHoverPeek);
    draw_toggle_row(d, st, RectF::new(b.x + tw + 10.0, y4, tw, 36.0), "10s Auto-Tuck", st.prefs.auto_retract_10s, pal, Action::ToggleAutoRetract);
    draw_toggle_row(d, st, RectF::new(b.x + (tw + 10.0) * 2.0, y4, tw, 36.0), "Live Pulses", st.prefs.live_pulses, pal, Action::ToggleLivePulses);

    let y5 = y4 + 44.0;
    draw_toggle_row(d, st, RectF::new(b.x, y5, tw, 36.0), "Windows Startup", st.startup_enabled, pal, Action::ToggleStartup);
    draw_toggle_row(d, st, RectF::new(b.x + tw + 10.0, y5, tw, 36.0), "Fullscreen Hide", st.prefs.auto_hide_fullscreen, pal, Action::ToggleAutoHideFs);
    draw_toggle_row(d, st, RectF::new(b.x + (tw + 10.0) * 2.0, y5, tw, 36.0), "Hide on Music", st.prefs.hide_while_playing, pal, Action::ToggleHideWhilePlaying);

    // Footer
    let fy = b.y + b.h - 34.0;
    draw_hairline(d, b.x, fy - 10.0, b.x + b.w, fy - 10.0, pal);
    d.draw_text(
        &format!("Kuro v{}  ·  {:.0} MB RAM  ·  Ctrl+Alt+Space / V / A", crate::updater::CURRENT_VERSION, st.self_ram_mb),
        RectF::new(b.x, fy + 6.0, 370.0, 20.0),
        FontSlot::Micro,
        pal.ink_muted,
    );

    match st.update_state.clone() {
        crate::updater::UpdateState::Available(info) => {
            draw_pill_btn(d, st, RectF::new(b.x + b.w - 246.0, fy + 2.0, 146.0, 30.0), &format!("Download {}", info.tag), pal.green.with_alpha(0.24), pal.green.with_alpha(0.40), pal.green, FontSlot::Caption, Action::DownloadUpdate);
        }
        crate::updater::UpdateState::Checking => {
            let chip = RectF::new(b.x + b.w - 240.0, fy + 2.0, 140.0, 30.0);
            d.fill_rrect(chip, 15.0, pal.bg_chip);
            d.draw_text_center("Checking...", chip, FontSlot::Caption, pal.accent);
        }
        crate::updater::UpdateState::UpToDate => {
            draw_pill_btn(d, st, RectF::new(b.x + b.w - 240.0, fy + 2.0, 140.0, 30.0), "Up to date ✓", pal.green.with_alpha(0.20), pal.bg_card_hover, pal.green, FontSlot::Caption, Action::CheckForUpdates);
        }
        crate::updater::UpdateState::Idle | crate::updater::UpdateState::Error(_) => {
            draw_pill_btn(d, st, RectF::new(b.x + b.w - 240.0, fy + 2.0, 140.0, 30.0), "Check Updates", pal.bg_chip, pal.bg_card_hover, pal.ink, FontSlot::Caption, Action::CheckForUpdates);
        }
    }
    draw_pill_btn(d, st, RectF::new(b.x + b.w - 86.0, fy + 2.0, 86.0, 30.0), "Quit", pal.red.with_alpha(0.20), pal.red.with_alpha(0.36), pal.red, FontSlot::Caption, Action::QuitApp);
}

pub fn slider_kind_for(action: &Action) -> Option<SliderKind> {
    match action {
        Action::SetVolume(_) => Some(SliderKind::MasterVolume),
        Action::SetBrightness(_) => Some(SliderKind::Brightness),
        Action::MediaSeek(_) => Some(SliderKind::MediaSeek),
        Action::SetAppVolume { pid, .. } => Some(SliderKind::AppVolume(*pid)),
        Action::SetGlassTint(_) => Some(SliderKind::GlassTint),
        _ => None,
    }
}
