//! Resource limits. A scene is untrusted input (an AI writes it): one typo such as `seg = 100000` asks for
//! billions of vertices and can freeze the machine. The prelude rejects out-of-range parameters with the
//! script line; `check_scene` then estimates the whole scene's triangles from its description, before
//! any geometry is allocated, and refuses scenes over budget (E_BUDGET), naming the heaviest nodes.

use crate::errors::{Code, coded};
use crate::scene::{Geo, Node, SceneDesc};
use anyhow::Result;

/// Segments around a round primitive (cyl, cone, sphere, capsule, torus, lathe, tube)
pub const SEG_MAX: usize = 512;
/// Segments around a torus tube
pub const RSEG_MAX: usize = 256;
/// Segments of a rounded edge (bevel)
pub const BSEG_MAX: usize = 16;
/// Divisions of a plane side
pub const DIV_MAX: usize = 512;
/// Extra points per tube path segment
pub const SMOOTH_MAX: usize = 32;
/// Fur cards on one sculpt
pub const FUR_MAX: usize = 200_000;
/// Copies made by one array{} or radial{} (enforced by the prelude)
pub const COPIES_MAX: usize = 10_000;
/// Animation sampling rate and samples per clip (enforced by the prelude; the motion check visits every frame)
pub const FPS_MAX: usize = 240;
pub const FRAMES_MAX: usize = 10_000;
/// Estimated triangles in the whole scene (primitives, decimated sculpts, cards, fur)
pub const TRIS_MAX: u64 = 2_000_000;
/// Nodes in the scene tree
pub const NODES_MAX: usize = 100_000;
/// Memory the scene script may use (Luau heap)
pub const SCRIPT_MEMORY: usize = 1 << 30;

/// Round a count parameter the way the builder does and check it against its limit.
pub fn count(x: f32, lo: usize, hi: usize, what: &str) -> Result<usize> {
    if !x.is_finite() || x < 0.0 {
        return Err(coded(Code::Param, format!("{what} must be a positive number, got {x}")));
    }
    let n = (x.round() as usize).max(lo);
    if n > hi {
        return Err(coded(Code::Budget, format!("{what} = {n} is over the limit of {hi}")));
    }
    Ok(n)
}

/// Upper estimate of the triangles one node's own geometry makes (children not included).
/// Checked against the real builders in the tests: never below the real count.
pub fn estimate(geo: &Geo, path: &str) -> Result<u64> {
    let c = |x: f32, lo: usize, hi: usize, what: &str| count(x, lo, hi, &format!("{path}: {what}")).map(|n| n as u64);
    Ok(match geo {
        Geo::Group => 0,
        Geo::Box { bevel, bseg, chamfer, .. } => {
            let b = c(*bseg, 1, BSEG_MAX, "bseg")?;
            if *chamfer > 0.0 {
                44
            } else if *bevel > 0.0 {
                12 * (2 * b + 2) * (2 * b + 2)
            } else {
                12
            }
        }
        Geo::Cyl { seg, bevel, bseg, .. } => {
            let s = c(*seg, 3, SEG_MAX, "seg")?;
            let b = c(*bseg, 1, BSEG_MAX, "bseg")?;
            let prof = if *bevel > 0.0 { 6 + 2 * (b + 1) } else { 6 };
            2 * (prof + 1) * s
        }
        Geo::Sphere { seg, .. } => {
            let s = c(*seg, 6, SEG_MAX, "seg")?;
            2 * ((s / 2).max(3) + 3) * s
        }
        Geo::Capsule { seg, .. } => {
            let s = c(*seg, 6, SEG_MAX, "seg")?;
            2 * (s + 6) * s
        }
        Geo::Torus { seg, rseg, .. } => 2 * c(*seg, 3, SEG_MAX, "seg")? * c(*rseg, 3, RSEG_MAX, "rseg")?,
        Geo::Lathe { pts, seg, .. } => 2 * (pts.len() as u64 + 2) * c(*seg, 3, SEG_MAX, "seg")?,
        Geo::Extrude { pts, bseg, bevel, .. } => {
            // a ring of the outline per depth-profile point (bevel rounds the front and back edges), two caps
            let b = c(*bseg, 1, BSEG_MAX, "bseg")?;
            let prof = if *bevel > 0.0 { 2 * (b + 1) } else { 2 };
            let n = pts.len() as u64;
            2 * n * (prof - 1) + 2 * n
        }
        Geo::Tube { path: p, seg, smooth, .. } => {
            let s = c(*seg, 3, SEG_MAX, "seg")?;
            let rings = (p.len().max(2) as u64 - 1) * (c(*smooth, 0, SMOOTH_MAX, "smooth")? + 1) + 1;
            2 * (rings + 2) * s
        }
        Geo::Plane { div, .. } => {
            let d = c(*div, 1, DIV_MAX, "div")?;
            2 * d * d
        }
        Geo::Sculpt { tris, cards, fur, .. } => {
            // the surface itself is bounded by the voxel grid cap (sdf::MAX_SAMPLES); a decimated one by `tris`
            let surface = if *tris > 0.0 { c(*tris, 0, TRIS_MAX as usize, "tris")? } else { 0 };
            let card_tris: u64 = cards.iter().map(|k| 2 * (k.pts.len().max(2) as u64 - 1)).sum();
            let fur_tris = match fur {
                Some(f) => 4 * c(f.count, 0, FUR_MAX, "fur.count")?,
                None => 0,
            };
            surface + card_tris + fur_tris
        }
    })
}

