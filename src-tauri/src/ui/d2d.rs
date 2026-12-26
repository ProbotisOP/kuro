use super::backdrop::BackdropManager;
use super::liquid_glass::{
    BackdropMode as GlassBackdropMode, GlassDrawParams, LiquidGlassRenderer,
};
use super::motion::ClickRipple;
use super::{RectF, Rgba, CANVAS_H, CANVAS_W};
use base64::Engine;
use std::collections::HashMap;
use std::time::Instant;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{GENERIC_READ, HMODULE, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1LinearGradientBrush, ID2D1RadialGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush,
    ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE,
    D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_BRUSH_PROPERTIES, D2D1_CAP_STYLE_ROUND,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LINE_JOIN_ROUND, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES1,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView,
    ID3D11ShaderResourceView, ID3D11Texture2D, D3D11_BIND_SHADER_RESOURCE,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFactory5, IDWriteFontCollection,
    IDWriteFontCollection1, IDWriteInMemoryFontFileLoader, IDWriteTextFormat, IDWriteTextLayout1,
    IDWriteTypography, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE,
    DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};

static INTER_TTF: &[u8] = include_bytes!("fonts/Inter.ttf");
static JETBRAINS_MONO_TTF: &[u8] = include_bytes!("fonts/JetBrainsMono.ttf");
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
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapEncoderNoCache, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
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
    Micro,      // 10.6 semibold
    Caption,    // 12.0 medium
    Body,       // 13.0 regular
    BodySemi,   // 13.0 semibold
    BodyWrap,   // 12.4 regular wrapped (preview pane)
    LabelBold,  // 13.8 bold
    Greeting,   // 16.5 semibold (Smooth Home header)
    Title,      // 17.0 bold
    Clock,      // 23.0 semibold tabular
    Display,    // 22.0 bold
    MonoSmall,  // 11.2 mono
    MonoBody,   // 12.2 mono
    CaptionWrap,// 11.8 wrapped multi-line
    IconSm,     // 12.5 Segoe Fluent Icons
    IconMd,     // 16.5 Segoe Fluent Icons
    IconLg,     // 20.0 Segoe Fluent Icons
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
    local_tex: Option<ID3D11Texture2D>,
    local_srv: Option<ID3D11ShaderResourceView>,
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
    _font_loader: Option<IDWriteInMemoryFontFileLoader>,
    custom_fonts: Option<IDWriteFontCollection>,
    tabular_typo: Option<IDWriteTypography>,
    wic: Option<IWICImagingFactory>,
    pub brush: ID2D1SolidColorBrush,
    lg_rim_stroke: ID2D1LinearGradientBrush,
    pub round_stroke: ID2D1StrokeStyle,
    fonts: HashMap<(FontSlot, u8), IDWriteTextFormat>,
    pub dpi_scale: f32,
    pub phys_w: u32,
    pub phys_h: u32,
    album_cache_key: String,
    album_bitmap: Option<ID2D1Bitmap>,
    image_cache: HashMap<String, Option<ID2D1Bitmap>>,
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
            let (_font_loader, custom_fonts) = Self::load_bundled_fonts(&dwrite);
            let tabular_typo = dwrite.CreateTypography().ok().map(|t| {
                let _ = t.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                    parameter: 1,
                });
                t
            });
            let wic: Option<IWICImagingFactory> =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();

            let brush = dc.CreateSolidColorBrush(&d2d_color(Rgba::new(1.0, 1.0, 1.0, 1.0)), None)?;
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
                local_tex: None,
                local_srv: None,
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
                _font_loader,
                custom_fonts,
                tabular_typo,
                wic,
                brush,
                lg_rim_stroke,
                round_stroke: round_stroke.into(),
                fonts: HashMap::new(),
                dpi_scale,
                phys_w,
                phys_h,
                album_cache_key: String::new(),
                album_bitmap: None,
                image_cache: HashMap::new(),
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
        self.backdrop
            .poll_live_frame(&self.d3d, &self.d3d_ctx, self.liquid_glass.as_ref())
    }

    pub fn release_live_backdrop(&mut self) {
        self.local_tex = None;
        self.local_srv = None;
        if self.backdrop.release_live() {
            self.trim_gpu();
        }
    }

    pub fn trim_gpu(&self) {
        unsafe {
            self.d3d_ctx.Flush();
            if let Ok(dxgi3) = self.d3d.cast::<IDXGIDevice3>() {
                dxgi3.Trim();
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

    pub fn draw_smoked_glass_shell(
        &self,
        r: RectF,
        rad: f32,
        glass_tint: f32,
        tint_top: Rgba,
        tint_bot: Rgba,
        draw_shadow: bool,
    ) {
        if draw_shadow {
            for i in (1..=5).rev() {
                let spread = i as f32 * 3.0;
                let y_off = i as f32 * 1.8;
                let alpha = 0.085 * (6 - i) as f32 / 5.0;
                self.fill_rrect(
                    RectF::new(
                        r.x - spread,
                        r.y - spread * 0.3 + y_off,
                        r.w + spread * 2.0,
                        r.h + spread * 1.45 + y_off,
                    ),
                    rad + spread * 0.5,
                    Rgba::new(0.0, 0.0, 0.0, alpha),
                );
            }
        }
        let alpha = 0.84 + glass_tint.clamp(0.0, 1.0) * 0.14;
        self.fill_rrect_gradient(r, rad, tint_top.with_alpha(alpha), tint_bot.with_alpha(alpha), false);
    }

    /// Optical Liquid Glass surface (6-mip tent blur + squircle SDF + Smooth wallpaper-tinted glass).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_liquid_glass_shell(
        &self,
        r: RectF,
        rad: f32,
        role_id: f32,
        is_light: bool,
        is_capsule: bool,
        blur_px: f32,
        glass_tint: f32,
        tint_top: Rgba,
        tint_bot: Rgba,
        accent: Rgba,
        accent_str: f32,
        cursor: (f32, f32),
        draw_shadow: bool,
    ) {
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
                refraction: if is_capsule { 0.85 } else { 0.65 },
                dispersion: if is_capsule { 0.42 } else { 0.25 },
                blur_px: blur_px * dpi,
                glass_tint,
                role_id,
                is_light,
                is_capsule,
                shadow_alpha: if draw_shadow { if is_light { 0.22 } else { 0.42 } } else { 0.0 },
                shadow_radius_px: (if is_capsule { 18.0 } else { 26.0 }) * dpi,
                shadow_y_px: (if is_capsule { 7.0 } else { 11.0 }) * dpi,
                opacity: 1.0,
                accent_rgb: [accent.r, accent.g, accent.b],
                accent_strength: accent_str,
                backdrop_mode,
                cursor_px: [cursor.0 * dpi, cursor.1 * dpi],
                tint_top: [tint_top.r, tint_top.g, tint_top.b],
                tint_bot: [tint_bot.r, tint_bot.g, tint_bot.b],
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

        self.fill_rrect_gradient(r, rad, tint_top.with_alpha(0.90), tint_bot.with_alpha(0.94), false);
        self.draw_glass_rim(r, rad, 1.0, 0.35);
    }

    /// True glass-on-glass local surface lens (`rust-glass` lifted tab blob & stretching slider droplet).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_local_glass_lens(
        &mut self,
        r: RectF,
        rad: f32,
        refraction: f32,
        dispersion: f32,
        is_light: bool,
        accent: Rgba,
        accent_str: f32,
        cursor: (f32, f32),
        opacity: f32,
    ) {
        if r.w < 4.0 || r.h < 4.0 || opacity <= 0.01 {
            return;
        }
        let Some(lg) = self.liquid_glass.as_ref() else {
            self.fill_rrect(r, rad, accent.with_alpha(0.22 * opacity));
            self.draw_glass_rim(r, rad, 1.1, 0.72 * opacity);
            return;
        };
        let Some(rtv) = self.rtv.as_ref() else {
            return;
        };

        unsafe {
            let Ok(back_tex) = self.swap_chain.GetBuffer::<ID3D11Texture2D>(0) else {
                return;
            };
            if self.local_tex.is_none() || self.local_srv.is_none() {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: self.phys_w.max(1),
                    Height: self.phys_h.max(1),
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                };
                let mut tex = None;
                if self.d3d.CreateTexture2D(&desc, None, Some(&mut tex)).is_ok() {
                    if let Some(t) = tex {
                        let mut srv = None;
                        if self.d3d.CreateShaderResourceView(&t, None, Some(&mut srv)).is_ok() {
                            self.local_tex = Some(t);
                            self.local_srv = srv;
                        }
                    }
                }
            }
            let (Some(local_tex), Some(local_srv)) = (&self.local_tex, &self.local_srv) else {
                return;
            };
            if self.dc.EndDraw(None, None).is_ok() {
                self.d3d_ctx.CopyResource(local_tex, &back_tex);
                let dpi = self.dpi_scale.max(0.5);
                let params = GlassDrawParams {
                    rect_px: [r.x * dpi, r.y * dpi, (r.x + r.w) * dpi, (r.y + r.h) * dpi],
                    rt_size_px: (self.phys_w, self.phys_h),
                    origin_screen_px: (0.0, 0.0),
                    monitor_bounds: RECT {
                        left: 0,
                        top: 0,
                        right: self.phys_w as i32,
                        bottom: self.phys_h as i32,
                    },
                    radius_px: rad * dpi,
                    dpi_scale: dpi,
                    refraction,
                    dispersion,
                    blur_px: 0.0,
                    glass_tint: 0.25,
                    role_id: 5.0,
                    is_light,
                    is_capsule: true,
                    shadow_alpha: 0.0,
                    shadow_radius_px: 1.0,
                    shadow_y_px: 0.0,
                    opacity,
                    accent_rgb: [accent.r, accent.g, accent.b],
                    accent_strength: accent_str,
                    backdrop_mode: GlassBackdropMode::LocalSurface,
                    cursor_px: [cursor.0 * dpi, cursor.1 * dpi],
                    tint_top: [0.0, 0.0, 0.0],
                    tint_bot: [0.0, 0.0, 0.0],
                };
                lg.draw(&self.d3d_ctx, rtv, Some(local_srv), &params);
            }
            self.dc.BeginDraw();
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
            self.local_tex = None;
            self.local_srv = None;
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

    fn pick_font_family(&self, candidates: &[&'static str], fallback: &'static str) -> &'static str {
        unsafe {
            let mut coll = None;
            if self.dwrite.GetSystemFontCollection(&mut coll, false).is_ok() {
                if let Some(c) = coll {
                    for &fam in candidates {
                        let w = wide(fam);
                        let mut idx = 0u32;
                        let mut exists = windows::Win32::Foundation::BOOL(0);
                        if c.FindFamilyName(PCWSTR(w.as_ptr()), &mut idx, &mut exists).is_ok()
                            && exists.as_bool()
                        {
                            return fam;
                        }
                    }
                }
            }
        }
        fallback
    }

    fn load_bundled_fonts(
        dwrite: &IDWriteFactory,
    ) -> (Option<IDWriteInMemoryFontFileLoader>, Option<IDWriteFontCollection>) {
        unsafe {
            let Ok(f5) = dwrite.cast::<IDWriteFactory5>() else {
                return (None, None);
            };
            let Ok(loader) = f5.CreateInMemoryFontFileLoader() else {
                return (None, None);
            };
            if dwrite.RegisterFontFileLoader(&loader).is_err() {
                return (None, None);
            }
            let Ok(builder) = f5.CreateFontSetBuilder() else {
                return (Some(loader), None);
            };
            for bytes in [INTER_TTF, JETBRAINS_MONO_TTF] {
                if let Ok(ff) = loader.CreateInMemoryFontFileReference(
                    dwrite,
                    bytes.as_ptr() as *const _,
                    bytes.len() as u32,
                    None,
                ) {
                    let _ = builder.AddFontFile(&ff);
                }
            }
            let Ok(font_set) = builder.CreateFontSet() else {
                return (Some(loader), None);
            };
            let Ok(coll1): windows::core::Result<IDWriteFontCollection1> =
                f5.CreateFontCollectionFromFontSet(&font_set)
            else {
                return (Some(loader), None);
            };
            let coll: Option<IDWriteFontCollection> = coll1.cast().ok();
            (Some(loader), coll)
        }
    }

    fn init_fonts(&mut self) {
        let has_custom = self.custom_fonts.is_some();
        let ui_disp = if has_custom {
            "Inter"
        } else {
            self.pick_font_family(
                &["SF Pro Display", "Inter", "Segoe UI Variable Display"],
                "Segoe UI Variable Display",
            )
        };
        let ui_text = if has_custom {
            "Inter"
        } else {
            self.pick_font_family(
                &["SF Pro Text", "Inter", "Segoe UI Variable Text", "Segoe UI"],
                "Segoe UI Variable Text",
            )
        };
        let mono_fam = if has_custom {
            "JetBrains Mono"
        } else {
            self.pick_font_family(&["JetBrains Mono", "Cascadia Mono", "Consolas"], "Cascadia Mono")
        };
        let icon_fam = self.pick_font_family(
            &["Segoe Fluent Icons", "Segoe MDL2 Assets"],
            "Segoe Fluent Icons",
        );

        // Optical modern weight & size ramp (Inter / Smooth discipline: Regular 400 body, Medium 500 labels, SemiBold 600 headings)
        let specs: &[(FontSlot, &str, DWRITE_FONT_WEIGHT, f32, bool)] = &[
            (FontSlot::Micro, ui_text, DWRITE_FONT_WEIGHT_NORMAL, 11.0, has_custom),
            (FontSlot::Caption, ui_text, DWRITE_FONT_WEIGHT_MEDIUM, 12.0, has_custom),
            (FontSlot::Body, ui_text, DWRITE_FONT_WEIGHT_NORMAL, 13.0, has_custom),
            (FontSlot::BodySemi, ui_text, DWRITE_FONT_WEIGHT_MEDIUM, 13.2, has_custom),
            (FontSlot::BodyWrap, ui_text, DWRITE_FONT_WEIGHT_NORMAL, 12.6, has_custom),
            (FontSlot::LabelBold, ui_disp, DWRITE_FONT_WEIGHT_SEMI_BOLD, 14.4, has_custom),
            (FontSlot::Greeting, ui_disp, DWRITE_FONT_WEIGHT_SEMI_BOLD, 17.5, has_custom),
            (FontSlot::Title, ui_disp, DWRITE_FONT_WEIGHT_SEMI_BOLD, 15.8, has_custom),
            (FontSlot::Clock, ui_disp, DWRITE_FONT_WEIGHT_SEMI_BOLD, 24.0, has_custom),
            (FontSlot::Display, ui_disp, DWRITE_FONT_WEIGHT_SEMI_BOLD, 22.0, has_custom),
            (FontSlot::MonoSmall, mono_fam, DWRITE_FONT_WEIGHT_NORMAL, 11.2, has_custom),
            (FontSlot::MonoBody, mono_fam, DWRITE_FONT_WEIGHT_MEDIUM, 12.2, has_custom),
            (FontSlot::CaptionWrap, ui_text, DWRITE_FONT_WEIGHT_NORMAL, 11.8, has_custom),
            (FontSlot::IconSm, icon_fam, DWRITE_FONT_WEIGHT_NORMAL, 12.5, false),
            (FontSlot::IconMd, icon_fam, DWRITE_FONT_WEIGHT_NORMAL, 16.5, false),
            (FontSlot::IconLg, icon_fam, DWRITE_FONT_WEIGHT_NORMAL, 20.0, false),
        ];
        let aligns = [
            (0u8, DWRITE_TEXT_ALIGNMENT_LEADING),
            (1u8, DWRITE_TEXT_ALIGNMENT_CENTER),
            (2u8, DWRITE_TEXT_ALIGNMENT_TRAILING),
        ];
        let locale = wide("en-US");
        for &(slot, family, weight, size, use_custom) in specs {
            let fam_w = wide(family);
            let is_wrap = matches!(slot, FontSlot::CaptionWrap | FontSlot::BodyWrap);
            let coll_ref = if use_custom { self.custom_fonts.as_ref() } else { None };
            for &(a_id, a_val) in &aligns {
                if let Ok(fmt) = unsafe {
                    self.dwrite.CreateTextFormat(
                        PCWSTR(fam_w.as_ptr()),
                        coll_ref,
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

    pub fn stroke_polyline(&self, pts: &[(f32, f32)], closed: bool, width: f32, c: Rgba) {
        if pts.len() < 2 {
            return;
        }
        unsafe {
            if let Ok(path) = self.factory.CreatePathGeometry() {
                if let Ok(sink) = path.Open() {
                    sink.BeginFigure(
                        D2D_POINT_2F { x: pts[0].0, y: pts[0].1 },
                        D2D1_FIGURE_BEGIN_HOLLOW,
                    );
                    for &(x, y) in &pts[1..] {
                        sink.AddLine(D2D_POINT_2F { x, y });
                    }
                    sink.EndFigure(if closed {
                        D2D1_FIGURE_END_CLOSED
                    } else {
                        D2D1_FIGURE_END_OPEN
                    });
                    let _ = sink.Close();
                    self.set_brush(c);
                    self.dc
                        .DrawGeometry(&path, &self.brush, width, Some(&self.round_stroke));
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
                        D2D_POINT_2F { x: pts[0].0, y: pts[0].1 },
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

    pub fn stroke_rrect_round(&self, r: RectF, rad: f32, width: f32, c: Rgba) {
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
            self.dc
                .DrawRoundedRectangle(&rr, &self.brush, width, Some(&self.round_stroke));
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
        unsafe {
            if let Ok(layout) = self.dwrite.CreateTextLayout(&utf16, fmt, r.w, r.h) {
                let range = DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: utf16.len() as u32,
                };
                if let Some(typo) = &self.tabular_typo {
                    let _ = layout.SetTypography(typo, range);
                }
                let track = match slot {
                    FontSlot::Clock => -0.45f32,
                    FontSlot::Display => -0.35,
                    FontSlot::Greeting => -0.25,
                    FontSlot::Title => -0.20,
                    FontSlot::LabelBold => -0.12,
                    FontSlot::BodySemi => -0.06,
                    FontSlot::Micro => 0.05,
                    _ => 0.0,
                };
                if track.abs() > 0.001 {
                    if let Ok(l1) = layout.cast::<IDWriteTextLayout1>() {
                        let _ = l1.SetCharacterSpacing(0.0, track, 0.0, range);
                    }
                }
                self.dc.DrawTextLayout(
                    D2D_POINT_2F { x: r.x, y: r.y },
                    &layout,
                    &self.brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                );
                return;
            }
            let dr = D2D_RECT_F {
                left: r.x,
                top: r.y,
                right: r.x + r.w,
                bottom: r.y + r.h,
            };
            self.dc.DrawText(
                &utf16,
                fmt,
                &dr,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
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

    fn decode_file_bitmap(&self, path: &str) -> Option<ID2D1Bitmap> {
        let wic = self.wic.as_ref()?;
        let w = wide(path);
        unsafe {
            let decoder = wic
                .CreateDecoderFromFilename(
                    PCWSTR(w.as_ptr()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnLoad,
                )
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

    /// Cached WIC image renderer for Clipboard thumbnails, preview pane, and Screenshot Pill.
    pub fn draw_image_file(&mut self, path: &str, r: RectF, rad: f32, contain: bool) -> bool {
        if path.is_empty() {
            return false;
        }
        if !self.image_cache.contains_key(path) {
            if self.image_cache.len() >= 32 {
                self.image_cache.clear();
            }
            let bmp = self.decode_file_bitmap(path);
            self.image_cache.insert(path.to_string(), bmp);
        }
        let Some(Some(bmp)) = self.image_cache.get(path) else {
            return false;
        };
        unsafe {
            let sz = bmp.GetSize();
            if sz.width <= 1.0 || sz.height <= 1.0 {
                return false;
            }
            let sx = r.w / sz.width;
            let sy = r.h / sz.height;
            let scale = if contain { sx.min(sy) } else { sx.max(sy) };
            let dw = sz.width * scale;
            let dh = sz.height * scale;
            let dx = r.x + (r.w - dw) * 0.5;
            let dy = r.y + (r.h - dh) * 0.5;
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
                let target = if contain {
                    RectF::new(dx, dy, dw, dh)
                } else {
                    r
                };
                let rr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: target.x,
                        top: target.y,
                        right: target.x + target.w,
                        bottom: target.y + target.h,
                    },
                    radiusX: rad,
                    radiusY: rad,
                };
                self.dc.FillRoundedRectangle(&rr, &bbrush);
                return true;
            }
        }
        false
    }

    /// Smooth-style radial light bloom expanding from the exact cursor click point, clipped to control.
    pub fn draw_click_ripple(&self, rp: &ClickRipple, now: Instant) {
        let Some(t) = rp.progress(now) else {
            return;
        };
        let ease = 1.0 - (1.0 - t).powi(3);
        let rad = (8.0 + rp.max_r * ease).max(4.0);
        let alpha = (1.0 - t) * (1.0 - t) * rp.color.a;
        if alpha <= 0.004 {
            return;
        }
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: d2d_color(rp.color.with_alpha(alpha)),
            },
            D2D1_GRADIENT_STOP {
                position: 0.62,
                color: d2d_color(rp.color.with_alpha(alpha * 0.45)),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: d2d_color(rp.color.with_alpha(0.0)),
            },
        ];
        unsafe {
            if let Ok(coll) = ID2D1RenderTarget::CreateGradientStopCollection(
                &self.dc,
                &stops,
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            ) {
                let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: D2D_POINT_2F { x: rp.cx, y: rp.cy },
                    gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                    radiusX: rad,
                    radiusY: rad,
                };
                if let Ok(grad) = self.dc.CreateRadialGradientBrush(&props, None, &coll) {
                    let b: &ID2D1RadialGradientBrush = &grad;
                    let rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: rp.clip.x,
                            top: rp.clip.y,
                            right: rp.clip.x + rp.clip.w,
                            bottom: rp.clip.y + rp.clip.h,
                        },
                        radiusX: rp.clip_rad,
                        radiusY: rp.clip_rad,
                    };
                    self.dc.FillRoundedRectangle(&rr, b);
                }
            }
        }
    }

    /// Saves the current swapchain backbuffer to a PNG file (either transparent RGBA or over a test wallpaper).
    pub fn save_backbuffer_png(&self, out_path: &str, light_bg: bool, transparent: bool) -> bool {
        let Some(wic) = self.wic.as_ref() else {
            return false;
        };
        unsafe {
            let Ok(back_tex) = self.swap_chain.GetBuffer::<ID3D11Texture2D>(0) else {
                return false;
            };
            let desc = D3D11_TEXTURE2D_DESC {
                Width: self.phys_w.max(1),
                Height: self.phys_h.max(1),
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut staging = None;
            if self.d3d.CreateTexture2D(&desc, None, Some(&mut staging)).is_err() {
                return false;
            }
            let Some(staging) = staging else {
                return false;
            };
            self.d3d_ctx.CopyResource(&staging, &back_tex);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if self.d3d_ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).is_err() {
                return false;
            }
            let w = self.phys_w as usize;
            let h = self.phys_h as usize;
            let pitch = mapped.RowPitch as usize;
            let src = std::slice::from_raw_parts(mapped.pData as *const u8, pitch * h);
            let mut out = vec![0u8; w * h * 4];
            for y in 0..h {
                let fy = y as f32 / h.max(1) as f32;
                for x in 0..w {
                    let fx = x as f32 / w.max(1) as f32;
                    let si = y * pitch + x * 4;
                    let di = (y * w + x) * 4;
                    if transparent {
                        // Un-premultiply PBGRA -> straight BGRA for PNG alpha
                        let a = src[si + 3];
                        if a == 0 {
                            out[di] = 0;
                            out[di + 1] = 0;
                            out[di + 2] = 0;
                            out[di + 3] = 0;
                        } else {
                            let inv_a = 255.0 / a as f32;
                            out[di] = ((src[si] as f32) * inv_a).clamp(0.0, 255.0) as u8;
                            out[di + 1] = ((src[si + 1] as f32) * inv_a).clamp(0.0, 255.0) as u8;
                            out[di + 2] = ((src[si + 2] as f32) * inv_a).clamp(0.0, 255.0) as u8;
                            out[di + 3] = a;
                        }
                    } else {
                        let (br, bg, bb) = if light_bg {
                            (
                                (245.0 - fx * 35.0 + fy * 10.0).clamp(0.0, 255.0),
                                (212.0 + fx * 12.0 - fy * 16.0).clamp(0.0, 255.0),
                                (204.0 + fx * 42.0).clamp(0.0, 255.0),
                            )
                        } else {
                            (
                                (40.0 + fx * 145.0 - fy * 18.0).clamp(0.0, 255.0),
                                (44.0 + fx * 36.0 + fy * 34.0).clamp(0.0, 255.0),
                                (148.0 + (1.0 - fx) * 58.0 - fy * 22.0).clamp(0.0, 255.0),
                            )
                        };
                        let a = src[si + 3] as f32 / 255.0;
                        let inv = 1.0 - a;
                        out[di] = (src[si] as f32 + bb * inv).clamp(0.0, 255.0) as u8;
                        out[di + 1] = (src[si + 1] as f32 + bg * inv).clamp(0.0, 255.0) as u8;
                        out[di + 2] = (src[si + 2] as f32 + br * inv).clamp(0.0, 255.0) as u8;
                        out[di + 3] = 255;
                    }
                }
            }
            self.d3d_ctx.Unmap(&staging, 0);

            let Ok(stream) = wic.CreateStream() else { return false; };
            let wp = wide(out_path);
            if stream.InitializeFromFilename(PCWSTR(wp.as_ptr()), windows::Win32::Foundation::GENERIC_WRITE.0).is_err() {
                return false;
            }
            let Ok(enc) = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()) else { return false; };
            if enc.Initialize(&stream, WICBitmapEncoderNoCache).is_err() { return false; }
            let mut frame = None;
            if enc.CreateNewFrame(&mut frame, std::ptr::null_mut()).is_err() { return false; }
            let Some(frame) = frame else { return false; };
            if frame.Initialize(None).is_err() { return false; }
            if frame.SetSize(self.phys_w, self.phys_h).is_err() { return false; }
            let mut fmt = GUID_WICPixelFormat32bppBGRA;
            if frame.SetPixelFormat(&mut fmt).is_err() { return false; }
            if frame.WritePixels(self.phys_h, self.phys_w * 4, &out).is_err() { return false; }
            if frame.Commit().is_err() { return false; }
            enc.Commit().is_ok()
        }
    }
}
