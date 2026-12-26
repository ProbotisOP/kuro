use super::{Rgba, SurfaceTheme};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

pub const DEFAULT_ACCENT_RGB: [u8; 3] = [139, 124, 246]; // Soft harmonic violet fallback

impl Rgba {
    pub const WHITE: Rgba = Rgba::new(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Rgba = Rgba::new(0.0, 0.0, 0.0, 1.0);

    pub const fn rgb_hex(hex: u32) -> Self {
        Self {
            r: ((hex >> 16) & 255) as f32 / 255.0,
            g: ((hex >> 8) & 255) as f32 / 255.0,
            b: (hex & 255) as f32 / 255.0,
            a: 1.0,
        }
    }

    pub fn mix(self, o: Rgba, t: f32) -> Rgba {
        let t = t.clamp(0.0, 1.0);
        Rgba {
            r: self.r + (o.r - self.r) * t,
            g: self.g + (o.g - self.g) * t,
            b: self.b + (o.b - self.b) * t,
            a: self.a + (o.a - self.a) * t,
        }
    }

    pub fn luminance(self) -> f32 {
        let f = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }

    pub fn contrast(self, o: Rgba) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    pub fn hsl(self) -> (f32, f32, f32) {
        let mx = self.r.max(self.g).max(self.b);
        let mn = self.r.min(self.g).min(self.b);
        let l = (mx + mn) * 0.5;
        let d = mx - mn;
        if d < 1e-5 {
            return (0.0, 0.0, l);
        }
        let s = (d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5)).min(1.0);
        let h = if (mx - self.r).abs() < 1e-6 {
            ((self.g - self.b) / d).rem_euclid(6.0)
        } else if (mx - self.g).abs() < 1e-6 {
            (self.b - self.r) / d + 2.0
        } else {
            (self.r - self.g) / d + 4.0
        };
        (h * 60.0, s, l)
    }

    pub fn from_hsl(h: f32, s: f32, l: f32) -> Rgba {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
        let (r, g, b) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c * 0.5;
        Rgba::new(r + m, g + m, b + m, 1.0)
    }

