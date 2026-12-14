use super::backdrop::BackdropManager;
use super::liquid_glass::{
    BackdropMode as GlassBackdropMode, GlassDrawParams, LiquidGlassRenderer,
};
use super::{RectF, Rgba, CANVAS_H, CANVAS_W};
use base64::Engine;
use std::collections::HashMap;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1LinearGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE,
    D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_BRUSH_PROPERTIES, D2D1_CAP_STYLE_ROUND,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LINE_JOIN_ROUND, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES1, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView, ID3D11Texture2D,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
};
use windows::Foundation::Numerics::Matrix3x2;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn d2d_color(c: Rgba) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontSlot {
    Micro,      // 9.5 semibold
    Caption,    // 10.5 medium
    Body,       // 11.5 regular
    BodySemi,   // 11.5 semibold
    LabelBold,  // 12.0 bold
    Title,      // 14.0 bold
    Display,    // 19.0 bold
    MonoSmall,  // 10.5 mono
    MonoBody,   // 11.5 mono
    CaptionWrap,// 10.5 wrapped multi-line (for full notification messages)
}

fn primary_monitor_rect() -> RECT {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            mi.rcMonitor
        } else {
            RECT { left: 0, top: 0, right: 1920, bottom: 1080 }
        }
    }
}

fn monitor_rect_for_hwnd(hwnd: HWND) -> RECT {
    unsafe {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            mi.rcMonitor
        } else {
            primary_monitor_rect()
        }
    }
}

unsafe fn make_grad_brush(
    dc: &ID2D1DeviceContext,
    stops: &[(f32, f32, f32, f32, f32)],
) -> windows::core::Result<ID2D1LinearGradientBrush> {
    let raw: Vec<D2D1_GRADIENT_STOP> = stops
        .iter()
        .map(|&(pos, r, g, b, a)| D2D1_GRADIENT_STOP {
            position: pos,
            color: D2D1_COLOR_F { r, g, b, a },
        })
        .collect();
    let coll = ID2D1RenderTarget::CreateGradientStopCollection(
        dc,
        &raw,
        D2D1_GAMMA_2_2,
        D2D1_EXTEND_MODE_CLAMP,
    )?;
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: D2D_POINT_2F { x: 0.0, y: 0.0 },
        endPoint: D2D_POINT_2F { x: 0.0, y: 1.0 },
    };
    dc.CreateLinearGradientBrush(&props, None, &coll)
}

pub struct D2dRenderer {
    hwnd: HWND,
    d3d: ID3D11Device,
    d3d_ctx: ID3D11DeviceContext,
    rtv: Option<ID3D11RenderTargetView>,
    liquid_glass: Option<LiquidGlassRenderer>,
    backdrop: BackdropManager,
    capture_excluded: bool,
    pub factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    pub dc: ID2D1DeviceContext,
    swap_chain: IDXGISwapChain1,
    dcomp: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    _target_bmp: ID2D1Bitmap1,
    dwrite: IDWriteFactory,
    wic: Option<IWICImagingFactory>,
    brush: ID2D1SolidColorBrush,
    lg_panel_fill: ID2D1LinearGradientBrush,
    lg_rim_stroke: ID2D1LinearGradientBrush,
    pub round_stroke: ID2D1StrokeStyle,
    fonts: HashMap<(FontSlot, u8), IDWriteTextFormat>,
    pub dpi_scale: f32,
    pub phys_w: u32,
    pub phys_h: u32,
    album_cache_key: String,
    album_bitmap: Option<ID2D1Bitmap>,
}

