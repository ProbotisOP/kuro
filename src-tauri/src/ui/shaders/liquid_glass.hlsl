// Kuro Optical Liquid Glass Shader (D3D11 SM 5.0)
// Combines continuous squircle SDF + 6-mip tent-filter optical blur + Smooth-style
// wallpaper-harmonized dark/light glass body tint + subtle specular rim + deep soft shadow.

Texture2D<float4> g_backdrop : register(t0);
SamplerState g_linear_clamp : register(s0);

cbuffer GlassParams : register(b0) {
    float4 rect_px;          // (left, top, right, bottom) in render-target physical pixels
    float4 surface_and_win;  // (rt_w_px, rt_h_px, origin_screen_x_px, origin_screen_y_px)
    float4 monitor_bounds;   // (mon_left_px, mon_top_px, mon_w_px, mon_h_px)
    float4 shape_and_optics; // (radius_px, dpi_scale, refraction_strength, dispersion_strength)
    float4 frost_and_tint;   // (blur_px, glass_tint_0_to_1, role_id, is_light_0_or_1)
    float4 shadow_and_op;    // (shadow_alpha, shadow_radius_px, shadow_y_px, master_opacity)
    float4 accent_params;    // (accent_r, accent_g, accent_b, accent_strength)
    float4 mode_params;      // (backdrop_mode: 0=none, 1=desktop, 2=local, is_capsule, cursor_x_px, cursor_y_px)
    float4 tint_top;         // (r, g, b, unused) wallpaper-harmonized top glass tint
    float4 tint_bot;         // (r, g, b, unused) wallpaper-harmonized bottom glass tint
};

