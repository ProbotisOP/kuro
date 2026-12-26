use super::d2d::{D2dRenderer, FontSlot};
use super::{Palette, RectF, Rgba};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D_POINT_2F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
};

/// Crisp custom Direct2D Lucide / SF-Symbols-grade geometric vector icon set (zero thin Segoe Fluent hairlines).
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
    Drop,
    Health,
    Close,
    Check,
    Bell,
    Clock,
    Bolt,
    Sun,
    Monitor,
    Folder,
    Download,
    Refresh,
    Copy,
    Pin,
    Trash,
    Globe,
    Link,
    Image,
    File,
    Lock,
    Power,
    Moon,
    Scissors,
    ChevronRight,
    ChevronLeft,
    Sliders,
    Text,
    Key,
}

struct VecCtx<'a> {
    r: &'a D2dRenderer,
    ox: f32,
    oy: f32,
    k: f32,
    sw: f32,
    col: Rgba,
}

impl<'a> VecCtx<'a> {
    fn new(r: &'a D2dRenderer, cx: f32, cy: f32, size: f32, col: Rgba) -> Self {
        let s = size.max(10.0) * 1.12;
        let k = s / 24.0;
        // Optical stroke thickness: slightly bolder at small sizes, refined at larger sizes
        let sw = (1.90 * k).clamp(1.25, 2.35);
        Self {
            r,
            ox: cx - s * 0.5,
            oy: cy - s * 0.5,
            k,
            sw,
            col,
        }
    }

    #[inline]
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.ox + x * self.k, self.oy + y * self.k)
    }

    #[inline]
    fn pt(&self, x: f32, y: f32) -> D2D_POINT_2F {
        D2D_POINT_2F {
            x: self.ox + x * self.k,
            y: self.oy + y * self.k,
        }
    }

    fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let (ax, ay) = self.p(x0, y0);
        let (bx, by) = self.p(x1, y1);
        self.r.draw_line(ax, ay, bx, by, self.sw, self.col);
    }

    fn poly(&self, pts: &[(f32, f32)], closed: bool) {
        let mapped: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.r.stroke_polyline(&mapped, closed, self.sw, self.col);
    }

    fn fill_poly(&self, pts: &[(f32, f32)]) {
        let mapped: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        self.r.fill_polygon(&mapped, self.col);
    }

    fn rrect(&self, x: f32, y: f32, w: f32, h: f32, rad: f32) {
        let (px, py) = self.p(x, y);
        self.r
            .stroke_rrect_round(RectF::new(px, py, w * self.k, h * self.k), rad * self.k, self.sw, self.col);
    }

    fn fill_rrect(&self, x: f32, y: f32, w: f32, h: f32, rad: f32) {
        let (px, py) = self.p(x, y);
        self.r
            .fill_rrect(RectF::new(px, py, w * self.k, h * self.k), rad * self.k, self.col);
    }

    fn circle(&self, cx: f32, cy: f32, rad: f32) {
        let (x, y) = self.p(cx, cy);
        self.r.stroke_circle(x, y, rad * self.k, self.sw, self.col);
    }

    fn dot(&self, cx: f32, cy: f32, rad: f32) {
        let (x, y) = self.p(cx, cy);
        self.r.fill_circle(x, y, rad * self.k, self.col);
    }

    fn arc(&self, cx: f32, cy: f32, rad: f32, start_deg: f32, sweep_deg: f32) {
        let (x, y) = self.p(cx, cy);
        self.r
            .draw_arc(x, y, rad * self.k, start_deg, sweep_deg, self.sw, self.col);
    }
}

