// forge studio renderer: GGX PBR, one shadowed key light, fill + rim, analytic studio environment,
// grid ground with contact shadow, optional wireframe / clay / normal modes.

struct U {
    view_proj: mat4x4<f32>,
    light_vp: mat4x4<f32>,
    cam_pos: vec4<f32>,   // xyz eye, w = 1 for orthographic
    cam_fwd: vec4<f32>,   // xyz forward
    key_dir: vec4<f32>,   // xyz direction towards the key light, w intensity
    p0: vec4<f32>,        // x mode (0 lit, 1 clay, 2 normals), y wire, z grid minor, w grid major
    p1: vec4<f32>,        // x exposure, y ground y, z shadow texel (world), w ground fade radius
    p2: vec4<f32>,        // xyz ground centre, w grid on
    bg: vec4<f32>,        // background (display space); w <= 0: transparent, -w = shadow opacity
    p3: vec4<f32>,        // xyz key colour, w fill / rim / environment strength
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var shadow_tex: texture_depth_2d;
@group(0) @binding(2) var shadow_smp: sampler_comparison;
@group(0) @binding(3) var card_tex: texture_2d_array<f32>;
@group(0) @binding(4) var card_smp: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) col: vec3<f32>,
    @location(3) mr: vec2<f32>,
    @location(4) emis: vec3<f32>,
    @location(5) bary: vec3<f32>,
    @location(6) kind: f32,
    @location(7) uv: vec2<f32>,
    @location(8) tl: vec2<f32>,   // texture layer (-1 none), alpha cutoff
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) wpos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) col: vec3<f32>,
    @location(3) mr: vec2<f32>,
    @location(4) emis: vec3<f32>,
    @location(5) bary: vec3<f32>,
    @location(6) kind: f32,
    @location(7) uv: vec2<f32>,
    @location(8) @interpolate(flat) tl: vec2<f32>,
};

struct FOut {
    @location(0) color: vec4<f32>,
    @builtin(sample_mask) mask: u32,
};

@vertex
fn vs_main(v: VIn) -> VOut {
    var o: VOut;
    o.clip = u.view_proj * vec4<f32>(v.pos, 1.0);
    o.wpos = v.pos;
    o.nrm = v.nrm;
    o.col = v.col;
    o.mr = v.mr;
    o.emis = v.emis;
    o.bary = v.bary;
    o.kind = v.kind;
    o.uv = v.uv;
    o.tl = v.tl;
    return o;
}

struct SOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tl: vec2<f32>,
};

@vertex
fn vs_shadow(v: VIn) -> SOut {
    var o: SOut;
    o.clip = u.light_vp * vec4<f32>(v.pos, 1.0);
    o.uv = v.uv;
    o.tl = v.tl;
    return o;
}

// the shadow map has the light's own sampling rate: sample the finest level, cut at the material's cutoff
@fragment
fn fs_shadow(i: SOut) {
    if (i.tl.x >= 0.0) {
        let a = textureSampleLevel(card_tex, card_smp, i.uv, i32(i.tl.x), 0.0).a;
        if (a < i.tl.y) {
            discard;
        }
    }
}

const PI: f32 = 3.14159265;

fn shadow_at(wpos: vec3<f32>, n: vec3<f32>) -> f32 {
    let p = wpos + n * u.p1.z * 1.5;
    let lp = u.light_vp * vec4<f32>(p, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || ndc.z > 1.0) {
        return 1.0;
    }
    let texel = 1.0 / f32(textureDimensions(shadow_tex).x);
    var s = 0.0;
    for (var x = -2; x <= 2; x++) {
        for (var y = -2; y <= 2; y++) {
            s += textureSampleCompareLevel(shadow_tex, shadow_smp, uv + vec2<f32>(f32(x), f32(y)) * texel, ndc.z);
        }
    }
    return s / 25.0;
}