/// Check the scene against the limits before anything is built.
pub fn check_scene(desc: &SceneDesc) -> Result<()> {
    let mut costs: Vec<(u64, String)> = Vec::new();
    let mut nodes = 0usize;
    walk(&desc.root, "", &mut nodes, &mut costs)?;
    if nodes > NODES_MAX {
        return Err(coded(Code::Budget, format!("the scene has {nodes} nodes, over the limit of {NODES_MAX} (check array/radial counts and loops)")));
    }
    let total: u64 = costs.iter().map(|c| c.0).sum();
    if total > TRIS_MAX {
        costs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let top: Vec<String> = costs.iter().take(3).map(|(t, p)| format!("{p} ~{t}")).collect();
        return Err(coded(
            Code::Budget,
            format!("the scene would make about {total} triangles, over the limit of {TRIS_MAX}; heaviest: {}", top.join(", ")),
        ));
    }
    Ok(())
}

fn walk(n: &Node, parent: &str, nodes: &mut usize, costs: &mut Vec<(u64, String)>) -> Result<()> {
    *nodes += 1;
    if *nodes > NODES_MAX {
        return Ok(()); // reported by the caller; stop walking a huge tree
    }
    let name = n.name.clone().unwrap_or_else(|| n.geo.kind().to_string());
    let path = if parent.is_empty() { name } else { format!("{parent}/{name}") };
    let t = estimate(&n.geo, &path)?;
    if t > 0 {
        costs.push((t, path.clone()));
    }
    for ch in &n.children {
        walk(ch, &path, nodes, costs)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prims;
    use glam::{Vec2, Vec3};

    fn real(g: &Geo) -> u64 {
        let tris = |m: crate::mesh::Mesh| (m.idx.len() / 3) as u64;
        match g {
            Geo::Box { size, chamfer, .. } if *chamfer > 0.0 => tris(prims::cbox(Vec3::from_array(*size), *chamfer)),
            Geo::Box { size, bevel, bseg, .. } => tris(prims::rbox(Vec3::from_array(*size), *bevel, *bseg as usize)),
            Geo::Cyl { r1, r2, h, seg, bevel, bseg } => tris(prims::cyl(*r1, *r2, *h, *seg as usize, *bevel, *bseg as usize)),
            Geo::Sphere { r, seg } => tris(prims::sphere(*r, *seg as usize)),
            Geo::Capsule { r, h, seg } => tris(prims::capsule(*r, *h, *seg as usize)),
            Geo::Torus { major, minor, seg, rseg } => tris(prims::torus(*major, *minor, *seg as usize, *rseg as usize)),
            Geo::Lathe { pts, seg, smooth, closed } => {
                let p: Vec<Vec2> = pts.iter().map(|q| Vec2::from_array(*q)).collect();
                tris(prims::lathe(&p, *seg as usize, *closed, *smooth))
            }
            Geo::Extrude { pts, depth, bevel, bseg, smooth } => {
                let p: Vec<Vec2> = pts.iter().map(|q| Vec2::from_array(*q)).collect();
                tris(prims::extrude(&p, *depth, *bevel, *bseg as usize, *smooth))
            }
            Geo::Tube { path, radii, seg, caps, smooth } => {
                let p: Vec<Vec3> = path.iter().map(|q| Vec3::from_array(*q)).collect();
                tris(prims::tube(&p, radii, *seg as usize, *caps, *smooth as usize))
            }
            Geo::Plane { size, div } => tris(prims::plane(size[0], size[1], *div as usize)),
            _ => 0,
        }
    }

    #[test]
    fn estimates_never_undercount() {
        let mut geos = Vec::new();
        for &bseg in &[1.0, 3.0, 8.0] {
            for &bevel in &[0.0, 0.05] {
                geos.push(Geo::Box { size: [1.0, 0.5, 0.3], bevel, bseg, chamfer: 0.0 });
                geos.push(Geo::Box { size: [1.0, 0.5, 0.3], bevel: 0.0, bseg, chamfer: bevel });
                geos.push(Geo::Cyl { r1: 0.3, r2: 0.2, h: 1.0, seg: 24.0, bevel, bseg });
                let star: Vec<[f32; 2]> = (0..10)
                    .map(|i| {
                        let a = i as f32 * std::f32::consts::TAU / 10.0;
                        let r = if i % 2 == 0 { 0.5 } else { 0.25 };
                        [r * a.cos(), r * a.sin()]
                    })
                    .collect();
                geos.push(Geo::Extrude { pts: star, depth: 0.2, bevel: bevel * 0.2, bseg, smooth: 30.0 });
            }
        }
        for &seg in &[6.0, 7.0, 32.0, 101.0] {
            geos.push(Geo::Sphere { r: 0.5, seg });
            geos.push(Geo::Capsule { r: 0.2, h: 0.5, seg });
            geos.push(Geo::Torus { major: 0.5, minor: 0.1, seg, rseg: 12.0 });
            geos.push(Geo::Lathe { pts: vec![[0.0, 0.0], [0.4, 0.1], [0.3, 0.6], [0.0, 0.7]], seg, smooth: 30.0, closed: false });
            geos.push(Geo::Lathe { pts: vec![[0.2, 0.0], [0.4, 0.1], [0.3, 0.6]], seg, smooth: 30.0, closed: true });
            for &smooth in &[0.0, 3.0] {
                geos.push(Geo::Tube {
                    path: vec![[0.0, 0.0, 0.0], [0.0, 1.0, 0.2], [0.3, 1.5, 0.0]],
                    radii: vec![0.1, 0.08, 0.0],
                    seg: (seg as f32).min(48.0),
                    caps: true,
                    smooth,
                });
            }
        }
        for &div in &[1.0, 4.0, 33.0] {
            geos.push(Geo::Plane { size: [2.0, 1.0], div });
        }
        for g in &geos {
            let (e, r) = (estimate(g, "t").unwrap(), real(g));
            assert!(r <= e, "{}: estimate {e} < real {r}", g.kind());
            assert!(e <= 4 * r + 200, "{}: estimate {e} far above real {r}", g.kind());
        }
    }

    #[test]
    fn limits_refuse_before_building() {
        let e = estimate(&Geo::Sphere { r: 1.0, seg: 100_000.0 }, "s").unwrap_err();
        assert_eq!(crate::errors::code_of(&e), Some(Code::Budget));
        assert!(e.to_string().contains("s: seg = 100000 is over the limit of 512"), "{e}");
        let e = estimate(&Geo::Plane { size: [1.0, 1.0], div: f32::INFINITY }, "p").unwrap_err();
        assert_eq!(crate::errors::code_of(&e), Some(Code::Param));
    }
}