pub fn draw_glyph(r: &D2dRenderer, g: Glyph, cx: f32, cy: f32, s: f32, c: Rgba) {
    let v = VecCtx::new(r, cx, cy, s, c);
    match g {
        // Solid optical Apple/Smooth media transport controls
        Glyph::Play => {
            v.fill_poly(&[(7.2, 4.4), (19.8, 12.0), (7.2, 19.6)]);
            v.poly(&[(7.2, 4.4), (19.8, 12.0), (7.2, 19.6)], true);
        }
        Glyph::Pause => {
            v.fill_rrect(6.2, 4.8, 4.1, 14.4, 1.8);
            v.fill_rrect(13.7, 4.8, 4.1, 14.4, 1.8);
        }
        Glyph::Prev => {
            v.fill_rrect(5.2, 5.4, 2.5, 13.2, 1.2);
            v.fill_poly(&[(18.6, 5.6), (9.2, 12.0), (18.6, 18.4)]);
            v.poly(&[(18.6, 5.6), (9.2, 12.0), (18.6, 18.4)], true);
        }
        Glyph::Next => {
            v.fill_poly(&[(5.4, 5.6), (14.8, 12.0), (5.4, 18.4)]);
            v.poly(&[(5.4, 5.6), (14.8, 12.0), (5.4, 18.4)], true);
            v.fill_rrect(16.3, 5.4, 2.5, 13.2, 1.2);
        }

        // Audio & Mic
        Glyph::Speaker => {
            v.fill_poly(&[(3.6, 9.2), (7.6, 9.2), (12.0, 5.2), (12.0, 18.8), (7.6, 14.8), (3.6, 14.8)]);
            v.poly(&[(3.6, 9.2), (7.6, 9.2), (12.0, 5.2), (12.0, 18.8), (7.6, 14.8), (3.6, 14.8)], true);
            v.arc(12.2, 12.0, 4.4, -46.0, 92.0);
            v.arc(12.2, 12.0, 7.8, -50.0, 100.0);
        }
        Glyph::SpeakerMute => {
            v.fill_poly(&[(4.0, 9.2), (8.2, 9.2), (13.0, 5.2), (13.0, 18.8), (8.2, 14.8), (4.0, 14.8)]);
            v.poly(&[(4.0, 9.2), (8.2, 9.2), (13.0, 5.2), (13.0, 18.8), (8.2, 14.8), (4.0, 14.8)], true);
            v.line(16.2, 9.2, 21.0, 14.8);
            v.line(21.0, 9.2, 16.2, 14.8);
        }
        Glyph::Mic => {
            v.rrect(9.0, 3.2, 6.0, 10.6, 3.0);
            v.arc(12.0, 11.4, 6.2, 10.0, 160.0);
            v.line(12.0, 17.6, 12.0, 21.0);
            v.line(8.8, 21.0, 15.2, 21.0);
        }
        Glyph::MicMute => {
            v.rrect(9.0, 3.2, 6.0, 10.6, 3.0);
            v.arc(12.0, 11.4, 6.2, 10.0, 160.0);
            v.line(12.0, 17.6, 12.0, 21.0);
            v.line(4.0, 4.0, 20.0, 20.0);
        }

        // Connectivity
        Glyph::Wifi => {
            v.arc(12.0, 18.2, 11.4, -134.0, 88.0);
            v.arc(12.0, 18.2, 7.6, -134.0, 88.0);
            v.arc(12.0, 18.2, 3.9, -132.0, 84.0);
            v.dot(12.0, 18.8, 1.45);
        }
        Glyph::Bluetooth => {
            v.poly(&[(7.0, 7.2), (17.0, 16.4), (12.0, 20.6), (12.0, 3.4), (17.0, 7.6), (7.0, 16.8)], false);
        }

        // Top-level navigation icons
        Glyph::Home => {
            v.poly(
                &[(3.8, 10.8), (12.0, 4.0), (20.2, 10.8)],
                false,
            );
            v.poly(
                &[(5.6, 9.8), (5.6, 19.6), (18.4, 19.6), (18.4, 9.8)],
                false,
            );
            v.poly(&[(9.8, 19.6), (9.8, 14.0), (14.2, 14.0), (14.2, 19.6)], false);
        }
        Glyph::Clipboard => {
            v.rrect(5.4, 5.2, 13.2, 15.6, 2.4);
            v.rrect(8.8, 3.2, 6.4, 3.6, 1.5);
            v.line(8.8, 11.4, 15.2, 11.4);
            v.line(8.8, 15.2, 13.4, 15.2);
        }
        Glyph::Drop => {
            // Sleek wireless AirDrop-style concentric wave + upward beam
            v.arc(12.0, 13.4, 8.6, -214.0, 248.0);
            v.arc(12.0, 13.4, 5.0, -210.0, 240.0);
            v.dot(12.0, 13.4, 1.6);
            v.poly(&[(8.6, 20.4), (12.0, 15.4), (15.4, 20.4)], false);
        }
        Glyph::Gauge => {
            v.arc(12.0, 13.4, 8.6, 150.0, 240.0);
            v.line(12.0, 13.4, 16.6, 8.8);
            v.dot(12.0, 13.4, 1.7);
        }
        Glyph::Health => {
            // Crisp EKG pulse line
            v.poly(
                &[(3.0, 12.4), (7.0, 12.4), (9.4, 6.2), (13.4, 18.2), (16.2, 11.2), (18.0, 12.4), (21.0, 12.4)],
                false,
            );
        }
        Glyph::Layers => {
            // Modern rounded 2x2 workspace grid
            v.rrect(4.0, 4.0, 6.8, 6.8, 2.0);
            v.rrect(13.2, 4.0, 6.8, 6.8, 2.0);
            v.rrect(4.0, 13.2, 6.8, 6.8, 2.0);
            v.rrect(13.2, 13.2, 6.8, 6.8, 2.0);
        }

        // Utility & chrome icons
        Glyph::Search => {
            v.circle(10.8, 10.8, 6.6);
            v.line(15.8, 15.8, 20.4, 20.4);
        }
        Glyph::Sliders => {
            v.line(3.8, 8.2, 12.0, 8.2);
            v.line(16.8, 8.2, 20.2, 8.2);
            v.circle(14.4, 8.2, 2.4);
            v.line(3.8, 15.8, 7.2, 15.8);
            v.line(12.0, 15.8, 20.2, 15.8);
            v.circle(9.6, 15.8, 2.4);
        }
        Glyph::Settings => {
            v.circle(12.0, 12.0, 3.2);
            v.circle(12.0, 12.0, 7.4);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                v.line(
                    12.0 + a.cos() * 7.4,
                    12.0 + a.sin() * 7.4,
                    12.0 + a.cos() * 9.8,
                    12.0 + a.sin() * 9.8,
                );
            }
        }
        Glyph::Close => {
            v.line(6.4, 6.4, 17.6, 17.6);
            v.line(17.6, 6.4, 6.4, 17.6);
        }
        Glyph::Check => {
            v.poly(&[(5.0, 12.6), (9.8, 17.4), (19.2, 7.2)], false);
        }
        Glyph::ChevronRight => {
            v.poly(&[(9.2, 6.2), (15.2, 12.0), (9.2, 17.8)], false);
        }
        Glyph::ChevronLeft => {
            v.poly(&[(14.8, 6.2), (8.8, 12.0), (14.8, 17.8)], false);
        }

        // Quick Settings & Status icons
        Glyph::Sun => {
            v.circle(12.0, 12.0, 4.2);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                v.line(
                    12.0 + a.cos() * 7.4,
                    12.0 + a.sin() * 7.4,
                    12.0 + a.cos() * 9.8,
                    12.0 + a.sin() * 9.8,
                );
            }
        }
        Glyph::Moon => {
            // Crisp Lucide geometric crescent moon (outer CCW arc + inner CW scoop arc)
            unsafe {
                if let Ok(path) = r.factory.CreatePathGeometry() {
                    if let Ok(sink) = path.Open() {
                        sink.BeginFigure(v.pt(12.6, 4.2), D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: v.pt(19.8, 14.2),
                            size: D2D_SIZE_F { width: 8.0 * v.k, height: 8.0 * v.k },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                            arcSize: D2D1_ARC_SIZE_LARGE,
                        });
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: v.pt(12.6, 4.2),
                            size: D2D_SIZE_F { width: 6.8 * v.k, height: 6.8 * v.k },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                            arcSize: D2D1_ARC_SIZE_SMALL,
                        });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        r.set_brush(v.col);
                        r.dc.DrawGeometry(&path, &r.brush, v.sw, Some(&r.round_stroke));
                    }
                }
            }
        }
        Glyph::Scissors => {
            // Crisp macOS/Smooth Screenshot viewfinder brackets (way sleeker than old scissors!)
            v.poly(&[(4.2, 8.6), (4.2, 5.2), (8.6, 5.2)], false);
            v.poly(&[(15.4, 5.2), (19.8, 5.2), (19.8, 8.6)], false);
            v.poly(&[(4.2, 15.4), (4.2, 18.8), (8.6, 18.8)], false);
            v.poly(&[(15.4, 18.8), (19.8, 18.8), (19.8, 15.4)], false);
            v.circle(12.0, 12.0, 2.6);
        }
        Glyph::Clock => {
            v.circle(12.0, 12.8, 7.6);
            v.line(12.0, 12.8, 12.0, 8.6);
            v.line(12.0, 12.8, 15.2, 14.4);
            v.line(9.8, 3.0, 14.2, 3.0);
        }
        Glyph::Bolt => {
            v.poly(&[(13.2, 3.4), (6.0, 13.2), (11.8, 13.2), (10.6, 20.6), (18.0, 10.8), (12.2, 10.8)], true);
        }
        Glyph::Monitor => {
            v.rrect(3.4, 4.4, 17.2, 11.8, 2.2);
            v.line(8.4, 19.6, 15.6, 19.6);
            v.line(12.0, 16.2, 12.0, 19.6);
        }
        Glyph::Folder => {
            v.poly(&[(3.6, 6.2), (9.4, 6.2), (11.4, 8.4), (20.4, 8.4), (20.4, 18.6), (3.6, 18.6)], true);
        }
        Glyph::Bell => {
            v.arc(12.0, 10.6, 5.8, -180.0, 180.0);
            v.poly(&[(6.2, 10.6), (6.2, 15.4), (4.4, 17.4), (19.6, 17.4), (17.8, 15.4), (17.8, 10.6)], false);
            v.arc(12.0, 18.2, 2.2, 10.0, 160.0);
        }
        Glyph::Sparkle => {
            unsafe {
                if let Ok(path) = r.factory.CreatePathGeometry() {
                    if let Ok(sink) = path.Open() {
                        sink.BeginFigure(v.pt(12.0, 3.2), D2D1_FIGURE_BEGIN_FILLED);
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v.pt(12.5, 9.6), point2: v.pt(14.4, 11.5), point3: v.pt(20.8, 12.0) });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v.pt(14.4, 12.5), point2: v.pt(12.5, 14.4), point3: v.pt(12.0, 20.8) });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v.pt(11.5, 14.4), point2: v.pt(9.6, 12.5), point3: v.pt(3.2, 12.0) });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v.pt(9.6, 11.5), point2: v.pt(11.5, 9.6), point3: v.pt(12.0, 3.2) });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        r.set_brush(v.col);
                        r.dc.FillGeometry(&path, &r.brush, None);
                    }
                }
            }
        }

        // Clipboard / Action / Footer icons
        Glyph::Copy => {
            v.rrect(8.6, 8.6, 11.4, 11.4, 2.2);
            v.poly(&[(6.6, 15.4), (4.8, 15.4), (4.8, 4.8), (15.4, 4.8), (15.4, 6.6)], false);
        }
        Glyph::Pin => {
            v.poly(&[(14.4, 4.2), (19.8, 9.6), (17.2, 12.2), (14.4, 11.8), (11.2, 15.0), (9.0, 12.8), (12.2, 9.6), (11.8, 6.8)], true);
            v.line(10.0, 14.0, 5.2, 18.8);
        }
        Glyph::Trash => {
            v.line(4.4, 6.6, 19.6, 6.6);
            v.poly(&[(9.2, 6.6), (9.2, 4.2), (14.8, 4.2), (14.8, 6.6)], false);
            v.poly(&[(6.2, 6.6), (7.2, 19.6), (16.8, 19.6), (17.8, 6.6)], false);
            v.line(10.2, 10.4, 10.2, 16.0);
            v.line(13.8, 10.4, 13.8, 16.0);
        }
        Glyph::Globe => {
            v.circle(12.0, 12.0, 8.2);
            v.line(3.8, 12.0, 20.2, 12.0);
            unsafe {
                if let Ok(path) = r.factory.CreatePathGeometry() {
                    if let Ok(sink) = path.Open() {
                        sink.BeginFigure(v.pt(12.0, 3.8), D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v.pt(16.2, 7.6), point2: v.pt(16.2, 16.4), point3: v.pt(12.0, 20.2) });
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v.pt(7.8, 16.4), point2: v.pt(7.8, 7.6), point3: v.pt(12.0, 3.8) });
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        let _ = sink.Close();
                        r.set_brush(v.col);
                        r.dc.DrawGeometry(&path, &r.brush, v.sw * 0.9, Some(&r.round_stroke));
                    }
                }
            }
        }
        Glyph::Link => {
            v.arc(8.4, 12.0, 4.2, 90.0, 180.0);
            v.line(8.4, 7.8, 10.8, 7.8);
            v.line(8.4, 16.2, 10.8, 16.2);
            v.arc(15.6, 12.0, 4.2, -90.0, 180.0);
            v.line(13.2, 7.8, 15.6, 7.8);
            v.line(13.2, 16.2, 15.6, 16.2);
            v.line(8.8, 12.0, 15.2, 12.0);
        }
        Glyph::Image => {
            v.rrect(4.0, 4.4, 16.0, 15.2, 2.6);
            v.dot(9.0, 9.2, 1.5);
            v.poly(&[(5.4, 17.6), (10.2, 12.4), (13.4, 15.4), (16.0, 12.8), (19.0, 17.6)], false);
        }
        Glyph::File => {
            v.poly(&[(6.0, 3.8), (14.2, 3.8), (18.4, 8.0), (18.4, 20.2), (6.0, 20.2)], true);
            v.poly(&[(14.2, 3.8), (14.2, 8.0), (18.4, 8.0)], false);
        }
        Glyph::Text => {
            // Crisp modern typographic text lines
            v.line(4.8, 7.4, 19.2, 7.4);
            v.line(4.8, 12.0, 16.4, 12.0);
            v.line(4.8, 16.6, 12.6, 16.6);
        }
        Glyph::Key => {
            v.circle(8.4, 14.8, 4.0);
            v.line(11.4, 11.8, 19.2, 4.6);
            v.line(16.4, 7.2, 18.8, 9.6);
            v.line(14.0, 9.4, 16.0, 11.4);
        }
        Glyph::Lock => {
            v.rrect(5.4, 10.6, 13.2, 9.6, 2.6);
            v.arc(12.0, 10.6, 4.2, -180.0, 180.0);
            v.dot(12.0, 15.2, 1.4);
        }
        Glyph::Power => {
            v.arc(12.0, 12.4, 7.2, -52.0, 284.0);
            v.line(12.0, 4.0, 12.0, 11.6);
        }
        Glyph::Download => {
            v.line(12.0, 4.2, 12.0, 15.2);
            v.poly(&[(7.8, 11.4), (12.0, 15.6), (16.2, 11.4)], false);
            v.poly(&[(4.8, 16.6), (4.8, 19.6), (19.2, 19.6), (19.2, 16.6)], false);
        }
        Glyph::Refresh => {
            v.arc(12.0, 12.0, 7.4, -40.0, 290.0);
            v.poly(&[(15.8, 4.2), (18.8, 7.4), (14.6, 8.8)], false);
        }
    }
}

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
    r.draw_arc(cx, cy, rad, 160.0, 220.0, 6.5, pal.track);
    if pct_c > 0.5 {
        let sweep = 220.0 * (pct_c / 100.0);
        r.draw_arc(cx, cy, rad, 160.0, sweep, 10.5, color.with_alpha(0.18));
        r.draw_arc(cx, cy, rad, 160.0, sweep, 6.2, color);
    }
    r.draw_text_center(
        value_text,
        RectF::new(cx - rad, cy - 13.0, rad * 2.0, 22.0),
        FontSlot::Title,
        pal.ink,
    );
    r.draw_text_center(
        label,
        RectF::new(cx - rad, cy + 8.0, rad * 2.0, 15.0),
        FontSlot::Micro,
        pal.ink_muted,
    );
    if !sub.is_empty() {
        r.draw_text_center(
            sub,
            RectF::new(cx - rad - 12.0, cy + 23.0, (rad + 12.0) * 2.0, 15.0),
            FontSlot::Micro,
            pal.ink_dim,
        );
    }
}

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
    r.stroke_circle(cx, cy, rad, stroke, pal.track);
    let p = pct.clamp(0.0, 100.0);
    if p > 0.5 {
        let sweep = 360.0 * (p / 100.0);
        r.draw_arc(cx, cy, rad, -90.0, sweep, stroke + 3.0, color.with_alpha(0.18));
        r.draw_arc(cx, cy, rad, -90.0, sweep, stroke, color);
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
    for i in 0..n {
        let x = rect.x + i as f32 * (sw + gap);
        let col = if i < lit { active_col } else { pal.track };
        r.fill_rrect(RectF::new(x, rect.y, sw, rect.h), rect.h * 0.45, col);
    }
}