struct VSOut {
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VSOut VSMain(uint vid : SV_VertexID) {
    float2 uv = float2((vid << 1) & 2, vid & 2);
    VSOut o;
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    o.uv = uv;
    return o;
}

float4 PSBlur(VSOut input) : SV_Target {
    uint w, h;
    g_backdrop.GetDimensions(w, h);
    float2 px = 1.0 / max(float2((float)w, (float)h), float2(1.0, 1.0));
    float2 uv = input.uv;
    float4 c = g_backdrop.SampleLevel(g_linear_clamp, uv, 0.0) * 4.0;
    c += g_backdrop.SampleLevel(g_linear_clamp, uv + px * float2(-1.0, -1.0), 0.0);
    c += g_backdrop.SampleLevel(g_linear_clamp, uv + px * float2( 1.0, -1.0), 0.0);
    c += g_backdrop.SampleLevel(g_linear_clamp, uv + px * float2(-1.0,  1.0), 0.0);
    c += g_backdrop.SampleLevel(g_linear_clamp, uv + px * float2( 1.0,  1.0), 0.0);
    return c * 0.125;
}

float3 sdSquircle(float2 p, float2 half_size, float2 r_in, float n) {
    float2 r = max(min(r_in, half_size), float2(0.001, 0.001));
    float2 s = float2(p.x >= 0.0 ? 1.0 : -1.0, p.y >= 0.0 ? 1.0 : -1.0);
    float2 q = abs(p) - (half_size - r);
    if (q.x > 0.0 && q.y > 0.0) {
        float2 u = max(q / r, float2(1e-5, 1e-5));
        float l = pow(pow(u.x, n) + pow(u.y, n), 1.0 / n);
        float k = pow(max(l, 1e-5), 1.0 - n);
        float2 g = float2(pow(u.x, n - 1.0), pow(u.y, n - 1.0)) * k / r;
        float gl = max(length(g), 1e-5);
        return float3((l - 1.0) / gl, s * g / gl);
    }
    float2 e = q - r;
    if (e.x > e.y) {
        return float3(e.x, s.x, 0.0);
    }
    return float3(e.y, 0.0, s.y);
}

float glassBevel(float t) {
    float u = 1.0 - saturate(t);
    return 1.0 - sqrt(max(1.0 - u * u, 0.0));
}

float gauss(float x) {
    return exp(-x * x);
}

float luma(float3 c) {
    return dot(c, float3(0.299, 0.587, 0.114));
}

float3 vibrance(float3 c, float s) {
    return max(lerp(float3(luma(c), luma(c), luma(c)), c, s), float3(0.0, 0.0, 0.0));
}

float4 compositeOver(float4 dst_premul, float3 src_rgb, float src_a) {
    float a = saturate(src_a);
    float3 rgb = saturate(src_rgb) * a + dst_premul.rgb * (1.0 - a);
    float out_a = a + dst_premul.a * (1.0 - a);
    return float4(rgb, out_a);
}

float3 sampleBicubicMip(float2 uv, float lod) {
    uint w, h, levels;
    g_backdrop.GetDimensions((uint)lod, w, h, levels);
    float2 dim = max(float2((float)w, (float)h), float2(1.0, 1.0));
    float2 x = uv * dim - 0.5;
    float2 f = frac(x);
    float2 i = floor(x);
    float2 f2 = f * f;
    float2 f3 = f2 * f;
    float2 w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    float2 w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    float2 w3 = f3 / 6.0;
    float2 w2 = 1.0 - w0 - w1 - w3;
    float2 g0 = w0 + w1;
    float2 g1 = w2 + w3;
    float2 h0 = clamp((i - 0.5 + w1 / max(g0, float2(1e-4, 1e-4))) / dim, float2(0.001, 0.001), float2(0.999, 0.999));
    float2 h1 = clamp((i + 1.5 + w3 / max(g1, float2(1e-4, 1e-4))) / dim, float2(0.001, 0.001), float2(0.999, 0.999));

    float3 a = g_backdrop.SampleLevel(g_linear_clamp, float2(h0.x, h0.y), lod).rgb;
    float3 b = g_backdrop.SampleLevel(g_linear_clamp, float2(h1.x, h0.y), lod).rgb;
    float3 c = g_backdrop.SampleLevel(g_linear_clamp, float2(h0.x, h1.y), lod).rgb;
    float3 d = g_backdrop.SampleLevel(g_linear_clamp, float2(h1.x, h1.y), lod).rgb;
    return lerp(lerp(d, c, g0.x), lerp(b, a, g0.x), g0.y);
}

float3 sampleBackdropBlurred(float2 uv, float blur_px) {
    float2 cuv = clamp(uv, float2(0.001, 0.001), float2(0.999, 0.999));
    if (blur_px < 0.35) {
        return g_backdrop.SampleLevel(g_linear_clamp, cuv, 0.0).rgb;
    }
    uint w, h, levels;
    g_backdrop.GetDimensions(0, w, h, levels);
    float max_lod = max((float)levels - 1.0, 0.0);
    if (max_lod < 0.5) {
        return g_backdrop.SampleLevel(g_linear_clamp, cuv, 0.0).rgb;
    }
    float lod = clamp(log2(1.0 + blur_px * 0.85), 0.0, max_lod);
    float l0 = floor(lod);
    float frac_l = lod - l0;
    float3 first = (l0 < 0.5)
        ? g_backdrop.SampleLevel(g_linear_clamp, cuv, 0.0).rgb
        : sampleBicubicMip(cuv, l0);
    if (frac_l < 0.02 || l0 >= max_lod) {
        return first;
    }
    float3 second = sampleBicubicMip(cuv, min(l0 + 1.0, max_lod));
    return lerp(first, second, frac_l);
}

float4 sampleLocalDispersed(float2 uv, float2 disp_uv, float2 rt_size, bool split_rgb) {
    float2 half_px = 0.5 / max(rt_size, float2(1.0, 1.0));
    float2 c_uv = clamp(uv, half_px, 1.0 - half_px);
    float4 s_g = g_backdrop.SampleLevel(g_linear_clamp, c_uv, 0.0);
    if (!split_rgb) {
        return s_g;
    }
    float4 s_r = g_backdrop.SampleLevel(g_linear_clamp, clamp(uv + disp_uv, half_px, 1.0 - half_px), 0.0);
    float4 s_b = g_backdrop.SampleLevel(g_linear_clamp, clamp(uv - disp_uv, half_px, 1.0 - half_px), 0.0);
    float ca = saturate(s_g.a);
    float3 rc = (s_r.a > 1e-3) ? saturate(s_r.rgb / s_r.a) : float3(0.0, 0.0, 0.0);
    float3 gc = (s_g.a > 1e-3) ? saturate(s_g.rgb / s_g.a) : float3(0.0, 0.0, 0.0);
    float3 bc = (s_b.a > 1e-3) ? saturate(s_b.rgb / s_b.a) : float3(0.0, 0.0, 0.0);
    return float4(float3(rc.r, gc.g, bc.b) * ca, ca);
}

float4 PSMain(VSOut input) : SV_Target {
    float2 px = input.pos.xy;
    float2 half_size = 0.5 * (rect_px.zw - rect_px.xy);
    float2 center = 0.5 * (rect_px.xy + rect_px.zw);
    float min_half = max(1.0, min(half_size.x, half_size.y));

    float dpi = max(0.5, shape_and_optics.y);
    float rad_in = clamp(shape_and_optics.x, 0.0, min_half);
    float refract_str = clamp(shape_and_optics.z, 0.0, 2.0);
    float disp_str = clamp(shape_and_optics.w, 0.0, 1.5);

    float blur_px = max(0.0, frost_and_tint.x);
    float glass_tint = saturate(frost_and_tint.y);
    int role = (int)round(frost_and_tint.z);
    float is_light = saturate(frost_and_tint.w);

    float sh_alpha = saturate(shadow_and_op.x);
    float sh_rad = max(shadow_and_op.y, 1.0);
    float sh_y = shadow_and_op.z;
    float op = saturate(shadow_and_op.w);
    if (op <= 0.001) {
        discard;
    }

    float3 accent_rgb = saturate(accent_params.rgb);
    float accent_str = saturate(accent_params.w);
    bool in_local = (mode_params.x > 1.5);
    bool use_desktop = (mode_params.x > 0.5) && !in_local;
    bool is_capsule = (mode_params.y > 0.5);
    float2 cursor_px = mode_params.zw;

    float2 sq_r;
    float sq_n;
    if (is_capsule || role == 5) {
        float2 cap_r = min(float2(min_half, min_half) * 1.12, half_size);
        float ratio = max(half_size.x, half_size.y) / max(min_half, 0.1);
        float k = saturate((ratio - 1.0) / 0.3);
        sq_r = lerp(float2(min_half, min_half), cap_r, k);
        sq_n = lerp(2.0, 2.18, k);
    } else {
        float want = rad_in * 1.28;
        float room = max(min_half - rad_in, 0.0) / max(want - rad_in, 0.01);
        float k = saturate(room);
        float r_val = max(lerp(min(rad_in, min_half), want, k), 0.01);
        sq_r = float2(r_val, r_val);
        sq_n = lerp(2.0, 2.75, k);
    }

    float2 p = px - center;
    float3 sq = sdSquircle(p, half_size, sq_r, sq_n);
    float d = sq.x;
    float2 n = sq.yz;
    float cov = smoothstep(0.70, -0.70, d);

    float cursor_glow = 0.0;
    if (cursor_px.x > -500.0 && cursor_px.y > -500.0) {
        float cd = length(px - cursor_px) / max(145.0 * dpi, 1.0);
        cursor_glow = exp(-cd * cd * 2.2);
    }

    float2 light_dir = normalize(float2(-0.42, -0.90));
    float facing = dot(n, light_dir);
    float near = max(facing, 0.0);
    float far = max(-facing, 0.0);

    // -------------------------------------------------------------------------
    // MODE 2: LocalSurface Glass-on-Glass Lens (gliding tab pill / optical wipe)
    // -------------------------------------------------------------------------
    if (in_local) {
        float2 rt_size = max(surface_and_win.xy, float2(1.0, 1.0));
        int2 load_px = clamp(int2(px), int2(0, 0), int2(rt_size) - int2(1, 1));

        float3 sq_sh = sdSquircle(p - float2(0.0, 1.6 * dpi), half_size, sq_r, sq_n);
        float soft_sh = 1.0 / (1.0 + exp(sq_sh.x / max(2.6 * dpi, 1.0)));
        float sh_a = saturate(0.11 * soft_sh) * op;
        if (cov <= 0.001 && sh_a <= 0.001) {
            discard;
        }

        float4 dst = g_backdrop.Load(int3(load_px, 0));
        float4 base_dst = (sh_a > 0.001) ? compositeOver(dst, float3(0.0, 0.0, 0.0), sh_a) : dst;
        if (cov <= 0.001) {
            return base_dst;
        }

        float depth = max(-d, 0.0);
        float inner_h = clamp(min_half * 0.68, 5.0 * dpi, 13.0 * dpi);
        float outer_h = max(2.2 * dpi, 1.0);
        float inner_b = glassBevel(depth / inner_h);
        float outer_b = glassBevel(depth / outer_h);

        float shift = (1.8 * dpi * outer_b) - (8.5 * dpi * refract_str * inner_b);
        float2 inv_rt = 1.0 / rt_size;
        float2 uv_refr = (px + n * shift) * inv_rt;
        float2 disp_uv = (n * (1.4 * dpi * disp_str * inner_b)) * inv_rt;

        float4 refr = sampleLocalDispersed(uv_refr, disp_uv, rt_size, disp_str > 0.02);
        float ra = saturate(refr.a);
        float3 col = (ra > 1e-3) ? vibrance(saturate(refr.rgb / ra), 1.10) : float3(0.0, 0.0, 0.0);
        float4 out_p = float4(col * ra, ra);

        float3 veil = lerp(float3(1.0, 1.0, 1.0), float3(0.98, 0.99, 1.0), is_light);
        out_p = compositeOver(out_p, veil, lerp(0.06, 0.22, is_light) + inner_b * 0.07);
        if (accent_str > 0.01) {
            out_p = compositeOver(out_p, accent_rgb, (0.05 + inner_b * 0.10) * accent_str);
        }

        float rim_w = max(0.75 * dpi, 0.75);
        float rim_g = gauss(max(depth - 0.25 * dpi, 0.0) / rim_w);
        float rim_a = rim_g * (0.24 + 0.42 * pow(near, 1.6) + 0.22 * pow(far, 1.8));
        out_p = compositeOver(out_p, float3(1.0, 1.0, 1.0), rim_a);

        return lerp(base_dst, out_p, cov * op);
    }

    // -------------------------------------------------------------------------
    // Smooth wide ambient + crisp contact drop shadow
    // -------------------------------------------------------------------------
    float4 under = float4(0.0, 0.0, 0.0, 0.0);
    if (cov < 1.0 && sh_alpha > 0.001) {
        float ds = sdSquircle(p - float2(0.0, sh_y), half_size, sq_r, sq_n).x;
        float soft = 1.0 / (1.0 + exp(ds / max(sh_rad * 0.42, 1.0)));
        float contact = exp(-max(d, 0.0) / max(1.6 * dpi, 1.0)) * 0.16 * op;
        float sa = saturate(sh_alpha * soft + contact) * op;
        under = float4(0.0, 0.0, 0.0, sa);
    }

    if (cov <= 0.001) {
        if (under.a <= 0.001) {
            discard;
        }
        return under;
    }

    float depth = max(-d, 0.0);
    float inner_h = clamp((role == 2) ? 14.0 * dpi : 11.0 * dpi, 6.0 * dpi, min_half);
    float outer_h = max(3.0 * dpi, 1.0);
    float inner_b = glassBevel(depth / inner_h);
    float outer_b = glassBevel(depth / outer_h);

    // Smooth-grade velvety glass curve: glass_tint 0.0 (crystal clear) -> 0.55 (Smooth frosted) -> 1.0 (rich solid)
    float t_curve = smoothstep(0.0, 1.0, glass_tint);
    float dynamic_blur = blur_px * lerp(0.22, 2.35, t_curve * 0.65 + t_curve * t_curve * 0.35);
    float eff_blur = dynamic_blur * lerp(0.55, 1.0, smoothstep(0.0, inner_h, depth));
    float eff_refract = refract_str * lerp(1.05, 0.55, t_curve);

    float v_grad = saturate((px.y - rect_px.y) / max(rect_px.w - rect_px.y, 1.0));
    float3 wall_tint = lerp(tint_top.rgb, tint_bot.rgb, v_grad);

    float3 c;
    if (use_desktop) {
        float2 mon_origin = monitor_bounds.xy;
        float2 mon_size = max(monitor_bounds.zw, float2(1.0, 1.0));
        float2 screen_px = surface_and_win.zw + px;
        float shift = (2.2 * dpi * outer_b) - (11.0 * dpi * eff_refract * inner_b);
        float2 refr_uv = (screen_px + n * shift - mon_origin) / mon_size;

        if (disp_str > 0.02 && inner_b > 0.04) {
            float d_shift = shift * disp_str * 0.14;
            float2 uv_r = (screen_px + n * (shift + d_shift) - mon_origin) / mon_size;
            float2 uv_b = (screen_px + n * (shift - d_shift) - mon_origin) / mon_size;
            c.r = sampleBackdropBlurred(uv_r, eff_blur).r;
            c.g = sampleBackdropBlurred(refr_uv, eff_blur).g;
            c.b = sampleBackdropBlurred(uv_b, eff_blur).b;
        } else {
            c = sampleBackdropBlurred(refr_uv, eff_blur);
        }

        // Boost backdrop colour saturation slightly so wallpaper hues breathe warmly through the glass
        c = vibrance(c, lerp(1.22, 1.38, t_curve));

        // Blend blurred desktop with Smooth's wallpaper-harmonized dark/light glass tint
        // Light glass gets stronger body so dark wallpapers never make it look muddy!
        float dark_mix = lerp(0.32, 0.86, pow(t_curve, 0.78));
        float light_mix = lerp(0.56, 0.92, pow(t_curve, 0.72));
        float tint_mix = lerp(dark_mix, light_mix, is_light);
        c = lerp(c, wall_tint, tint_mix);
    } else {
        c = wall_tint;
    }

    // Subtle top ambient sheen & directional inner edge depth
    float body = max(min(min_half * 0.90, 28.0 * dpi), 1.0);
    float e = 1.0 - smoothstep(0.0, body, depth);
    c = c * (1.0 - lerp(0.04, 0.06, t_curve) * e * e * far);
    c = lerp(c, float3(1.0, 1.0, 1.0), lerp(0.07, 0.16, is_light) * e * e * near);

    if (accent_str > 0.01) {
        float top_fade = saturate(1.0 - (px.y - rect_px.y) / max((rect_px.w - rect_px.y) * 0.45, 1.0));
        c = lerp(c, accent_rgb, top_fade * 0.12 * accent_str);
    }

    if (cursor_glow > 0.005) {
        c += float3(1.0, 1.0, 1.0) * (cursor_glow * lerp(0.032, 0.055, is_light));
    }

    // Ultra-refined hairline rim (Smooth-style quiet glass edge — never loud or chalky)
    float dark_edge = gauss(max(depth - 0.15 * dpi, 0.0) / max(0.45 * dpi, 0.7));
    c *= (1.0 - lerp(0.18, 0.07, is_light) * dark_edge);

    float rim_w = max(0.80 * dpi, 0.80);
    float rim_g = gauss(max(depth - 0.35 * dpi, 0.0) / rim_w);
    float rim_base = lerp(0.14, 0.48, is_light);
    float rim_dir = lerp(0.24, 0.34, is_light) * pow(near, 1.5)
        + lerp(0.08, 0.16, is_light) * pow(far, 1.8)
        + cursor_glow * 0.14;
    float rim_k = saturate(rim_g * (rim_base + rim_dir));
    c = lerp(c, float3(1.0, 1.0, 1.0), rim_k);

    float dither = (frac(52.9829189 * frac(dot(px, float2(0.06711056, 0.00583715)))) - 0.5) / 255.0;
    c = saturate(c + dither);

    float body_a = use_desktop ? op : (lerp(0.62, 0.96, t_curve) * op);
    float4 glass_p = float4(c * body_a, body_a);
    return lerp(under, glass_p, cov);
}