fn d_ggx(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

fn g_smith(nv: f32, nl: f32, rough: f32) -> f32 {
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    return (nv / (nv * (1.0 - k) + k)) * (nl / (nl * (1.0 - k) + k));
}

fn light(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rad: vec3<f32>, base: vec3<f32>, metal: f32, rough: f32) -> vec3<f32> {
    let nl = max(dot(n, l), 0.0);
    if (nl <= 0.0) {
        return vec3<f32>(0.0);
    }
    let h = normalize(v + l);
    let nv = max(dot(n, v), 1e-4);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(v, h), 0.0);
    let f0 = mix(vec3<f32>(0.04), base, metal);
    let f = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
    let a = max(rough * rough, 0.002);
    let spec = d_ggx(nh, a) * g_smith(nv, nl, rough) * f / (4.0 * nv * nl + 1e-4);
    let kd = (vec3<f32>(1.0) - f) * (1.0 - metal);
    return (kd * base / PI + spec) * rad * nl;
}

fn env(dir: vec3<f32>, rough: f32) -> vec3<f32> {
    let t = clamp(dir.y * 0.5 + 0.5, 0.0, 1.0);
    var c = mix(vec3<f32>(0.10, 0.10, 0.11), vec3<f32>(0.75, 0.78, 0.85), smoothstep(0.25, 0.85, t));
    let sharp = mix(48.0, 1.5, rough);
    let b1 = pow(max(dot(dir, normalize(vec3<f32>(0.5, 0.8, 0.6))), 0.0), sharp) * 2.0;
    let b2 = pow(max(dot(dir, normalize(vec3<f32>(-0.7, 0.5, -0.3))), 0.0), sharp) * 0.8;
    return c + vec3<f32>(b1 + b2);
}

fn env_brdf(f0: vec3<f32>, rough: f32, nv: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = rough * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + ab.y;
}

fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn grid_line(c: vec2<f32>, fw: vec2<f32>) -> f32 {
    let g = abs(fract(c - 0.5) - 0.5) / max(fw, vec2<f32>(1e-6));
    return 1.0 - min(min(g.x, g.y), 1.0);
}