pub fn draw_spectrum_bars(r: &D2dRenderer, rect: RectF, bars: &[f32; 8], color: Rgba, playing: bool) {
    let gap = 2.4f32;
    let bw = ((rect.w - gap * 7.0) / 8.0).max(2.0);
    for (i, &val) in bars.iter().enumerate() {
        let lvl = if playing { val.clamp(0.16, 1.0) } else { 0.18 };
        let bh = (rect.h * lvl).max(3.0);
        let x = rect.x + i as f32 * (bw + gap);
        let y = rect.y + (rect.h - bh) * 0.5;
        if playing && lvl > 0.35 {
            r.fill_rrect(
                RectF::new(x - 1.0, y - 1.0, bw + 2.0, bh + 2.0),
                (bw + 2.0) * 0.5,
                color.with_alpha(0.24),
            );
        }
        r.fill_rrect(RectF::new(x, y, bw, bh), bw * 0.5, color);
    }
}

pub fn draw_radar_pulse(r: &D2dRenderer, cx: f32, cy: f32, max_r: f32, phase: f32, color: Rgba) {
    for k in 0..2 {
        let p = (phase * 0.42 + k as f32 * 0.5).fract();
        let rad = 4.0 + p * max_r;
        let alpha = (1.0 - p) * (1.0 - p) * 0.55;
        r.stroke_circle(cx, cy, rad, 1.4, color.with_alpha(alpha));
    }
    r.fill_circle(cx, cy, 3.6, color);
}

