use windows::core::{s, PCSTR, Result};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCompile, D3DCOMPILE_OPTIMIZATION_LEVEL3};
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11BlendState, ID3D11Buffer, ID3D11DepthStencilState, ID3D11Device, ID3D11DeviceContext,
    ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11SamplerState,
    ID3D11ShaderResourceView, ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER, D3D11_BLEND_DESC,
    D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_BUFFER_DESC,
    D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_NEVER, D3D11_CPU_ACCESS_WRITE,
    D3D11_CULL_NONE, D3D11_DEPTH_STENCIL_DESC, D3D11_FILL_SOLID, D3D11_FILTER_MIN_MAG_MIP_LINEAR,
    D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_WRITE_DISCARD, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC, D3D11_TEXTURE_ADDRESS_CLAMP,
    D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT,
};

const LIQUID_GLASS_HLSL: &str = include_str!("shaders/liquid_glass.hlsl");

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct GlassCBuffer {
    rect_px: [f32; 4],
    surface_and_win: [f32; 4],
    monitor_bounds: [f32; 4],
    shape_and_optics: [f32; 4],
    frost_and_tint: [f32; 4],
    shadow_and_op: [f32; 4],
    accent_params: [f32; 4],
    mode_params: [f32; 4],
    tint_top: [f32; 4],
    tint_bot: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropMode {
    None = 0,
    Desktop = 1,
    LocalSurface = 2,
}

#[derive(Debug, Clone, Copy)]
pub struct GlassDrawParams {
    pub rect_px: [f32; 4],
    pub rt_size_px: (u32, u32),
    pub origin_screen_px: (f32, f32),
    pub monitor_bounds: RECT,
    pub radius_px: f32,
    pub dpi_scale: f32,
    pub refraction: f32,
    pub dispersion: f32,
    pub blur_px: f32,
    pub glass_tint: f32,
    pub role_id: f32,
    pub is_light: bool,
    pub is_capsule: bool,
    pub shadow_alpha: f32,
    pub shadow_radius_px: f32,
    pub shadow_y_px: f32,
    pub opacity: f32,
    pub accent_rgb: [f32; 3],
    pub accent_strength: f32,
    pub backdrop_mode: BackdropMode,
    pub cursor_px: [f32; 2],
    pub tint_top: [f32; 3],
    pub tint_bot: [f32; 3],
}

pub struct LiquidGlassRenderer {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    ps_blur: ID3D11PixelShader,
    cbuf: ID3D11Buffer,
    sampler: ID3D11SamplerState,
    blend_state: ID3D11BlendState,
    replace_blend_state: ID3D11BlendState,
    raster_state: ID3D11RasterizerState,
    raster_no_scissor: ID3D11RasterizerState,
    depth_state: ID3D11DepthStencilState,
}

impl LiquidGlassRenderer {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        unsafe {
            let vs_blob = compile_shader(LIQUID_GLASS_HLSL, s!("VSMain"), s!("vs_5_0"))?;
            let ps_blob = compile_shader(LIQUID_GLASS_HLSL, s!("PSMain"), s!("ps_5_0"))?;
            let blur_blob = compile_shader(LIQUID_GLASS_HLSL, s!("PSBlur"), s!("ps_5_0"))?;

            let mut vs = None;
            device.CreateVertexShader(
                std::slice::from_raw_parts(vs_blob.GetBufferPointer() as *const u8, vs_blob.GetBufferSize()),
                None,
                Some(&mut vs),
            )?;
            let mut ps = None;
            device.CreatePixelShader(
                std::slice::from_raw_parts(ps_blob.GetBufferPointer() as *const u8, ps_blob.GetBufferSize()),
                None,
                Some(&mut ps),
            )?;
            let mut ps_blur = None;
            device.CreatePixelShader(
                std::slice::from_raw_parts(blur_blob.GetBufferPointer() as *const u8, blur_blob.GetBufferSize()),
                None,
                Some(&mut ps_blur),
            )?;

            let cbuf_desc = D3D11_BUFFER_DESC {
                ByteWidth: std::mem::size_of::<GlassCBuffer>() as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                MiscFlags: 0,
                StructureByteStride: 0,
            };
            let mut cbuf = None;
            device.CreateBuffer(&cbuf_desc, None, Some(&mut cbuf))?;

            let samp_desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MipLODBias: 0.0,
                MaxAnisotropy: 1,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                BorderColor: [0.0; 4],
                MinLOD: 0.0,
                MaxLOD: f32::MAX,
            };
            let mut sampler = None;
            device.CreateSamplerState(&samp_desc, Some(&mut sampler))?;

            let mut blend_desc = D3D11_BLEND_DESC::default();
            blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend_state = None;
            device.CreateBlendState(&blend_desc, Some(&mut blend_state))?;

            let mut replace_desc = D3D11_BLEND_DESC::default();
            replace_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: false.into(),
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
                ..Default::default()
            };
            let mut replace_blend_state = None;
            device.CreateBlendState(&replace_desc, Some(&mut replace_blend_state))?;

            let raster_desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                FrontCounterClockwise: false.into(),
                DepthBias: 0,
                DepthBiasClamp: 0.0,
                SlopeScaledDepthBias: 0.0,
                DepthClipEnable: false.into(),
                ScissorEnable: true.into(),
                MultisampleEnable: false.into(),
                AntialiasedLineEnable: false.into(),
            };
            let mut raster_state = None;
            device.CreateRasterizerState(&raster_desc, Some(&mut raster_state))?;

            let mut no_sc = raster_desc;
            no_sc.ScissorEnable = false.into();
            let mut raster_no_scissor = None;
            device.CreateRasterizerState(&no_sc, Some(&mut raster_no_scissor))?;

            let depth_desc = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: false.into(),
                StencilEnable: false.into(),
                ..Default::default()
            };
            let mut depth_state = None;
            device.CreateDepthStencilState(&depth_desc, Some(&mut depth_state))?;

            Ok(Self {
                vs: vs.unwrap(),
                ps: ps.unwrap(),
                ps_blur: ps_blur.unwrap(),
                cbuf: cbuf.unwrap(),
                sampler: sampler.unwrap(),
                blend_state: blend_state.unwrap(),
                replace_blend_state: replace_blend_state.unwrap(),
                raster_state: raster_state.unwrap(),
                raster_no_scissor: raster_no_scissor.unwrap(),
                depth_state: depth_state.unwrap(),
            })
        }
    }

    /// Runs the 5-tap tent-filter downsample mip chain on `mip_srvs[i] -> mip_rtvs[i+1]` (rust-glass blur.wgsl).
    pub fn build_blur_pyramid(
        &self,
        ctx: &ID3D11DeviceContext,
        mip_srvs: &[ID3D11ShaderResourceView],
        mip_rtvs: &[ID3D11RenderTargetView],
        base_w: u32,
        base_h: u32,
    ) {
        let levels = mip_srvs.len().min(mip_rtvs.len());
        if levels < 2 {
            return;
        }
        unsafe {
            let samps = [Some(self.sampler.clone())];
            ctx.RSSetState(&self.raster_no_scissor);
            ctx.OMSetBlendState(&self.replace_blend_state, None, 0xFFFF_FFFF);
            ctx.OMSetDepthStencilState(&self.depth_state, 0);
            ctx.IASetInputLayout(None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps_blur, None);
            ctx.PSSetSamplers(0, Some(&samps));

            for i in 0..(levels - 1) {
                let dst_w = (base_w >> (i + 1)).max(1);
                let dst_h = (base_h >> (i + 1)).max(1);
                let vp = D3D11_VIEWPORT {
                    TopLeftX: 0.0,
                    TopLeftY: 0.0,
                    Width: dst_w as f32,
                    Height: dst_h as f32,
                    MinDepth: 0.0,
                    MaxDepth: 1.0,
                };
                let rtvs = [Some(mip_rtvs[i + 1].clone())];
                let srvs = [Some(mip_srvs[i].clone())];
                ctx.OMSetRenderTargets(Some(&rtvs), None);
                ctx.RSSetViewports(Some(&[vp]));
                ctx.PSSetShaderResources(0, Some(&srvs));
                ctx.Draw(3, 0);
                // Unbind SRV before next level reads it as RTV/SRV
                let null_srvs: [Option<ID3D11ShaderResourceView>; 1] = [None];
                ctx.PSSetShaderResources(0, Some(&null_srvs));
            }
            let null_rtvs: [Option<ID3D11RenderTargetView>; 1] = [None];
            ctx.OMSetRenderTargets(Some(&null_rtvs), None);
        }
    }

    pub fn draw(
        &self,
        ctx: &ID3D11DeviceContext,
        rtv: &ID3D11RenderTargetView,
        backdrop_srv: Option<&ID3D11ShaderResourceView>,
        params: &GlassDrawParams,
    ) {
        let rt_w = params.rt_size_px.0.max(1);
        let rt_h = params.rt_size_px.1.max(1);
        let mon_w = (params.monitor_bounds.right - params.monitor_bounds.left).max(1) as f32;
        let mon_h = (params.monitor_bounds.bottom - params.monitor_bounds.top).max(1) as f32;

        let eff_mode = match (params.backdrop_mode, backdrop_srv.is_some()) {
            (BackdropMode::LocalSurface, true) => BackdropMode::LocalSurface,
            (BackdropMode::Desktop, true) => BackdropMode::Desktop,
            _ => BackdropMode::None,
        };
        let mode_f = match eff_mode {
            BackdropMode::None => 0.0,
            BackdropMode::Desktop => 1.0,
            BackdropMode::LocalSurface => 2.0,
        };
        let bind_srv = eff_mode != BackdropMode::None;

        let dpi = params.dpi_scale.max(0.5);
        let sh_pad = if params.shadow_alpha > 0.001 && eff_mode != BackdropMode::LocalSurface {
            (params.shadow_radius_px * 1.45).ceil() as i32
        } else if eff_mode == BackdropMode::LocalSurface {
            (7.0 * dpi).ceil() as i32
        } else {
            2
        };
        let sh_bot = sh_pad + params.shadow_y_px.max(0.0).ceil() as i32;
        let scissor = RECT {
            left: (params.rect_px[0].floor() as i32 - sh_pad).clamp(0, rt_w as i32),
            top: (params.rect_px[1].floor() as i32 - sh_pad).clamp(0, rt_h as i32),
            right: (params.rect_px[2].ceil() as i32 + sh_pad).clamp(0, rt_w as i32),
            bottom: (params.rect_px[3].ceil() as i32 + sh_bot).clamp(0, rt_h as i32),
        };
        if scissor.right <= scissor.left || scissor.bottom <= scissor.top {
            return;
        }

        let cb = GlassCBuffer {
            rect_px: params.rect_px,
            surface_and_win: [
                rt_w as f32,
                rt_h as f32,
                params.origin_screen_px.0,
                params.origin_screen_px.1,
            ],
            monitor_bounds: [
                params.monitor_bounds.left as f32,
                params.monitor_bounds.top as f32,
                mon_w,
                mon_h,
            ],
            shape_and_optics: [
                params.radius_px,
                dpi,
                params.refraction,
                params.dispersion,
            ],
            frost_and_tint: [
                params.blur_px,
                params.glass_tint.clamp(0.0, 1.0),
                params.role_id,
                if params.is_light { 1.0 } else { 0.0 },
            ],
            shadow_and_op: [
                params.shadow_alpha.clamp(0.0, 1.0),
                params.shadow_radius_px.max(1.0),
                params.shadow_y_px,
                params.opacity.clamp(0.0, 1.0),
            ],
            accent_params: [
                params.accent_rgb[0].clamp(0.0, 1.0),
                params.accent_rgb[1].clamp(0.0, 1.0),
                params.accent_rgb[2].clamp(0.0, 1.0),
                params.accent_strength.clamp(0.0, 1.0),
            ],
            mode_params: [
                mode_f,
                if params.is_capsule { 1.0 } else { 0.0 },
                params.cursor_px[0],
                params.cursor_px[1],
            ],
            tint_top: [
                params.tint_top[0].clamp(0.0, 1.0),
                params.tint_top[1].clamp(0.0, 1.0),
                params.tint_top[2].clamp(0.0, 1.0),
                1.0,
            ],
            tint_bot: [
                params.tint_bot[0].clamp(0.0, 1.0),
                params.tint_bot[1].clamp(0.0, 1.0),
                params.tint_bot[2].clamp(0.0, 1.0),
                1.0,
            ],
        };

        unsafe {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            if ctx
                .Map(&self.cbuf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))
                .is_err()
            {
                return;
            }
            std::ptr::copy_nonoverlapping(
                &cb as *const GlassCBuffer as *const u8,
                mapped.pData as *mut u8,
                std::mem::size_of::<GlassCBuffer>(),
            );
            ctx.Unmap(&self.cbuf, 0);

            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: rt_w as f32,
                Height: rt_h as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };

            let rtvs = [Some(rtv.clone())];
            let cbufs = [Some(self.cbuf.clone())];
            let srvs = [if bind_srv { backdrop_srv.cloned() } else { None }];
            let samps = [Some(self.sampler.clone())];
            let active_blend = if eff_mode == BackdropMode::LocalSurface {
                &self.replace_blend_state
            } else {
                &self.blend_state
            };

            ctx.OMSetRenderTargets(Some(&rtvs), None);
            ctx.RSSetViewports(Some(&[vp]));
            ctx.RSSetScissorRects(Some(&[scissor]));
            ctx.RSSetState(&self.raster_state);
            ctx.OMSetBlendState(active_blend, None, 0xFFFF_FFFF);
            ctx.OMSetDepthStencilState(&self.depth_state, 0);

            ctx.IASetInputLayout(None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps, None);
            ctx.PSSetConstantBuffers(0, Some(&cbufs));
            ctx.PSSetShaderResources(0, Some(&srvs));
            ctx.PSSetSamplers(0, Some(&samps));

            ctx.Draw(3, 0);

            let null_srvs: [Option<ID3D11ShaderResourceView>; 1] = [None];
            let null_rtvs: [Option<ID3D11RenderTargetView>; 1] = [None];
            ctx.PSSetShaderResources(0, Some(&null_srvs));
            ctx.OMSetRenderTargets(Some(&null_rtvs), None);
        }
    }
}

unsafe fn compile_shader(
    source: &str,
    entry: PCSTR,
    target: PCSTR,
) -> Result<windows::Win32::Graphics::Direct3D::ID3DBlob> {
    let mut code = None;
    let mut errors = None;
    D3DCompile(
        source.as_ptr() as *const _,
        source.len(),
        None,
        None,
        None,
        entry,
        target,
        D3DCOMPILE_OPTIMIZATION_LEVEL3,
        0,
        &mut code,
        Some(&mut errors),
    )?;
    Ok(code.unwrap())
}