@fragment
fn fs_main(i: VOut, @builtin(front_facing) ff: bool) -> FOut {
    // derivative-based terms and implicit-lod sampling first (must be in uniform control flow)
    let tc = textureSample(card_tex, card_smp, i.uv, max(i32(i.tl.x), 0));
    let fa = fwidth(tc.a);
    let fb = fwidth(i.bary);
    let a3 = smoothstep(vec3<f32>(0.0), fb * 1.2, i.bary);
    let edge = 1.0 - min(min(a3.x, a3.y), a3.z);
    let gc_minor = i.wpos.xz / u.p0.z;
    let gc_major = i.wpos.xz / u.p0.w;
    let minor = grid_line(gc_minor, fwidth(gc_minor));
    let major = grid_line(gc_major, fwidth(gc_major));

    var v: vec3<f32>;
    if (u.cam_pos.w > 0.5) {
        v = -u.cam_fwd.xyz;
    } else {
        v = normalize(u.cam_pos.xyz - i.wpos);
    }
    let l = normalize(u.key_dir.xyz);

    // the triangle's own facing (a card's shading normal may be the skin's under it)
    let gn = normalize(cross(dpdx(i.wpos), dpdy(i.wpos)));
    // cards: alpha sharpened to about one pixel of falloff, turned into MSAA coverage (alpha to coverage
    // without changing the colour's alpha), rotated per pixel so overlapping cards fill different samples
    var mask = 0xffffffffu;
    if (i.tl.x >= 0.0) {
        // a card seen edge-on is a sliver of streaks: thin it out as it turns away
        let edge_on = smoothstep(0.06, 0.3, abs(dot(gn, v)));
        let a = clamp((tc.a - i.tl.y) / max(fa, 1e-4) + 0.5, 0.0, 1.0) * edge_on;
        let n = u32(round(a * 4.0));
        if (n == 0u) {
            discard;
        }
        let m = (1u << n) - 1u;
        let px = vec2<u32>(i.clip.xy);
        let r = (px.x * 3u + px.y * 5u) % 4u;
        mask = ((m << r) | (m >> (4u - r))) & 15u;
    }

    if (i.kind > 0.5) {
        // ground
        let sh = shadow_at(i.wpos, vec3<f32>(0.0, 1.0, 0.0));
        if (u.bg.w <= 0.0) {
            // transparent background: keep only the shadow, as black with alpha
            let fade = 1.0 - smoothstep(0.55, 1.0, length(i.wpos.xz - u.p2.xz) / u.p1.w);
            return FOut(vec4<f32>(0.0, 0.0, 0.0, (1.0 - sh) * (-u.bg.w) * fade), mask);
        }
        var g = vec3<f32>(0.42, 0.43, 0.45);
        if (u.p2.w > 0.5) {
            g = mix(g, vec3<f32>(0.30, 0.31, 0.33), minor * 0.35);
            g = mix(g, vec3<f32>(0.22, 0.23, 0.25), major * 0.6);
        }
        let lit = g * (0.55 + 0.75 * sh * max(l.y, 0.0));
        var c = aces(lit * u.p1.x);
        let d = length(i.wpos.xz - u.p2.xz) / u.p1.w;
        c = mix(c, u.bg.rgb, smoothstep(0.55, 1.0, d));
        return FOut(vec4<f32>(c, 1.0), mask);
    }

    var n = normalize(i.nrm);
    // a card whose shading normal is the skin's (it stands across it: fur) keeps it on both sides
    let skin_n = i.tl.x >= 0.0 && abs(dot(n, gn)) < 0.5;
    if (!ff && !skin_n) {
        n = -n;
    }
    let mode = u.p0.x;
    if (mode > 1.5 && mode < 2.5) {
        var c = n * 0.5 + 0.5;
        c = mix(c, vec3<f32>(0.02), edge * 0.85 * u.p0.y);
        return FOut(vec4<f32>(c * c, 1.0), mask);
    }
    var base = i.col;
    if (i.tl.x >= 0.0) {
        base = base * tc.rgb;
    }
    var metal = i.mr.x;
    var rough = i.mr.y;
    var emis = i.emis;
    if (mode > 2.5) {
        // UV checker: 8 squares per texture repeat, tinted by the repeat's u (red) and v (green);
        // parts without UVs show flat magenta
        metal = 0.0;
        rough = 0.6;
        emis = vec3<f32>(0.0);
        if (i.uv.x < -1000.0) {
            base = vec3<f32>(0.8, 0.1, 0.6);
        } else {
            let q = floor(i.uv * 8.0);
            let ck = fract((q.x + q.y) * 0.5) * 2.0;
            let f = fract(i.uv);
            base = mix(vec3<f32>(0.80, 0.80, 0.78), vec3<f32>(0.18, 0.18, 0.2), ck);
            base = mix(base, vec3<f32>(f.x, f.y, 0.35), 0.35);
        }
    } else if (mode > 0.5) {
        base = vec3<f32>(0.55, 0.55, 0.56);
        metal = 0.0;
        rough = 0.55;
        emis = vec3<f32>(0.0);
    }
    let sh = shadow_at(i.wpos, n);
    let nv = max(dot(n, v), 1e-4);
    let amb = u.p3.w;
    var c = light(n, v, l, u.p3.rgb * u.key_dir.w, base, metal, rough) * sh;
    c += light(n, v, normalize(vec3<f32>(-0.8, 0.35, 0.45)), vec3<f32>(0.55, 0.62, 0.78) * 0.9 * amb, base, metal, rough);
    c += light(n, v, normalize(vec3<f32>(-0.2, 0.55, -1.0)), vec3<f32>(1.0) * 1.1 * amb, base, metal, rough);
    if (i.tl.x >= 0.0) {
        // cards (hair, leaves) are thin: light from behind shines through
        c += base * u.p3.rgb * max(dot(-n, l), 0.0) * 0.35 * u.key_dir.w * sh;
    }
    let f0 = mix(vec3<f32>(0.04), base, metal);
    c += base * (1.0 - metal) * env(n, 1.0) * 0.30 * amb;
    c += env(reflect(-v, n), rough) * env_brdf(f0, rough, nv) * 0.55 * amb;
    if (!ff && !skin_n && mode > 0.5 && mode < 1.5) {
        // clay mode shows back faces in magenta: inside-out or open geometry
        c = mix(c, vec3<f32>(0.9, 0.1, 0.4), 0.6);
    }
    c += emis;
    var o = aces(c * u.p1.x);
    o = mix(o, vec3<f32>(0.03), edge * 0.8 * u.p0.y);
    return FOut(vec4<f32>(o, 1.0), mask);
}