pub fn draw_album_aura(r: &D2dRenderer, art: RectF, rad: f32, phase: f32, accent: Rgba) {
    let pulse = 0.5 + 0.5 * (phase * 2.1).sin();
    let pad = 2.5 + pulse * 2.5;
    r.fill_rrect(
        RectF::new(art.x - pad, art.y - pad, art.w + pad * 2.0, art.h + pad * 2.0),
        rad + pad * 0.65,
        accent.with_alpha(0.12 + pulse * 0.10),
    );
}

pub fn draw_battery_icon(r: &D2dRenderer, x: f32, y: f32, pct: u8, charging: bool, pal: &Palette) {
    let bw = 20.0;
    let bh = 10.5;
    r.stroke_rrect(RectF::new(x, y, bw, bh), 3.0, 1.35, pal.ink_muted);
    r.fill_rrect(RectF::new(x + bw + 1.2, y + 3.2, 2.0, 4.1), 0.9, pal.ink_muted);
    let fill_w = ((bw - 4.4) * (pct.min(100) as f32 / 100.0)).max(2.0);
    let col = if charging {
        pal.green
    } else if pct <= 20 {
        pal.red
    } else {
        pal.ink
    };
    r.fill_rrect(RectF::new(x + 2.2, y + 2.2, fill_w, bh - 4.4), 1.4, col);
}
