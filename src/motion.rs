//! Motion checks for animation clips: moving parts that sink into other parts (more than they
//! already do at rest), parts that are left behind (they sit on a moving part but do not move
//! with it), and parts that end up hanging in the air while something moves.

use crate::build::Built;
use glam::{Mat4, Vec3};
use serde::Serialize;

#[derive(Serialize, Debug)]
pub struct MotionReport {
    pub clip: String,
    pub moving: Vec<String>,
    pub warnings: Vec<String>,
}

struct PartGeo {
    /// local-space triangles (all sub-meshes)
    tris: Vec<[Vec3; 3]>,
    verts: Vec<Vec3>,
}

fn part_geo(b: &Built, pi: usize) -> PartGeo {
    let mut tris = Vec::new();
    let mut verts = Vec::new();
    for s in &b.parts[pi].subs {
        let m = &s.mesh;
        for t in m.idx.chunks_exact(3) {
            tris.push([m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]]);
        }
        let mut used: Vec<u32> = m.idx.clone();
        used.sort_unstable();
        used.dedup();
        verts.extend(used.iter().map(|&i| m.pos[i as usize]));
    }
    // sample the faces too (centroid and three inner points), so large faces that cross another
    // part are caught even when every corner lies outside or exactly on its surface
    let inner: Vec<Vec3> = tris
        .iter()
        .flat_map(|t| {
            let c = (t[0] + t[1] + t[2]) / 3.0;
            [c, (t[0] * 4.0 + t[1] + t[2]) / 6.0, (t[0] + t[1] * 4.0 + t[2]) / 6.0, (t[0] + t[1] + t[2] * 4.0) / 6.0]
        })
        .collect();
    verts.extend(inner);
    PartGeo { tris, verts }
}

fn aabb(points: impl Iterator<Item = Vec3>) -> Option<(Vec3, Vec3)> {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut any = false;
    for p in points {
        lo = lo.min(p);
        hi = hi.max(p);
        any = true;
    }
    any.then_some((lo, hi))
}

fn overlap(a: (Vec3, Vec3), b: (Vec3, Vec3), margin: f32) -> bool {
    a.0.x <= b.1.x + margin
        && b.0.x <= a.1.x + margin
        && a.0.y <= b.1.y + margin
        && b.0.y <= a.1.y + margin
        && a.0.z <= b.1.z + margin
        && b.0.z <= a.1.z + margin
}

/// Generalized winding number of a closed triangle mesh around `p` (≈1 inside, ≈0 outside).
fn winding(p: Vec3, tris: &[[Vec3; 3]]) -> f32 {
    let mut w = 0.0;
    for t in tris {
        let (a, b, c) = (t[0] - p, t[1] - p, t[2] - p);
        let (la, lb, lc) = (a.length(), b.length(), c.length());
        if la < 1e-9 || lb < 1e-9 || lc < 1e-9 {
            return 0.5;
        }
        let num = a.dot(b.cross(c));
        let den = la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb;
        w += 2.0 * num.atan2(den);
    }
    w / (4.0 * std::f32::consts::PI)
}

/// Distance from `p` to triangle abc.
fn tri_dist(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return ap.length();
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return bp.length();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (p - (a + ab * v)).length();
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return cp.length();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (p - (a + ac * w)).length();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (p - (b + (c - b) * w)).length();
    }
    let n = ab.cross(ac);
    let nl = n.length();
    if nl < 1e-12 {
        return ap.length();
    }
    (ap.dot(n) / nl).abs()
}

/// How deep the vertices of `a` sit inside `b` (both already in world space), 0 if not at all.
fn depth_into(a_verts: &[Vec3], b_tris: &[[Vec3; 3]], b_box: (Vec3, Vec3)) -> f32 {
    let mut worst = 0.0f32;
    for &p in a_verts {
        if p.cmplt(b_box.0).any() || p.cmpgt(b_box.1).any() {
            continue;
        }
        if winding(p, b_tris) > 0.5 {
            let d = b_tris.iter().map(|t| tri_dist(p, t[0], t[1], t[2])).fold(f32::MAX, f32::min);
            worst = worst.max(d);
        }
    }
    worst
}