    pub fn to_rgb_u8(self) -> [u8; 3] {
        [
            (self.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }
}

pub fn vivid(c: Rgba) -> Rgba {
    let (h, s, l) = c.hsl();
    let mut out = Rgba::from_hsl(h, s.clamp(0.54, 0.84), l.clamp(0.60, 0.70));
    let dark_bg = Rgba::rgb_hex(0x131318);
    for _ in 0..8 {
        if out.contrast(dark_bg) >= 5.0 {
            break;
        }
        out = out.mix(Rgba::WHITE, 0.08);
    }
    out
}

pub fn accent_from_rgba(rgba: &[u8]) -> Option<Rgba> {
    let mut w = [0f32; 36];
    let mut sum = [(0f32, 0f32, 0f32); 36];
    let mut n = 0f32;
    for px in rgba.chunks_exact(4) {
        if px[3] <= 128 {
            continue;
        }
        let c = Rgba::from_rgb(px[0], px[1], px[2], 1.0);
        let (h, s, l) = c.hsl();
        n += 1.0;
        let k = s * (1.0 - (2.0 * l - 1.0).abs()).powf(0.7);
        if k < 0.06 {
            continue;
        }
        let idx = ((h / 10.0) as usize) % 36;
        w[idx] += k;
        sum[idx].0 += c.r * k;
        sum[idx].1 += c.g * k;
        sum[idx].2 += c.b * k;
    }
    let smooth = |i: usize| w[i] + 0.6 * (w[(i + 1) % 36] + w[(i + 35) % 36]);
    let best = (0..36).max_by(|&a, &b| smooth(a).total_cmp(&smooth(b)))?;
    if w[best] < n * 0.004 || w[best] == 0.0 {
        return None;
    }
    let c = Rgba::new(sum[best].0 / w[best], sum[best].1 / w[best], sum[best].2 / w[best], 1.0);
    Some(vivid(c))
}

pub fn sample_wallpaper_accent() -> [u8; 3] {
    let Some(path) = current_wallpaper_path() else {
        return DEFAULT_ACCENT_RGB;
    };
    decode_wallpaper_accent(&path)
        .map(|c| c.to_rgb_u8())
        .unwrap_or(DEFAULT_ACCENT_RGB)
}

fn current_wallpaper_path() -> Option<String> {
    let mut buf = [0u16; 520];
    unsafe {
        if SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
        {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = String::from_utf16_lossy(&buf[..len]);
            if !s.is_empty() && std::path::Path::new(&s).is_file() {
                return Some(s);
            }
        }
    }
    None
}

fn decode_wallpaper_accent(path: &str) -> Option<Rgba> {
    unsafe {
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let decoder = wic
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, 64, 64, WICBitmapInterpolationModeFant)
            .ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .ok()?;
        let mut pixels = vec![0u8; 64 * 64 * 4];
        conv.CopyPixels(std::ptr::null(), 64 * 4, &mut pixels).ok()?;
        accent_from_rgba(&pixels)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Rgba,
    pub bg_card: Rgba,
    pub bg_card_hover: Rgba,
    pub bg_chip: Rgba,
    pub well: Rgba,
    pub raised: Rgba,
    pub track: Rgba,
    pub glow: Rgba,
    pub border: Rgba,
    pub rim_top: Rgba,
    pub glass_top: Rgba,
    pub glass_bot: Rgba,
    pub ink: Rgba,
    pub ink_muted: Rgba,
    pub ink_dim: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub green: Rgba,
    pub amber: Rgba,
    pub red: Rgba,
    pub blue: Rgba,
    pub purple: Rgba,
    pub is_light: bool,
    pub is_glass: bool,
}

impl Palette {
    pub fn build(theme: SurfaceTheme, wallpaper_rgb: [u8; 3], manual_accent: Option<[u8; 3]>) -> Self {
        let base_rgb = manual_accent.unwrap_or(wallpaper_rgb);
        let raw_accent = vivid(Rgba::from_rgb(base_rgb[0], base_rgb[1], base_rgb[2], 1.0));
        let (h, _, _) = raw_accent.hsl();

        match theme {
            SurfaceTheme::Obsidian => {
                let on_accent = if raw_accent.contrast(Rgba::rgb_hex(0x101014))
                    >= raw_accent.contrast(Rgba::WHITE)
                {
                    Rgba::rgb_hex(0x101014)
                } else {
                    Rgba::WHITE
                };
                let g_top = Rgba::from_hsl(h, 0.14, 0.068);
                let g_bot = Rgba::from_hsl(h, 0.18, 0.048);
                Self {
                    bg: Rgba::new(g_top.r, g_top.g, g_top.b, 0.96),
                    bg_card: Rgba::new(1.0, 1.0, 1.0, 0.06),
                    bg_card_hover: Rgba::new(1.0, 1.0, 1.0, 0.115),
                    bg_chip: Rgba::new(1.0, 1.0, 1.0, 0.105),
                    well: Rgba::new(1.0, 1.0, 1.0, 0.062),
                    raised: Rgba::new(1.0, 1.0, 1.0, 0.17),
                    track: Rgba::new(1.0, 1.0, 1.0, 0.12),
                    glow: Rgba::new(1.0, 1.0, 1.0, 0.065),
                    border: Rgba::new(1.0, 1.0, 1.0, 0.10),
                    rim_top: Rgba::new(1.0, 1.0, 1.0, 0.18),
                    glass_top: g_top,
                    glass_bot: g_bot,
                    ink: Rgba::rgb_hex(0xf6f6f8),
                    ink_muted: Rgba::new(1.0, 1.0, 1.0, 0.66),
                    ink_dim: Rgba::new(1.0, 1.0, 1.0, 0.42),
                    accent: raw_accent,
                    on_accent,
                    green: Rgba::rgb_hex(0x4ade80),
                    amber: Rgba::rgb_hex(0xfbbf24),
                    red: Rgba::rgb_hex(0xf87171),
                    blue: Rgba::rgb_hex(0x60a5fa),
                    purple: Rgba::rgb_hex(0xc084fc),
                    is_light: false,
                    is_glass: false,
                }
            }
            SurfaceTheme::Glass => {
                // Smooth-grade wallpaper-tinted velvety dark glass
                let on_accent = if raw_accent.contrast(Rgba::rgb_hex(0x101014))
                    >= raw_accent.contrast(Rgba::WHITE)
                {
                    Rgba::rgb_hex(0x101014)
                } else {
                    Rgba::WHITE
                };
                let g_top = Rgba::from_hsl(h, 0.18, 0.082);
                let g_bot = Rgba::from_hsl(h, 0.22, 0.056);
                Self {
                    bg: Rgba::new(g_top.r, g_top.g, g_top.b, 0.72),
                    bg_card: Rgba::new(1.0, 1.0, 1.0, 0.065),
                    bg_card_hover: Rgba::new(1.0, 1.0, 1.0, 0.125),
                    bg_chip: Rgba::new(1.0, 1.0, 1.0, 0.115),
                    well: Rgba::new(1.0, 1.0, 1.0, 0.068),
                    raised: Rgba::new(1.0, 1.0, 1.0, 0.18),
                    track: Rgba::new(1.0, 1.0, 1.0, 0.13),
                    glow: Rgba::new(1.0, 1.0, 1.0, 0.068),
                    border: Rgba::new(1.0, 1.0, 1.0, 0.095),
                    rim_top: Rgba::new(1.0, 1.0, 1.0, 0.20),
                    glass_top: g_top,
                    glass_bot: g_bot,
                    ink: Rgba::rgb_hex(0xf6f6f8),
                    ink_muted: Rgba::new(1.0, 1.0, 1.0, 0.66),
                    ink_dim: Rgba::new(1.0, 1.0, 1.0, 0.42),
                    accent: raw_accent,
                    on_accent,
                    green: Rgba::rgb_hex(0x4ade80),
                    amber: Rgba::rgb_hex(0xfbbf24),
                    red: Rgba::rgb_hex(0xf87171),
                    blue: Rgba::rgb_hex(0x60a5fa),
                    purple: Rgba::rgb_hex(0xc084fc),
                    is_light: false,
                    is_glass: true,
                }
            }
            SurfaceTheme::Light => {
                // Smooth-grade airy porcelain-tinted light glass
                let mut light_accent = raw_accent;
                for _ in 0..10 {
                    if light_accent.contrast(Rgba::WHITE) >= 4.5 {
                        break;
                    }
                    light_accent = light_accent.mix(Rgba::BLACK, 0.07);
                }
                let g_top = Rgba::from_hsl(h, 0.26, 0.965);
                let g_bot = g_top.mix(Rgba::from_hsl(h, 0.30, 0.905), 0.55);
                Self {
                    bg: Rgba::new(g_top.r, g_top.g, g_top.b, 0.84),
                    bg_card: Rgba::new(1.0, 1.0, 1.0, 0.50),
                    bg_card_hover: Rgba::new(1.0, 1.0, 1.0, 0.72),
                    bg_chip: Rgba::new(0.0, 0.0, 0.0, 0.065),
                    well: Rgba::new(0.0, 0.0, 0.0, 0.055),
                    raised: Rgba::new(1.0, 1.0, 1.0, 0.90),
                    track: Rgba::new(0.0, 0.0, 0.0, 0.085),
                    glow: Rgba::new(0.0, 0.0, 0.0, 0.045),
                    border: Rgba::new(0.0, 0.0, 0.0, 0.085),
                    rim_top: Rgba::new(1.0, 1.0, 1.0, 0.78),
                    glass_top: g_top,
                    glass_bot: g_bot,
                    ink: Rgba::rgb_hex(0x16161a),
                    ink_muted: Rgba::new(0.0, 0.0, 0.0, 0.62),
                    ink_dim: Rgba::new(0.0, 0.0, 0.0, 0.44),
                    accent: light_accent,
                    on_accent: Rgba::WHITE,
                    green: Rgba::rgb_hex(0x16a34a),
                    amber: Rgba::rgb_hex(0xb45309),
                    red: Rgba::rgb_hex(0xdc2626),
                    blue: Rgba::rgb_hex(0x2563eb),
                    purple: Rgba::rgb_hex(0x7c3aed),
                    is_light: true,
                    is_glass: true,
                }
            }
        }
    }
}
