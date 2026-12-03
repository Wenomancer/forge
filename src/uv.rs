//! UV generation by projection: box (per-triangle dominant axis), cylinder and sphere around the
//! local Y axis. UVs are in texture repeats: `scale` metres = one repeat, so texel density is the
//! same on every part that uses the same scale. Vertices are split where charts or the wrap seam
//! meet, so no triangle interpolates across a seam.

use crate::mesh::Mesh;
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UvMode {
    /// keep the primitive's own UVs; box-project meshes that have none
    Auto,
    Box,
    Cyl,
    Sphere,
    None,
}

impl UvMode {
    pub fn parse(s: &str) -> Option<UvMode> {
        Some(match s {
            "auto" | "keep" => UvMode::Auto,
            "box" => UvMode::Box,
            "cyl" => UvMode::Cyl,
            "sphere" => UvMode::Sphere,
            "none" => UvMode::None,
            _ => return None,
        })
    }
}

pub fn apply(m: &mut Mesh, mode: UvMode, scale: f32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    match mode {
        UvMode::None => m.uv.clear(),
        UvMode::Auto => {
            if !m.has_uv() {
                project(m, UvMode::Box, scale);
            }
        }
        _ => project(m, mode, scale),
    }
}

fn box_uv(p: Vec3, axis: usize, neg: bool) -> Vec2 {
    let s = if neg { -1.0 } else { 1.0 };
    match axis {
        0 => Vec2::new(-s * p.z, p.y),
        1 => Vec2::new(p.x, -s * p.z),
        _ => Vec2::new(s * p.x, p.y),
    }
}

fn dominant(n: Vec3) -> (usize, bool) {
    let a = n.abs();
    let axis = if a.x >= a.y && a.x >= a.z {
        0
    } else if a.y >= a.z {
        1
    } else {
        2
    };
    (axis, n[axis] < 0.0)
}

fn project(m: &mut Mesh, mode: UvMode, scale: f32) {
    if m.idx.is_empty() {
        return;
    }
    let Some((lo, hi)) = m.bounds() else { return };
    let c = (lo + hi) * 0.5;
    // mean radius around the Y axis (cyl) or the centre (sphere), for an even texel density
    let used: Vec<u32> = {
        let mut u: Vec<u32> = m.idx.clone();
        u.sort_unstable();
        u.dedup();
        u
    };
    let radius = {
        let sum: f32 = used
            .iter()
            .map(|&i| {
                let d = m.pos[i as usize] - c;
                if mode == UvMode::Sphere { d.length() } else { Vec2::new(d.x, d.z).length() }
            })
            .sum();
        (sum / used.len().max(1) as f32).max(1e-4)
    };
    let period = 2.0 * PI * radius / scale;
    let angle_u = |p: Vec3| -> f32 {
        // 0 at the back (-Z), increasing counter-clockwise seen from above; seam at the back
        let th = (p.x - c.x).atan2(p.z - c.z); // 0 at front (+Z)
        let th = if th < 0.0 { th + 2.0 * PI } else { th }; // 0..2π
        ((th + PI) % (2.0 * PI)) * radius / scale
    };
    let has_n = m.nrm.len() == m.pos.len();
    let has_c = m.has_col();
    let mut out = Mesh::default();
    let mut map: HashMap<(u32, u32), u32> = HashMap::new();
    for t in m.idx.chunks_exact(3) {
        let p = [m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]];
        let fnrm = (p[1] - p[0]).cross(p[2] - p[0]);
        let fn_ = fnrm.normalize_or_zero();
        let (mut uv, mut chart) = ([Vec2::ZERO; 3], [0u32; 3]);
        let cap = matches!(mode, UvMode::Cyl) && fn_.y.abs() > 0.7;
        if mode == UvMode::Box || cap {
            let (axis, neg) = if cap { (1, fn_.y < 0.0) } else { dominant(fn_) };
            for k in 0..3 {
                uv[k] = box_uv(p[k], axis, neg) / scale;
                chart[k] = 1 + (axis as u32) * 2 + neg as u32;
            }
        } else {
            for k in 0..3 {
                let v = if mode == UvMode::Sphere {
                    let d = (p[k] - c).normalize_or_zero();
                    d.y.clamp(-1.0, 1.0).asin() * radius / scale
                } else {
                    p[k].y / scale
                };
                uv[k] = Vec2::new(angle_u(p[k]), v);
                chart[k] = 16;
            }
            // a triangle that straddles the seam: lift the low side by one period
            let umin = uv.iter().map(|q| q.x).fold(f32::MAX, f32::min);
            let umax = uv.iter().map(|q| q.x).fold(f32::MIN, f32::max);
            if umax - umin > period * 0.5 {
                for k in 0..3 {
                    if uv[k].x < period * 0.5 {
                        uv[k].x += period;
                        chart[k] = 17;
                    }
                }
            }
        }
        let mut tri = [0u32; 3];
        for k in 0..3 {
            let src = t[k];
            tri[k] = *map.entry((src, chart[k])).or_insert_with(|| {
                out.pos.push(m.pos[src as usize]);
                out.nrm.push(if has_n { m.nrm[src as usize] } else { fn_ });
                out.uv.push(uv[k]);
                if has_c {
                    out.col.push(m.col[src as usize]);
                }
                (out.pos.len() - 1) as u32
            });
        }
        out.tri(tri[0], tri[1], tri[2]);
    }
    *m = out;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prims;

    /// UV area / 3D area per triangle should be ~1/scale² everywhere (no stretching) for box on a box.
    #[test]
    fn box_projection_on_a_box_is_unstretched_and_split_per_face() {
        let mut m = prims::rbox(Vec3::new(1.0, 2.0, 0.5), 0.0, 1);
        apply(&mut m, UvMode::Box, 0.5);
        assert!(m.has_uv());
        for t in m.idx.chunks_exact(3) {
            let (a, b, c) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
            let (ua, ub, uc) = (m.uv[t[0] as usize], m.uv[t[1] as usize], m.uv[t[2] as usize]);
            let area3 = (b - a).cross(c - a).length() * 0.5;
            let area2 = ((ub - ua).perp_dot(uc - ua)).abs() * 0.5;
            assert!((area2 - area3 / 0.25).abs() < 1e-4, "{area2} vs {}", area3 / 0.25);
        }
        // 6 faces x 4 corners, nothing shared across faces
        assert_eq!(m.pos.len(), 24);
    }

    #[test]
    fn cylinder_projection_has_no_seam_stretch() {
        let mut m = prims::cyl(0.5, 0.5, 1.0, 32, 0.0, 1);
        apply(&mut m, UvMode::Cyl, 1.0);
        let period = 2.0 * PI * 0.5;
        for t in m.idx.chunks_exact(3) {
            let us: Vec<f32> = t.iter().map(|&i| m.uv[i as usize].x).collect();
            let span = us.iter().cloned().fold(f32::MIN, f32::max) - us.iter().cloned().fold(f32::MAX, f32::min);
            assert!(span < period * 0.25, "triangle spans {span} of {period}");
        }
    }
}