struct World {
    tris: Vec<[Vec3; 3]>,
    verts: Vec<Vec3>,
    bbox: (Vec3, Vec3),
}

fn to_world(g: &PartGeo, m: &Mat4) -> Option<World> {
    let verts: Vec<Vec3> = g.verts.iter().map(|&v| m.transform_point3(v)).collect();
    let tris: Vec<[Vec3; 3]> = g.tris.iter().map(|t| t.map(|v| m.transform_point3(v))).collect();
    let bbox = aabb(verts.iter().copied())?;
    Some(World { tris, verts, bbox })
}

/// Penetration depth between two parts in either direction.
fn pen(a: &World, b: &World) -> f32 {
    if !overlap(a.bbox, b.bbox, 0.0) {
        return 0.0;
    }
    depth_into(&a.verts, &b.tris, b.bbox).max(depth_into(&b.verts, &a.tris, a.bbox))
}

/// Parts not connected to the ground through touching bounding boxes (2 mm).
fn floating(boxes: &[Option<(Vec3, Vec3)>], ground: f32) -> Vec<bool> {
    let n = boxes.len();
    let mut on = vec![false; n];
    let mut stack: Vec<usize> = Vec::new();
    for (i, b) in boxes.iter().enumerate() {
        if let Some(b) = b {
            if b.0.y <= ground + 0.002 {
                on[i] = true;
                stack.push(i);
            }
        }
    }
    while let Some(i) = stack.pop() {
        let bi = boxes[i].unwrap();
        for j in 0..n {
            if !on[j] {
                if let Some(bj) = boxes[j] {
                    if overlap(bi, bj, 0.002) {
                        on[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
    }
    (0..n).map(|i| boxes[i].is_some() && !on[i]).collect()
}

const TOL: f32 = 0.003;

pub fn check_clip(b: &Built, ci: usize) -> MotionReport {
    let c = &b.clips[ci];
    let rest = b.rest();
    let n = b.parts.len();
    let geos: Vec<PartGeo> = (0..n).map(|i| part_geo(b, i)).collect();
    // sample at most ~60 poses
    let step = (c.times.len() / 60).max(1);
    let mut times: Vec<f32> = c.times.iter().step_by(step).copied().collect();
    if let Some(&last) = c.times.last() {
        if times.last() != Some(&last) {
            times.push(last);
        }
    }
    let poses: Vec<Vec<Mat4>> = times.iter().map(|&t| b.pose(ci, t)).collect();
    let moving: Vec<bool> = (0..n)
        .map(|i| poses.iter().any(|p| (p[i] - rest[i]).to_cols_array().iter().any(|x| x.abs() > 1e-5)))
        .collect();
    let mut warnings = Vec::new();
    let names = |i: usize| b.parts[i].path.clone();
    let rest_w: Vec<Option<World>> = (0..n).map(|i| to_world(&geos[i], &rest[i])).collect();
    let rest_boxes: Vec<Option<(Vec3, Vec3)>> = rest_w.iter().map(|w| w.as_ref().map(|w| w.bbox)).collect();
    let ground = b.bounds().map(|x| x.0.y.min(0.0)).unwrap_or(0.0);

    // 1. left behind: a still part that, at rest, is held up only by moving parts
    let rest_floating = floating(&rest_boxes, ground);
    let without_moving: Vec<Option<(Vec3, Vec3)>> = (0..n).map(|i| if moving[i] { None } else { rest_boxes[i] }).collect();
    for (i, f) in floating(&without_moving, ground).into_iter().enumerate() {
        if f && !rest_floating[i] {
            warnings.push(format!(
                "'{}' rests only on moving part(s) but does not move with them: make it a child of the moving group?",
                names(i)
            ));
        }
    }

    // 2. sinking in: per pair, worst depth over the clip compared with the rest pose
    let mut worst: Vec<(f32, f32, usize, usize)> = Vec::new(); // (extra depth, time, mover, other)
    let mut hang: Vec<Option<f32>> = vec![None; n];
    for (pose, &t) in poses.iter().zip(&times) {
        let w: Vec<Option<World>> = (0..n).map(|i| if moving[i] { to_world(&geos[i], &pose[i]) } else { None }).collect();
        let get = |i: usize| if moving[i] { w[i].as_ref() } else { rest_w[i].as_ref() };
        for a in (0..n).filter(|&i| moving[i]) {
            for o in 0..n {
                if o == a || (moving[o] && o < a) {
                    continue;
                }
                // moving parts that move together (same transform) are not checked against each other
                if moving[o] && (pose[a] - pose[o]).to_cols_array().iter().all(|x| x.abs() < 1e-5) && (rest[a] - rest[o]).to_cols_array().iter().all(|x| x.abs() < 1e-5) {
                    continue;
                }
                let (Some(wa), Some(wo)) = (get(a), get(o)) else { continue };
                let d = pen(wa, wo);
                if d <= TOL {
                    continue;
                }
                let d0 = match (rest_w[a].as_ref(), rest_w[o].as_ref()) {
                    (Some(ra), Some(ro)) => pen(ra, ro),
                    _ => 0.0,
                };
                let extra = d - d0;
                if extra > TOL {
                    match worst.iter_mut().find(|x| x.2 == a && x.3 == o) {
                        Some(x) if x.0 < extra => *x = (extra, t, a, o),
                        Some(_) => {}
                        None => worst.push((extra, t, a, o)),
                    }
                }
            }
        }
        // 3. hanging: parts that float in this pose but not at rest
        let boxes: Vec<Option<(Vec3, Vec3)>> = (0..n).map(|i| get(i).map(|w| w.bbox)).collect();
        for (i, f) in floating(&boxes, ground).into_iter().enumerate() {
            if f && !rest_floating[i] && hang[i].is_none() {
                hang[i] = Some(t);
            }
        }
    }
    worst.sort_by(|x, y| y.0.total_cmp(&x.0));
    for (extra, t, a, o) in worst.iter().take(8) {
        warnings.push(format!("t={t:.2}s: '{}' sinks {:.3} m into '{}'", names(*a), extra, names(*o)));
    }
    if worst.len() > 8 {
        warnings.push(format!("... and {} more sinking pairs", worst.len() - 8));
    }
    for (i, h) in hang.iter().enumerate() {
        if let Some(t) = h {
            warnings.push(format!("t={t:.2}s: '{}' hangs in the air (it touches nothing that reaches the ground)", names(i)));
        }
    }
    MotionReport { clip: c.name.clone(), moving: (0..n).filter(|&i| moving[i]).map(names).collect(), warnings }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(src: &str) -> Built {
        let desc = crate::script::run_source(src, "test").unwrap();
        crate::build::build(&desc, "test").unwrap()
    }

    #[test]
    fn catches_sinking_and_left_behind_parts() {
        // a lid on a box; the lid swings down into the box (wrong sign), and a knob was put on
        // the box instead of the lid
        let b = scene(
            r#"
clip{ name = "bad", length = 1, { node = "lid", rot = { {0, {0,0,0}}, {1, {30,0,0}} }, ease = "linear" } }
return group{
  box{ name = "base", size = {1, 0.5, 1}, at = {0, 0.25, 0} },
  group{ name = "lid", at = {0, 0.5, -0.5}, box{ name = "top", size = {1, 0.05, 1}, at = {0, 0.025, 0.5} } },
  sphere{ name = "knob", r = 0.03, at = {0, 0.56, 0.4} },
}"#,
        );
        let r = check_clip(&b, 0);
        let all = r.warnings.join("\n");
        assert!(all.contains("lid/top' sinks") && all.contains("/base'"), "{all}");
        assert!(all.contains("knob' rests only on moving part"), "{all}");
        // opening the right way is clean
        let good = scene(
            r#"
clip{ name = "open", length = 1, { node = "lid", rot = { {0, {0,0,0}}, {1, {-100,0,0}} } } }
return group{
  box{ name = "base", size = {1, 0.5, 1}, at = {0, 0.25, 0} },
  group{ name = "lid", at = {0, 0.5, -0.5}, box{ name = "top", size = {1, 0.05, 1}, at = {0, 0.025, 0.5} } },
}"#,
        );
        let r = check_clip(&good, 0);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(r.moving.len(), 1);
        assert!(r.moving[0].ends_with("lid/top"));
    }
}

