use super::liquid_glass::LiquidGlassRenderer;
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_TEXTURE2D;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView, ID3D11ShaderResourceView,
    ID3D11Texture2D, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX,
    D3D11_RENDER_TARGET_VIEW_DESC, D3D11_RENDER_TARGET_VIEW_DESC_0, D3D11_RTV_DIMENSION_TEXTURE2D,
    D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_TEX2D_RTV,
    D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIOutput1, IDXGIOutputDuplication, DXGI_ERROR_WAIT_TIMEOUT,
    DXGI_OUTDUPL_FRAME_INFO,
};

const RETRY_BACKOFF: Duration = Duration::from_millis(1500);
const PYRAMID_MIPS: u32 = 6;
const MAX_CAPTURE_HEIGHT: u32 = 1200;

/// GPU live-backdrop provider with a 6-level tent-filter blur pyramid (`rust-glass` style).
/// Captures only the top notch strip (max 820px tall) via zero-CPU-copy DXGI Desktop Duplication.
pub struct BackdropManager {
    dupl: Option<IDXGIOutputDuplication>,
    live_tex: Option<ID3D11Texture2D>,
    live_srv: Option<ID3D11ShaderResourceView>,
    mip_srvs: Vec<ID3D11ShaderResourceView>,
    mip_rtvs: Vec<ID3D11RenderTargetView>,
    live_tex_w: u32,
    live_tex_h: u32,
    live_tex_fmt: u32,
    live_bounds: RECT,
    has_live_frame: bool,
    retry_after: Option<Instant>,
}

impl BackdropManager {
    pub fn new(mon_bounds: RECT) -> Self {
        Self {
            dupl: None,
            live_tex: None,
            live_srv: None,
            mip_srvs: Vec::new(),
            mip_rtvs: Vec::new(),
            live_tex_w: 0,
            live_tex_h: 0,
            live_tex_fmt: 0,
            live_bounds: mon_bounds,
            has_live_frame: false,
            retry_after: None,
        }
    }

    pub fn active_live_backdrop(
        &self,
        win_center_px: (i32, i32),
    ) -> Option<(&ID3D11ShaderResourceView, RECT)> {
        if !self.has_live_frame {
            return None;
        }
        let srv = self.live_srv.as_ref()?;
        let b = self.live_bounds;
        if win_center_px.0 >= b.left
            && win_center_px.0 < b.right
            && win_center_px.1 >= b.top
            && win_center_px.1 < b.bottom
        {
            Some((srv, b))
        } else {
            None
        }
    }

    pub fn release_live(&mut self) -> bool {
        let had = self.dupl.is_some() || self.live_tex.is_some() || self.live_srv.is_some();
        if !had && !self.has_live_frame && self.retry_after.is_none() {
            return false;
        }
        self.dupl = None;
        self.live_tex = None;
        self.live_srv = None;
        self.mip_srvs.clear();
        self.mip_rtvs.clear();
        self.live_tex_w = 0;
        self.live_tex_h = 0;
        self.live_tex_fmt = 0;
        self.has_live_frame = false;
        self.retry_after = None;
        had
    }

    pub fn on_display_changed(&mut self, mon_bounds: RECT) -> bool {
        let released = self.release_live();
        self.live_bounds = mon_bounds;
        released
    }

    pub fn poll_live_frame(
        &mut self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        lg: Option<&LiquidGlassRenderer>,
    ) -> bool {
        if self.dupl.is_none() {
            if let Some(until) = self.retry_after {
                if Instant::now() < until {
                    return false;
                }
            }
            if !self.init_duplication(device) {
                self.retry_after = Some(Instant::now() + RETRY_BACKOFF);
                return false;
            }
        }

        let Some(dupl) = self.dupl.clone() else {
            return false;
        };

        let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut desktop_res = None;
        let acquire = unsafe { dupl.AcquireNextFrame(0, &mut frame_info, &mut desktop_res) };

        match acquire {
            Err(err) if err.code() == DXGI_ERROR_WAIT_TIMEOUT => false,
            Err(_) => {
                self.dupl = None;
                self.has_live_frame = false;
                self.retry_after = Some(Instant::now() + RETRY_BACKOFF);
                false
            }
            Ok(()) => {
                let mut updated = false;
                let has_visual_update = frame_info.LastPresentTime != 0
                    || frame_info.TotalMetadataBufferSize > 0
                    || !self.has_live_frame;

                if has_visual_update {
                    if let Some(res) = desktop_res {
                        if let Ok(src_tex) = res.cast::<ID3D11Texture2D>() {
                            updated = self.copy_and_blur(device, ctx, &src_tex, lg);
                        }
                    }
                }
                unsafe {
                    let _ = dupl.ReleaseFrame();
                }
                updated
            }
        }
    }