impl D2dRenderer {
    pub fn new(hwnd: HWND, dpi_scale: f32) -> windows::core::Result<Self> {
        unsafe {
            let phys_w = (CANVAS_W * dpi_scale).round().max(1.0) as u32;
            let phys_h = (CANVAS_H * dpi_scale).round().max(1.0) as u32;

            let mut d3d_opt: Option<ID3D11Device> = None;
            let mut ctx_opt: Option<ID3D11DeviceContext> = None;
            let res = D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d_opt),
                None,
                Some(&mut ctx_opt),
            );
            if res.is_err() {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d3d_opt),
                    None,
                    Some(&mut ctx_opt),
                )?;
            }
            let d3d = d3d_opt.unwrap();
            let d3d_ctx = ctx_opt.unwrap();
            let dxgi_device: IDXGIDevice = d3d.cast()?;
            let adapter = dxgi_device.GetAdapter()?;
            let dxgi_factory: IDXGIFactory2 = adapter.GetParent()?;

            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: phys_w,
                Height: phys_h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap_chain = dxgi_factory.CreateSwapChainForComposition(&dxgi_device, &desc, None)?;
            let rtv = Self::bind_rtv(&d3d, &swap_chain);

            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d_device = factory.CreateDevice(&dxgi_device)?;
            let dc = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let target_bmp = Self::bind_backbuffer(&dc, &swap_chain, dpi_scale)?;

            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
            let dcomp_target = dcomp.CreateTargetForHwnd(hwnd, true)?;
            let dcomp_visual = dcomp.CreateVisual()?;
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp.Commit()?;

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic: Option<IWICImagingFactory> =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();

            let brush = dc.CreateSolidColorBrush(&d2d_color(Rgba::new(1.0, 1.0, 1.0, 1.0)), None)?;
            // ChalzDock optical Liquid Glass multi-stop Fresnel gradient brushes (GPL-3.0)
            let lg_panel_fill = make_grad_brush(
                &dc,
                &[
                    (0.00, 0.92, 0.95, 1.0, 0.16),
                    (0.50, 0.14, 0.18, 0.26, 0.24),
                    (1.00, 0.85, 0.92, 1.0, 0.10),
                ],
            )?;
            let lg_rim_stroke = make_grad_brush(
                &dc,
                &[
                    (0.00, 1.0, 1.0, 1.0, 0.68),
                    (0.35, 0.94, 0.97, 1.0, 0.28),
                    (0.70, 0.90, 0.95, 1.0, 0.18),
                    (1.00, 0.96, 0.98, 1.0, 0.44),
                ],
            )?;
            let round_stroke = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES1 {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 4.0,
                    ..Default::default()
                },
                None,
            )?;

            let liquid_glass = LiquidGlassRenderer::new(&d3d).ok();
            let backdrop = BackdropManager::new(primary_monitor_rect());

            let mut r = Self {
                hwnd,
                d3d,
                d3d_ctx,
                rtv,
                liquid_glass,
                backdrop,
                capture_excluded: false,
                factory,
                _d2d_device: d2d_device,
                dc,
                swap_chain,
                dcomp,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                _target_bmp: target_bmp,
                dwrite,
                wic,
                brush,
                lg_panel_fill,
                lg_rim_stroke,
                round_stroke: round_stroke.into(),
                fonts: HashMap::new(),
                dpi_scale,
                phys_w,
                phys_h,
                album_cache_key: String::new(),
                album_bitmap: None,
            };
            r.init_fonts();
            Ok(r)
        }
    }

    unsafe fn bind_rtv(
        d3d: &ID3D11Device,
        swap_chain: &IDXGISwapChain1,
    ) -> Option<ID3D11RenderTargetView> {
        let tex: ID3D11Texture2D = swap_chain.GetBuffer(0).ok()?;
        let mut rtv = None;
        d3d.CreateRenderTargetView(&tex, None, Some(&mut rtv)).ok()?;
        rtv
    }

    pub fn set_capture_excluded(&mut self, excluded: bool) {
        if self.capture_excluded == excluded {
            return;
        }
        self.capture_excluded = excluded;
        let affinity = if excluded {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        unsafe {
            let _ = SetWindowDisplayAffinity(self.hwnd, affinity);
        }
    }

    pub fn poll_live_backdrop(&mut self) -> bool {
        self.backdrop.poll_live_frame(&self.d3d, &self.d3d_ctx)
    }

    pub fn release_live_backdrop(&mut self) {
        if self.backdrop.release_live() {
            unsafe {
                self.d3d_ctx.Flush();
                if let Ok(dxgi3) = self.d3d.cast::<IDXGIDevice3>() {
                    dxgi3.Trim();
                }
            }
        }
    }

    pub fn on_display_changed(&mut self) {
        let bounds = monitor_rect_for_hwnd(self.hwnd);
        if self.backdrop.on_display_changed(bounds) {
            unsafe {
                self.d3d_ctx.Flush();
            }
        }
    }

    fn client_origin_px(&self) -> (i32, i32) {
        let mut pt = POINT { x: 0, y: 0 };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut pt);
        }
        (pt.x, pt.y)
    }

    /// ChalzDock Smoked Black Glass rounded surface (4-ring soft GPU drop shadow + neutral smoked obsidian + hairline silver rim).
    pub fn draw_smoked_glass_shell(&self, r: RectF, rad: f32, draw_shadow: bool) {
        if draw_shadow {
            for i in (1..=4).rev() {
                let spread = i as f32 * 2.6;
                let y_off = i as f32 * 1.3;
                let alpha = 0.095 * (5 - i) as f32 / 4.0;
                self.fill_rrect(
                    RectF::new(
                        r.x - spread,
                        r.y - spread * 0.35 + y_off,
                        r.w + spread * 2.0,
                        r.h + spread * 1.45 + y_off,
                    ),
                    rad + spread * 0.55,
                    Rgba::new(0.0, 0.0, 0.0, alpha),
                );
            }
        }
        self.fill_rrect(r, rad, Rgba::new(0.055, 0.058, 0.064, 0.94));
    }

    /// ChalzDock Optical Liquid Glass shell: D3D11 HLSL Snell refraction + RGB chromatic dispersion + Vogel-disc frost over live DXGI desktop.
    pub fn draw_liquid_glass_shell(
        &self,
        r: RectF,
        rad: f32,
        role_id: f32,
        accent: Rgba,
        draw_shadow: bool,
    ) {
        if draw_shadow {
            for i in (1..=4).rev() {
                let spread = i as f32 * 2.5;
                let y_off = i as f32 * 1.3;
                let alpha = 0.072 * (5 - i) as f32 / 4.0;
                self.fill_rrect(
                    RectF::new(
                        r.x - spread,
                        r.y - spread * 0.35 + y_off,
                        r.w + spread * 2.0,
                        r.h + spread * 1.45 + y_off,
                    ),
                    rad + spread * 0.55,
                    Rgba::new(0.0, 0.0, 0.0, alpha),
                );
            }
        }

        if let (Some(lg), Some(rtv)) = (&self.liquid_glass, &self.rtv) {
            let dpi = self.dpi_scale.max(0.5);
            let rect_px = [r.x * dpi, r.y * dpi, (r.x + r.w) * dpi, (r.y + r.h) * dpi];
            let (ox, oy) = self.client_origin_px();
            let center_px = (
                ox + ((rect_px[0] + rect_px[2]) * 0.5).round() as i32,
                oy + ((rect_px[1] + rect_px[3]) * 0.5).round() as i32,
            );
            let fallback_bounds = monitor_rect_for_hwnd(self.hwnd);
            let (backdrop_srv, monitor_bounds, backdrop_mode) =
                match self.backdrop.active_live_backdrop(center_px) {
                    Some((srv, bounds)) => (Some(srv), bounds, GlassBackdropMode::Desktop),
                    None => (None, fallback_bounds, GlassBackdropMode::None),
                };

            let params = GlassDrawParams {
                rect_px,
                rt_size_px: (self.phys_w, self.phys_h),
                origin_screen_px: (ox as f32, oy as f32),
                monitor_bounds,
                radius_px: rad * dpi,
                dpi_scale: dpi,
                refraction: 0.72,
                dispersion: 0.45,
                frost: 0.42,
                tint: 0.92,
                role_id,
                hovered: 0.0,
                bulge_x_px: 0.0,
                bulge_sigma_px: 32.0,
                bulge_amp_px: 0.0,
                bulge_vertical: false,
                opacity: 1.0,
                accent_rgb: [accent.r, accent.g, accent.b],
                accent_strength: 0.22,
                backdrop_mode,
            };

            unsafe {
                if self.dc.EndDraw(None, None).is_ok() {
                    lg.draw(&self.d3d_ctx, rtv, backdrop_srv, &params);
                    self.dc.BeginDraw();
                    return;
                }
                self.dc.BeginDraw();
            }
        }

        // Direct2D Fresnel Liquid Glass fallback when HLSL/backdrop is unavailable
        self.fill_rrect(r, rad, Rgba::new(0.06, 0.085, 0.135, 0.48));
        unsafe {
            self.lg_panel_fill
                .SetStartPoint(D2D_POINT_2F { x: r.x, y: r.y });
            self.lg_panel_fill
                .SetEndPoint(D2D_POINT_2F { x: r.x, y: r.y + r.h });
            self.lg_panel_fill.SetOpacity(0.90);
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: r.x,
                    top: r.y,
                    right: r.x + r.w,
                    bottom: r.y + r.h,
                },
                radiusX: rad,
                radiusY: rad,
            };
            self.dc.FillRoundedRectangle(&rr, &self.lg_panel_fill);
        }
    }

    pub fn draw_glass_rim(&self, r: RectF, rad: f32, width: f32, opacity: f32) {
        unsafe {
            self.lg_rim_stroke
                .SetStartPoint(D2D_POINT_2F { x: r.x, y: r.y });
            self.lg_rim_stroke.SetEndPoint(D2D_POINT_2F {
                x: r.x + r.w,
                y: r.y + r.h,
            });
            self.lg_rim_stroke.SetOpacity(opacity.clamp(0.0, 1.0));
            let rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: r.x + 0.6,
                    top: r.y + 0.6,
                    right: r.x + r.w - 0.6,
                    bottom: r.y + r.h - 0.6,
                },
                radiusX: (rad - 0.6).max(0.0),
                radiusY: (rad - 0.6).max(0.0),
            };
            self.dc.DrawRoundedRectangle(&rr, &self.lg_rim_stroke, width, None);
        }
    }

    unsafe fn bind_backbuffer(
        dc: &ID2D1DeviceContext,
        swap_chain: &IDXGISwapChain1,
        dpi_scale: f32,
    ) -> windows::core::Result<ID2D1Bitmap1> {
        let surface: IDXGISurface = swap_chain.GetBuffer(0)?;
        let dpi = 96.0 * dpi_scale;
        let bmp_props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let target_bmp = dc.CreateBitmapFromDxgiSurface(&surface, Some(&bmp_props))?;
        dc.SetTarget(&target_bmp);
        dc.SetDpi(dpi, dpi);
        Ok(target_bmp)
    }

    pub fn resize_for_dpi(&mut self, dpi_scale: f32) {
        if (dpi_scale - self.dpi_scale).abs() < 0.01 {
            return;
        }
        self.dpi_scale = dpi_scale;
        self.phys_w = (CANVAS_W * dpi_scale).round().max(1.0) as u32;
        self.phys_h = (CANVAS_H * dpi_scale).round().max(1.0) as u32;
        unsafe {
            self.dc.SetTarget(None);
            self.rtv = None;
            // Release backbuffer references before ResizeBuffers
            if self
                .swap_chain
                .ResizeBuffers(2, self.phys_w, self.phys_h, DXGI_FORMAT_B8G8R8A8_UNORM, windows::Win32::Graphics::Dxgi::DXGI_SWAP_CHAIN_FLAG(0))
                .is_ok()
            {
                self.rtv = Self::bind_rtv(&self.d3d, &self.swap_chain);
                if let Ok(bmp) = Self::bind_backbuffer(&self.dc, &self.swap_chain, dpi_scale) {
                    self._target_bmp = bmp;
                    let _ = self.dcomp.Commit();
                }
            }
        }
    }

    fn init_fonts(&mut self) {
        let specs: &[(FontSlot, &str, DWRITE_FONT_WEIGHT, f32)] = &[
            (FontSlot::Micro, "Segoe UI Variable Small", DWRITE_FONT_WEIGHT_SEMI_BOLD, 9.5),
            (FontSlot::Caption, "Segoe UI Variable Text", DWRITE_FONT_WEIGHT_MEDIUM, 10.5),
            (FontSlot::Body, "Segoe UI Variable Text", DWRITE_FONT_WEIGHT_NORMAL, 11.5),
            (FontSlot::BodySemi, "Segoe UI Variable Text", DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.5),
            (FontSlot::LabelBold, "Segoe UI Variable Text", DWRITE_FONT_WEIGHT_BOLD, 12.0),
            (FontSlot::Title, "Segoe UI Variable Display", DWRITE_FONT_WEIGHT_BOLD, 14.5),
            (FontSlot::Display, "Segoe UI Variable Display", DWRITE_FONT_WEIGHT_BOLD, 19.5),
            (FontSlot::MonoSmall, "Cascadia Mono", DWRITE_FONT_WEIGHT_MEDIUM, 10.5),
            (FontSlot::MonoBody, "Cascadia Mono", DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.5),
            (FontSlot::CaptionWrap, "Segoe UI Variable Text", DWRITE_FONT_WEIGHT_NORMAL, 10.5),
        ];
        let aligns = [
            (0u8, DWRITE_TEXT_ALIGNMENT_LEADING),
            (1u8, DWRITE_TEXT_ALIGNMENT_CENTER),
            (2u8, DWRITE_TEXT_ALIGNMENT_TRAILING),
        ];
        let locale = wide("en-US");
        for &(slot, family, weight, size) in specs {
            let fam_w = wide(family);
            let is_wrap = slot == FontSlot::CaptionWrap;
            for &(a_id, a_val) in &aligns {
                if let Ok(fmt) = unsafe {
                    self.dwrite.CreateTextFormat(
                        PCWSTR(fam_w.as_ptr()),
                        None,
                        weight,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        PCWSTR(locale.as_ptr()),
                    )
                } {
                    unsafe {
                        let _ = fmt.SetTextAlignment(a_val);
                        let _ = fmt.SetParagraphAlignment(if is_wrap {
                            DWRITE_PARAGRAPH_ALIGNMENT_NEAR
                        } else {
                            DWRITE_PARAGRAPH_ALIGNMENT_CENTER
                        });
                        let _ = fmt.SetWordWrapping(if is_wrap {
                            DWRITE_WORD_WRAPPING_WRAP
                        } else {
                            DWRITE_WORD_WRAPPING_NO_WRAP
                        });
                        if !is_wrap {
                            if let Ok(sign) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                                let trim = DWRITE_TRIMMING {
                                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                                    delimiter: 0,
                                    delimiterCount: 0,
                                };
                                let _ = fmt.SetTrimming(&trim, &sign);
                            }
                        }
                    }
                    self.fonts.insert((slot, a_id), fmt);
                }
            }
        }
    }

    pub fn begin_frame(&self) {
        unsafe {
            self.dc.BeginDraw();
            self.dc.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
    }

    pub fn end_frame(&self) {
        unsafe {
            let _ = self.dc.EndDraw(None, None);
            let _ = self.swap_chain.Present(1, windows::Win32::Graphics::Dxgi::DXGI_PRESENT(0));
            let _ = self.dcomp.Commit();
        }
    }

    pub fn set_brush(&self, c: Rgba) {
        unsafe {
            self.brush.SetColor(&d2d_color(c));
        }
    }

    pub fn fill_rrect(&self, r: RectF, rad: f32, c: Rgba) {
        self.set_brush(c);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: r.x,
                top: r.y,
                right: r.x + r.w,
                bottom: r.y + r.h,
            },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            self.dc.FillRoundedRectangle(&rr, &self.brush);
        }
    }

    pub fn draw_qr_matrix(&self, r: RectF, size: usize, modules: &[bool]) {
        self.fill_rrect(r, 12.0, Rgba::new(1.0, 1.0, 1.0, 0.98));
        if size == 0 || modules.len() < size * size {
            return;
        }
        let quiet = 10.0;
        let inner = (r.w.min(r.h) - quiet * 2.0).max(16.0);
        let cell = inner / size as f32;
        let ox = r.x + (r.w - cell * size as f32) * 0.5;
        let oy = r.y + (r.h - cell * size as f32) * 0.5;
        self.set_brush(Rgba::new(0.05, 0.06, 0.09, 1.0));
        unsafe {
            for row in 0..size {
                let mut col = 0;
                while col < size {
                    if !modules[row * size + col] {
                        col += 1;
                        continue;
                    }
                    let start = col;
                    while col < size && modules[row * size + col] {
                        col += 1;
                    }
                    let rc = D2D_RECT_F {
                        left: ox + start as f32 * cell,
                        top: oy + row as f32 * cell,
                        right: ox + col as f32 * cell + 0.15,
                        bottom: oy + (row + 1) as f32 * cell + 0.15,
                    };
                    self.dc.FillRectangle(&rc, &self.brush);
                }
            }
        }
    }

    pub fn stroke_rrect(&self, r: RectF, rad: f32, width: f32, c: Rgba) {
        self.set_brush(c);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: r.x + width * 0.5,
                top: r.y + width * 0.5,
                right: r.x + r.w - width * 0.5,
                bottom: r.y + r.h - width * 0.5,
            },
            radiusX: (rad - width * 0.5).max(0.0),
            radiusY: (rad - width * 0.5).max(0.0),
        };
        unsafe {
            self.dc.DrawRoundedRectangle(&rr, &self.brush, width, None);
        }
    }

    pub fn fill_rrect_gradient(&self, r: RectF, rad: f32, c0: Rgba, c1: Rgba, diagonal: bool) {
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: d2d_color(c0),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: d2d_color(c1),
            },
        ];
        unsafe {
            if let Ok(coll) = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dc,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x: r.x, y: r.y },
                    endPoint: D2D_POINT_2F {
                        x: if diagonal { r.x + r.w } else { r.x },
                        y: r.y + r.h,
                    },
                };
                if let Ok(grad) = self.dc.CreateLinearGradientBrush(&props, None, &coll) {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: r.x,
                            top: r.y,
                            right: r.x + r.w,
                            bottom: r.y + r.h,
                        },
                        radiusX: rad,
                        radiusY: rad,
                    };
                    let b: &ID2D1LinearGradientBrush = &grad;
                    self.dc.FillRoundedRectangle(&rr, b);
                }
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, rad: f32, c: Rgba) {
        self.set_brush(c);
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            self.dc.FillEllipse(&el, &self.brush);
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, rad: f32, width: f32, c: Rgba) {
        self.set_brush(c);
        let el = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: rad,
            radiusY: rad,
        };
        unsafe {
            self.dc.DrawEllipse(&el, &self.brush, width, None);
        }
    }

    pub fn draw_line(&self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Rgba) {
        self.set_brush(c);
        unsafe {
            self.dc.DrawLine(
                D2D_POINT_2F { x: x0, y: y0 },
                D2D_POINT_2F { x: x1, y: y1 },
                &self.brush,
                width,
                Some(&self.round_stroke),
            );
        }
    }

    /// Draw circular arc clockwise from start_deg (0 = 3 o'clock, 90 = 6 o'clock, -90 = 12 o'clock)
    pub fn draw_arc(
        &self,
        cx: f32,
        cy: f32,
        rad: f32,
        start_deg: f32,
        sweep_deg: f32,
        width: f32,
        c: Rgba,
    ) {
        if sweep_deg.abs() < 0.5 {
            return;
        }
        let sweep = sweep_deg.clamp(0.5, 359.5);
        let s_rad = start_deg.to_radians();
        let e_rad = (start_deg + sweep).to_radians();
        let p0 = D2D_POINT_2F {
            x: cx + rad * s_rad.cos(),
            y: cy + rad * s_rad.sin(),
        };
        let p1 = D2D_POINT_2F {
            x: cx + rad * e_rad.cos(),
            y: cy + rad * e_rad.sin(),
        };
        unsafe {
            if let Ok(path) = self.factory.CreatePathGeometry() {
                if let Ok(sink) = path.Open() {
                    sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: p1,
                        size: D2D_SIZE_F {
                            width: rad,
                            height: rad,
                        },
                        rotationAngle: 0.0,
                        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                        arcSize: if sweep > 180.0 {
                            D2D1_ARC_SIZE_LARGE
                        } else {
                            D2D1_ARC_SIZE_SMALL
                        },
                    });
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    self.set_brush(c);
                    self.dc
                        .DrawGeometry(&path, &self.brush, width, Some(&self.round_stroke));
                }
            }
        }
    }

    /// Draw MacBook-style inverted bezier corner ears flush at y=0
    pub fn draw_notch_ears(&self, r: RectF, ear: f32, c: Rgba) {
        unsafe {
            if let Ok(path) = self.factory.CreatePathGeometry() {
                if let Ok(sink) = path.Open() {
                    // Left ear
                    sink.BeginFigure(D2D_POINT_2F { x: r.x - ear, y: 0.0 }, D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLine(D2D_POINT_2F { x: r.x + 2.0, y: 0.0 });
                    sink.AddLine(D2D_POINT_2F { x: r.x + 2.0, y: ear });
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: D2D_POINT_2F { x: r.x + 1.0, y: ear * 0.2 },
                        point2: D2D_POINT_2F { x: r.x - ear * 0.2, y: 0.0 },
                        point3: D2D_POINT_2F { x: r.x - ear, y: 0.0 },
                    });
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);

                    // Right ear
                    let rx = r.x + r.w;
                    sink.BeginFigure(D2D_POINT_2F { x: rx + ear, y: 0.0 }, D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLine(D2D_POINT_2F { x: rx - 2.0, y: 0.0 });
                    sink.AddLine(D2D_POINT_2F { x: rx - 2.0, y: ear });
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: D2D_POINT_2F { x: rx - 1.0, y: ear * 0.2 },
                        point2: D2D_POINT_2F { x: rx + ear * 0.2, y: 0.0 },
                        point3: D2D_POINT_2F { x: rx + ear, y: 0.0 },
                    });
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);

                    let _ = sink.Close();
                    self.set_brush(c);
                    self.dc.FillGeometry(&path, &self.brush, None);
                }
            }
        }
    }

    pub fn fill_polygon(&self, pts: &[(f32, f32)], c: Rgba) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            if let Ok(path) = self.factory.CreatePathGeometry() {
                if let Ok(sink) = path.Open() {
                    sink.BeginFigure(
                        D2D_POINT_2F {
                            x: pts[0].0,
                            y: pts[0].1,
                        },
                        D2D1_FIGURE_BEGIN_FILLED,
                    );
                    for &(x, y) in &pts[1..] {
                        sink.AddLine(D2D_POINT_2F { x, y });
                    }
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    let _ = sink.Close();
                    self.set_brush(c);
                    self.dc.FillGeometry(&path, &self.brush, None);
                }
            }
        }
    }

    pub fn draw_text_aligned(&self, text: &str, r: RectF, slot: FontSlot, align: u8, c: Rgba) {
        if text.is_empty() || r.w <= 1.0 || r.h <= 1.0 {
            return;
        }
        let Some(fmt) = self.fonts.get(&(slot, align)) else {
            return;
        };
        let utf16: Vec<u16> = text.encode_utf16().collect();
        self.set_brush(c);
        let dr = D2D_RECT_F {
            left: r.x,
            top: r.y,
            right: r.x + r.w,
            bottom: r.y + r.h,
        };
        unsafe {
            self.dc
                .DrawText(&utf16, fmt, &dr, &self.brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    pub fn draw_text(&self, text: &str, r: RectF, slot: FontSlot, c: Rgba) {
        self.draw_text_aligned(text, r, slot, 0, c);
    }

    pub fn draw_text_center(&self, text: &str, r: RectF, slot: FontSlot, c: Rgba) {
        self.draw_text_aligned(text, r, slot, 1, c);
    }

    pub fn draw_text_right(&self, text: &str, r: RectF, slot: FontSlot, c: Rgba) {
        self.draw_text_aligned(text, r, slot, 2, c);
    }

    pub fn push_clip(&self, r: RectF) {
        let dr = D2D_RECT_F {
            left: r.x,
            top: r.y,
            right: r.x + r.w,
            bottom: r.y + r.h,
        };
        unsafe {
            self.dc
                .PushAxisAlignedClip(&dr, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.dc.PopAxisAlignedClip();
        }
    }

    /// Decode base64 album art via WIC once per track and draw rounded GPU bitmap
    pub fn draw_album_art(&mut self, data_url: Option<&str>, r: RectF, rad: f32, fallback_accent: Rgba) {
        let key = data_url.unwrap_or("");
        if key != self.album_cache_key {
            self.album_cache_key = key.to_string();
            self.album_bitmap = if key.is_empty() {
                None
            } else {
                self.decode_data_url_bitmap(key)
            };
        }

        if let Some(bmp) = &self.album_bitmap {
            unsafe {
                let sz = bmp.GetSize();
                if sz.width > 1.0 && sz.height > 1.0 {
                    let sx = r.w / sz.width;
                    let sy = r.h / sz.height;
                    let scale = sx.max(sy);
                    let dx = r.x + (r.w - sz.width * scale) * 0.5;
                    let dy = r.y + (r.h - sz.height * scale) * 0.5;
                    let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                        extendModeX: D2D1_EXTEND_MODE_CLAMP,
                        extendModeY: D2D1_EXTEND_MODE_CLAMP,
                        interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                    };
                    let bprops = D2D1_BRUSH_PROPERTIES {
                        opacity: 1.0,
                        transform: Matrix3x2 {
                            M11: scale,
                            M12: 0.0,
                            M21: 0.0,
                            M22: scale,
                            M31: dx,
                            M32: dy,
                        },
                    };
                    if let Ok(bbrush) = self.dc.CreateBitmapBrush(bmp, Some(&props), Some(&bprops)) {
                        let rr = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: r.x,
                                top: r.y,
                                right: r.x + r.w,
                                bottom: r.y + r.h,
                            },
                            radiusX: rad,
                            radiusY: rad,
                        };
                        self.dc.FillRoundedRectangle(&rr, &bbrush);
                        return;
                    }
                }
            }
        }
        // Fallback rich gradient tile
        self.fill_rrect_gradient(
            r,
            rad,
            fallback_accent.with_alpha(0.85),
            Rgba::from_rgb(38, 28, 72, 0.95),
            true,
        );
    }

    fn decode_data_url_bitmap(&self, data_url: &str) -> Option<ID2D1Bitmap> {
        let wic = self.wic.as_ref()?;
        let b64 = data_url.split_once(',').map(|(_, b)| b).unwrap_or(data_url);
        let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
        unsafe {
            let stream = wic.CreateStream().ok()?;
            stream.InitializeFromMemory(&bytes).ok()?;
            let decoder = wic
                .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)
                .ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let conv = wic.CreateFormatConverter().ok()?;
            conv.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
            let bmp: ID2D1Bitmap = self.dc.CreateBitmapFromWicBitmap(&conv, None).ok()?.into();
            Some(bmp)
        }
    }
}
