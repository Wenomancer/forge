//! Procedural textures (RGBA8, sRGB colour, straight alpha) and their mip chains.
//!
//! `hair`: strands grow from the top edge (v = 0, the root) towards the bottom (v = 1, the tip) on a transparent
//! background: dense and opaque at the root, thinning into separate tapering strands. The colour is a light grey
//! with a small spread per strand; the material colour (and the card's vertex shading) tints it.

use crate::scene::TexDesc;
use anyhow::{Result, bail};

pub const TEX_W: u32 = 256;
pub const TEX_H: u32 = 512;

struct Rng(u64);

impl Rng {
    fn new(seed: f32) -> Rng {
        Rng(0x9E37_79B9_7F4A_7C15 ^ (seed.to_bits() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
    }
    fn f(&mut self) -> f32 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        ((self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }
}

pub fn generate(d: &TexDesc) -> Result<Vec<u8>> {
    match d.kind.as_str() {
        "hair" => Ok(hair(d)),
        k => bail!("tex kind '{k}' is not known (known: hair)"),
    }
}

fn hair(d: &TexDesc) -> Vec<u8> {
    let (w, h) = (TEX_W as usize, TEX_H as usize);
    // premultiplied linear colour + alpha
    let mut c = vec![[0f32; 3]; w * h];
    let mut a = vec![0f32; w * h];
    let mut r = Rng::new(d.seed);
    let n = d.strands.max(1.0) as usize;
    let (wf, hf) = (w as f32, h as f32);
    for _ in 0..n {
        let x0 = (0.06 + 0.88 * r.f()) * wf;
        let len = (d.short + (1.0 - d.short) * r.f().powf(0.7)).clamp(0.05, 1.0) * hf;
        let half = 0.5 * (d.width * (0.6 + 0.8 * r.f()) * wf).max(0.7);
        let phase = r.f() * std::f32::consts::TAU;
        let lambda = (0.15 + 0.25 * r.f()) * hf;
        let amp = d.wave * wf * (0.5 + 0.5 * r.f());
        let b = 1.0 - d.vary * r.f();
        let tint = [b, b * (0.96 + 0.04 * r.f()), b * (0.9 + 0.1 * r.f())];
        let ys = len.ceil() as usize;
        for y in 0..ys.min(h) {
            let t = y as f32 / len;
            let xc = x0 + amp * (std::f32::consts::TAU * y as f32 / lambda + phase).sin() + (0.5 * wf - x0) * d.clump * t * t;
            let hw = (half * (1.0 - 0.85 * t)).max(0.35);
            // tips fade a little: thin hair ends read lighter than the clump
            let fade = 1.0 - 0.5 * smooth(0.8, 1.0, t);
            let lo = (xc - hw - 1.0).floor().max(0.0) as usize;
            let hi = ((xc + hw + 1.0).ceil() as usize).min(w - 1);
            for x in lo..=hi {
                let cov = (hw + 0.5 - (x as f32 + 0.5 - xc).abs()).clamp(0.0, 1.0) * fade;
                if cov <= 0.0 {
                    continue;
                }
                let i = y * w + x;
                for k in 0..3 {
                    c[i][k] = c[i][k] * (1.0 - cov) + tint[k] * cov;
                }
                a[i] = a[i] * (1.0 - cov) + cov;
            }
        }
    }
    // straight colour; empty texels take the average strand colour so filtering never bleeds dark edges
    let mut avg = [0f32; 3];
    let mut wsum = 0.0;
    for i in 0..w * h {
        for k in 0..3 {
            avg[k] += c[i][k];
        }
        wsum += a[i];
    }
    let avg = if wsum > 0.0 { avg.map(|v| v / wsum) } else { [0.8; 3] };
    let mut out = vec![0u8; w * h * 4];
    for i in 0..w * h {
        let col = if a[i] > 1e-3 { c[i].map(|v| v / a[i]) } else { avg };
        for k in 0..3 {
            out[i * 4 + k] = (lin_to_srgb(col[k].clamp(0.0, 1.0)) * 255.0).round() as u8;
        }
        out[i * 4 + 3] = (a[i].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    out
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lin_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn srgb_to_lin(c: f32) -> f32 {
    crate::build::srgb_to_linear(c)
}

/// The mip chain below level 0 (level 1 first), each level half the size, down to 1 pixel on the short side.
/// Colour is averaged by alpha in linear space; alpha is then scaled so the share of texels at or above
/// `cutoff` stays what it is at level 0 (otherwise alpha-tested cards thin out and vanish with distance).
pub fn mips(level0: &[u8], w: u32, h: u32, cutoff: f32) -> Vec<(u32, u32, Vec<u8>)> {
    let coverage = |px: &[u8], scale: f32| -> f32 {
        let n = px.len() / 4;
        let mut k = 0;
        for i in 0..n {
            if px[i * 4 + 3] as f32 / 255.0 * scale >= cutoff {
                k += 1;
            }
        }
        k as f32 / n as f32
    };
    let target = coverage(level0, 1.0);
    let mut out = Vec::new();
    let (mut cw, mut ch) = (w, h);
    let mut cur = level0.to_vec();
    while cw > 1 && ch > 1 {
        let (nw, nh) = (cw / 2, ch / 2);
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                let mut col = [0f32; 3];
                let mut al = 0f32;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let i = (((y * 2 + dy) * cw + x * 2 + dx) * 4) as usize;
                    let aa = cur[i + 3] as f32 / 255.0;
                    for k in 0..3 {
                        col[k] += srgb_to_lin(cur[i + k] as f32 / 255.0) * aa.max(1e-3);
                    }
                    al += aa.max(1e-3);
                }
                let o = ((y * nw + x) * 4) as usize;
                for k in 0..3 {
                    next[o + k] = (lin_to_srgb((col[k] / al).clamp(0.0, 1.0)) * 255.0).round() as u8;
                }
                let mut avg_a = 0.0;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    avg_a += cur[(((y * 2 + dy) * cw + x * 2 + dx) * 4 + 3) as usize] as f32;
                }
                next[o + 3] = (avg_a / 4.0).round() as u8;
            }
        }
        // binary search the alpha scale that keeps the coverage
        if target > 0.0 {
            let (mut lo, mut hi) = (0.5f32, 8.0f32);
            for _ in 0..12 {
                let mid = 0.5 * (lo + hi);
                if coverage(&next, mid) < target { lo = mid } else { hi = mid }
            }
            let s = 0.5 * (lo + hi);
            for i in 0..(nw * nh) as usize {
                next[i * 4 + 3] = (next[i * 4 + 3] as f32 * s).min(255.0).round() as u8;
            }
        }
        out.push((nw, nh, next.clone()));
        cur = next;
        cw = nw;
        ch = nh;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hair_is_dense_at_the_root_and_sparse_at_the_tip() {
        let d = TexDesc { kind: "hair".into(), seed: 1.0, strands: 90.0, width: 0.02, wave: 0.01, short: 0.55, clump: 0.3, vary: 0.35 };
        let px = generate(&d).unwrap();
        let row_cov = |y: u32| -> f32 {
            (0..TEX_W).map(|x| px[((y * TEX_W + x) * 4 + 3) as usize] as f32 / 255.0).sum::<f32>() / TEX_W as f32
        };
        let (root, tip) = (row_cov(4), row_cov(TEX_H - 8));
        assert!(root > 0.6, "root coverage {root}");
        assert!(tip < 0.2, "tip coverage {tip}");
        let m = mips(&px, TEX_W, TEX_H, 0.5);
        assert_eq!(m[0].0, TEX_W / 2);
        // coverage above the cutoff is kept within a few percent down the chain
        let cov = |p: &[u8]| p.chunks_exact(4).filter(|c| c[3] as f32 / 255.0 >= 0.5).count() as f32 / (p.len() / 4) as f32;
        let c0 = cov(&px);
        for (_, _, l) in m.iter().take(4) {
            assert!((cov(l) - c0).abs() < 0.05, "mip coverage {} vs {c0}", cov(l));
        }
    }
}