    fn init_duplication(&mut self, device: &ID3D11Device) -> bool {
        unsafe {
            let Ok(dxgi_device) = device.cast::<IDXGIDevice>() else {
                return false;
            };
            let Ok(adapter) = dxgi_device.GetAdapter() else {
                return false;
            };

            let mut primary_output = None;
            let mut primary_bounds = self.live_bounds;
            let mut primary_rotated = false;
            let mut idx = 0u32;
            while let Ok(output) = adapter.EnumOutputs(idx) {
                if let Ok(desc) = output.GetDesc() {
                    let r = desc.DesktopCoordinates;
                    if primary_output.is_none() || (r.left == 0 && r.top == 0) {
                        primary_output = Some(output);
                        primary_bounds = r;
                        primary_rotated = desc.Rotation != DXGI_MODE_ROTATION_IDENTITY
                            && desc.Rotation != DXGI_MODE_ROTATION_UNSPECIFIED;
                        if r.left == 0 && r.top == 0 {
                            break;
                        }
                    }
                }
                idx += 1;
            }

            if primary_rotated {
                self.retry_after = Some(Instant::now() + Duration::from_secs(30));
                return false;
            }

            let Some(output) = primary_output else {
                return false;
            };
            let Ok(output1) = output.cast::<IDXGIOutput1>() else {
                return false;
            };
            let Ok(dupl) = output1.DuplicateOutput(device) else {
                return false;
            };

            self.dupl = Some(dupl);
            self.live_bounds = primary_bounds;
            self.retry_after = None;
            true
        }
    }

    fn copy_and_blur(
        &mut self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        src_tex: &ID3D11Texture2D,
        lg: Option<&LiquidGlassRenderer>,
    ) -> bool {
        unsafe {
            let mut src_desc = D3D11_TEXTURE2D_DESC::default();
            src_tex.GetDesc(&mut src_desc);
            if src_desc.Width == 0 || src_desc.Height == 0 {
                return false;
            }

            let cap_w = src_desc.Width;
            let cap_h = src_desc.Height.min(MAX_CAPTURE_HEIGHT);
            let fmt_raw = src_desc.Format.0 as u32;
            let need_realloc = self.live_tex.is_none()
                || self.live_srv.is_none()
                || self.live_tex_w != cap_w
                || self.live_tex_h != cap_h
                || self.live_tex_fmt != fmt_raw;

            if need_realloc {
                let dst_desc = D3D11_TEXTURE2D_DESC {
                    Width: cap_w,
                    Height: cap_h,
                    MipLevels: PYRAMID_MIPS,
                    ArraySize: 1,
                    Format: src_desc.Format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                };
                let mut tex = None;
                if device.CreateTexture2D(&dst_desc, None, Some(&mut tex)).is_err() {
                    return false;
                }
                let Some(tex) = tex else {
                    return false;
                };

                let full_srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                    Format: src_desc.Format,
                    ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                        Texture2D: D3D11_TEX2D_SRV {
                            MostDetailedMip: 0,
                            MipLevels: PYRAMID_MIPS,
                        },
                    },
                };
                let mut srv = None;
                if device
                    .CreateShaderResourceView(&tex, Some(&full_srv_desc), Some(&mut srv))
                    .is_err()
                {
                    return false;
                }
                let Some(srv) = srv else {
                    return false;
                };

                let mut mip_srvs = Vec::with_capacity(PYRAMID_MIPS as usize);
                let mut mip_rtvs = Vec::with_capacity(PYRAMID_MIPS as usize);
                for m in 0..PYRAMID_MIPS {
                    let sdesc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                        Format: src_desc.Format,
                        ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                        Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                            Texture2D: D3D11_TEX2D_SRV {
                                MostDetailedMip: m,
                                MipLevels: 1,
                            },
                        },
                    };
                    let rdesc = D3D11_RENDER_TARGET_VIEW_DESC {
                        Format: src_desc.Format,
                        ViewDimension: D3D11_RTV_DIMENSION_TEXTURE2D,
                        Anonymous: D3D11_RENDER_TARGET_VIEW_DESC_0 {
                            Texture2D: D3D11_TEX2D_RTV { MipSlice: m },
                        },
                    };
                    let mut ms = None;
                    let mut mr = None;
                    if device.CreateShaderResourceView(&tex, Some(&sdesc), Some(&mut ms)).is_ok()
                        && device.CreateRenderTargetView(&tex, Some(&rdesc), Some(&mut mr)).is_ok()
                    {
                        if let (Some(ms), Some(mr)) = (ms, mr) {
                            mip_srvs.push(ms);
                            mip_rtvs.push(mr);
                        }
                    }
                }

                self.live_tex = Some(tex);
                self.live_srv = Some(srv);
                self.mip_srvs = mip_srvs;
                self.mip_rtvs = mip_rtvs;
                self.live_tex_w = cap_w;
                self.live_tex_h = cap_h;
                self.live_tex_fmt = fmt_raw;
                self.live_bounds.right = self.live_bounds.left + cap_w as i32;
                self.live_bounds.bottom = self.live_bounds.top + cap_h as i32;
            }

            if let Some(dst_tex) = &self.live_tex {
                let src_box = D3D11_BOX {
                    left: 0,
                    top: 0,
                    front: 0,
                    right: cap_w,
                    bottom: cap_h,
                    back: 1,
                };
                ctx.CopySubresourceRegion(dst_tex, 0, 0, 0, 0, src_tex, 0, Some(&src_box));
                if let Some(lg) = lg {
                    lg.build_blur_pyramid(ctx, &self.mip_srvs, &self.mip_rtvs, cap_w, cap_h);
                }
                self.has_live_frame = true;
                true
            } else {
                false
            }
        }
    }
}
