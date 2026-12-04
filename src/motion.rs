//! Motion checks for animation clips: moving parts that sink into other parts (more than they
//! already do at rest), parts that are left behind (they sit on a moving part but do not move
//! with it), parts that end up hanging in the air while something moves; for skeletons also feet
//! (contact markers) that slide, sink or float while planted, limbs that pass through each other,
//! and how much the body bobs.

use crate::build::{Built, ExNode};
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use serde::Serialize;

#[derive(Serialize, Debug)]
pub struct MotionReport {
    pub clip: String,
    pub moving: Vec<String>,
    pub warnings: Vec<String>,
    /// per contact marker: planted share of the clip, worst slide while planted, lowest point
    pub feet: Vec<FootReport>,
    /// vertical travel of the skeleton's root over the clip (m)
    pub bob_m: Option<f32>,
}

#[derive(Serialize, Debug)]
pub struct FootReport {
    pub name: String,
    pub planted: f32,
    pub slide_m: f32,
    pub min_y: f32,
    /// highest point in its swings (m above the ground)
    pub lift_m: f32,
    /// worst swing: share of its distance (in the ground's frame) covered low, fastest horizontal speed as a
    /// multiple of the clip's ground speed, and how fast it comes down onto the ground (m/s)
    pub low_share: f32,
    pub peak_x: f32,
    pub land_mps: f32,
}

/// Foot tolerances: planted = within 2 mm of the ground; sliding more than 5 mm while planted,
/// sinking more than 3 mm or resting more than 3 mm above the ground are reported.
const PLANT: f32 = 0.002;
const SLIDE: f32 = 0.005;
const SINK: f32 = 0.003;

struct PartGeo {
    /// local-space triangles (all sub-meshes)
    tris: Vec<[Vec3; 3]>,
    verts: Vec<Vec3>,
}

fn part_geo(b: &Built, pi: usize) -> PartGeo {
    let mut tris = Vec::new();
    let mut verts = Vec::new();
    for s in b.parts[pi].subs.iter().filter(|s| !s.card) {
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

fn face_samples(tris: &[[Vec3; 3]]) -> Vec<Vec3> {
    tris.iter()
        .flat_map(|t| {
            let c = (t[0] + t[1] + t[2]) / 3.0;
            [c, (t[0] * 4.0 + t[1] + t[2]) / 6.0, (t[0] + t[1] * 4.0 + t[2]) / 6.0, (t[0] + t[1] + t[2] * 4.0) / 6.0]
        })
        .collect()
}

/// A part in world space for a pose: rigid parts reuse their local geometry, skinned parts are deformed.
fn world_of(b: &Built, i: usize, g: &PartGeo, pose: &[Mat4]) -> Option<World> {
    if b.parts[i].skin.is_none() {
        return to_world(g, &pose[i]);
    }
    let mut tris = Vec::new();
    let mut verts = Vec::new();
    for s in b.parts[i].subs.iter().filter(|s| !s.card) {
        let m = b.sub_world(i, s, pose);
        for t in m.idx.chunks_exact(3) {
            tris.push([m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]]);
        }
        verts.extend(m.pos.iter().copied());
    }
    verts.extend(face_samples(&tris));
    let bbox = aabb(verts.iter().copied())?;
    Some(World { tris, verts, bbox })
}

fn seg_dist(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> f32 {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    let (s, t);
    if a <= 1e-12 && e <= 1e-12 {
        return r.length();
    }
    if a <= 1e-12 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= 1e-12 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let bb = d1.dot(d2);
            let den = a * e - bb * bb;
            let mut ss = if den > 1e-12 { ((bb * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
            let mut tt = (bb * ss + f) / e;
            if tt < 0.0 {
                tt = 0.0;
                ss = (-c / a).clamp(0.0, 1.0);
            } else if tt > 1.0 {
                tt = 1.0;
                ss = ((bb - c) / a).clamp(0.0, 1.0);
            }
            s = ss;
            t = tt;
        }
    }
    ((p1 + d1 * s) - (p2 + d2 * t)).length()
}

fn point_seg(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 1e-12 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    (p - (a + ab * t)).length()
}

/// Does the skin carried by bone `a` go inside the body where bone `b` is (or the other way round)? Surface points
/// of one limb, nudged 2 mm outwards, should be outside the closed skin; inside it with the other limb's skin as the
/// nearest surface (not counting its own) means it passed into that limb. Returns the deepest such point's distance
/// to the other limb's surface (None below 5 mm).
/// `cap_a` / `cap_b`: each bone's segment and core radius in this pose. A point counts only if it is also within
/// 1.6 core radii of the other bone, i.e. in that limb's flesh: skin folded into the trunk at a hip or shoulder,
/// next to the other limb's equally folded skin, is not a crossing.
struct Swing {
    lift: f32,
    low_h: f32,
    low_share: f32,
    peak_x: f32,
    peak_h: f32,
    land: f32,
    land_t: f32,
}

/// The worst of a foot's swings (runs of lifted samples between planted ones, wrapping round a looping clip),
/// in the ground's frame. "Low" = below half the swing's lift, but at least 5% of the root's height.
fn swing_stats(pts: &[Vec3], times: &[f32], planted: &[bool], c: &crate::build::Clip, ground: f32, root_h: f32) -> Option<Swing> {
    let n = pts.len();
    let first = planted.iter().position(|x| *x)?;
    if planted.iter().all(|x| *x) || n < 4 {
        return None;
    }
    // one pass starting at a planted sample; a looping clip's last sample repeats its first, so drop it and
    // carry the samples before `first` round to the end, one cycle later
    let m = if c.looping && n > 1 { n - 1 } else { n };
    let shift = c.speed * c.length;
    let mut seq: Vec<(f32, Vec3, bool)> = Vec::new();
    for k in first..m {
        seq.push((times[k], pts[k], planted[k]));
    }
    if c.looping {
        for k in 0..=first {
            seq.push((times[k] + c.length, pts[k] + shift, planted[k]));
        }
    }
    let gs = Vec3::new(c.speed.x, 0.0, c.speed.z).length();
    let mut worst: Option<Swing> = None;
    let mut k = 0;
    while k < seq.len() {
        if seq[k].2 {
            k += 1;
            continue;
        }
        let a = k - 1; // last planted before the swing (seq starts planted)
        let mut e = k;
        while e < seq.len() && !seq[e].2 {
            e += 1;
        }
        if e >= seq.len() {
            break; // the swing does not land inside the clip
        }
        let run = &seq[a..=e];
        let lift = run.iter().map(|x| x.1.y - ground).fold(0.0f32, f32::max);
        if lift > 0.01 {
            let low_h = (0.5 * lift).max(0.05 * root_h);
            let (mut dist, mut low, mut peak_v, mut peak_h) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for w in run.windows(2) {
                let d = Vec3::new(w[1].1.x - w[0].1.x, 0.0, w[1].1.z - w[0].1.z).length();
                let h = 0.5 * (w[0].1.y + w[1].1.y) - ground;
                dist += d;
                if h < low_h {
                    low += d;
                }
                let v = d / (w[1].0 - w[0].0).max(1e-4);
                if v > peak_v {
                    peak_v = v;
                    peak_h = h;
                }
            }
            let (l0, l1) = (run[run.len() - 2], run[run.len() - 1]);
            let land = (l0.1.y - l1.1.y) / (l1.0 - l0.0).max(1e-4);
            let sw = Swing {
                lift,
                low_h,
                low_share: if dist > 1e-4 { low / dist } else { 0.0 },
                peak_x: if gs > 0.05 { peak_v / gs } else { 0.0 },
                peak_h,
                land,
                land_t: l1.0 % c.length.max(1e-4),
            };
            let bad = |x: &Swing| x.low_share + x.peak_x / 5.0 + x.land;
            if worst.as_ref().map_or(true, |w| bad(&sw) > bad(w)) {
                worst = Some(sw);
            }
        }
        k = e;
    }
    worst
}

fn skin_crossing(b: &Built, pose: &[Mat4], bone_a: usize, bone_b: usize, cap_a: (Vec3, Vec3, f32), cap_b: (Vec3, Vec3, f32)) -> Option<f32> {
    let mut worst = 0.0f32;
    for (pi, part) in b.parts.iter().enumerate() {
        let Some(sk) = &part.skin else { continue };
        let (Some(ja), Some(jb)) = (sk.joints.iter().position(|&x| x == bone_a), sk.joints.iter().position(|&x| x == bone_b)) else { continue };
        let mut tris = Vec::new();
        let mut owner = Vec::new(); // dominant joint of each triangle's first vertex
        let mut pts: Vec<(Vec3, usize)> = Vec::new(); // (nudged point, its joint)
        for s in part.subs.iter().filter(|s| !s.card) {
            let m = b.sub_world(pi, s, pose);
            for t in m.idx.chunks_exact(3) {
                tris.push([m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]]);
                owner.push(s.joints[t[0] as usize][0] as usize);
            }
            for v in 0..m.pos.len() {
                let (jj, ww) = (s.joints[v], s.weights[v]);
                let j = jj[0] as usize;
                if (j == ja || j == jb) && ww[0] > 0.6 {
                    pts.push((m.pos[v] + m.nrm[v] * 0.002, j));
                }
            }
        }
        let step = (pts.len() / 400).max(1);
        for (p, j) in pts.iter().step_by(step) {
            if winding(*p, &tris) < 0.5 {
                continue;
            }
            let other = if *j == ja { jb } else { ja };
            // the nearest skin that is not this limb's own must be the other limb's: a point inside the body next to
            // the chest or flank is a fold at its own joint (armpit, groin), not a crossing
            let (mut d, mut who, mut at) = (f32::MAX, usize::MAX, Vec3::ZERO);
            for (t, o) in tris.iter().zip(&owner) {
                if *o == *j {
                    continue;
                }
                let dd = tri_dist(*p, t[0], t[1], t[2]);
                if dd < d {
                    d = dd;
                    who = *o;
                    at = (t[0] + t[1] + t[2]) / 3.0;
                }
            }
            let (c0, c1, cr) = if other == jb { cap_b } else { cap_a };
            if who == other && point_seg(*p, c0, c1) < cr * 1.6 {
                if std::env::var("FORGE_DEBUG").is_ok() && d > worst {
                    eprintln!("crossing: point {:?} of {} inside, {:.3} m from {}'s skin at {:?} (bone_a {})", p, sk.joints[*j], d, sk.joints[other], at, bone_a);
                }
                worst = worst.max(d);
            }
        }
    }
    (worst > 0.005).then_some(worst)
}

struct Bone<'a> {
    node: &'a ExNode,
    parent: Option<usize>,
    /// node id the bone's segment ends at (first bone or contact child)
    end: Option<usize>,
    /// which limb or appendage it belongs to: the contact marker below a leg bone, or the first bone of a
    /// chain without contacts (tail, neck + head); None for the trunk (bones with several contacts below)
    limb: Option<usize>,
}

fn bones_of(root: &ExNode) -> Vec<Bone<'_>> {
    fn contacts_below(n: &ExNode, out: &mut Vec<usize>) {
        if n.contact {
            out.push(n.id);
        }
        for c in &n.children {
            contacts_below(c, out);
        }
    }
    fn go<'a>(n: &'a ExNode, parent: Option<usize>, chain: Option<usize>, trunk_has_contacts: bool, out: &mut Vec<Bone<'a>>) {
        let (me, chain) = if n.bone {
            let mut cs = Vec::new();
            contacts_below(n, &mut cs);
            let end = n.children.iter().find(|c| c.bone || c.contact).map(|c| c.id);
            let group = match cs.len() {
                1 => Some(cs[0]),
                // a chain with no feet (tail, neck/head) hanging off a trunk that has feet
                0 if trunk_has_contacts => Some(chain.unwrap_or(n.id) + 1_000_000),
                _ => None,
            };
            let chain = if cs.is_empty() { chain.or(Some(n.id)) } else { None };
            out.push(Bone { node: n, parent, end, limb: group });
            (Some(n.id), chain)
        } else {
            (parent, chain)
        };
        for c in &n.children {
            go(c, me, chain, trunk_has_contacts, out);
        }
    }
    let mut cs = Vec::new();
    contacts_below(root, &mut cs);
    let mut out = Vec::new();
    go(root, None, None, !cs.is_empty(), &mut out);
    out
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
    let differs = |a: &Mat4, b: &Mat4| (*a - *b).to_cols_array().iter().any(|x| x.abs() > 1e-5);
    let moving: Vec<bool> = (0..n)
        .map(|i| match &b.parts[i].skin {
            Some(sk) => poses.iter().any(|p| sk.joints.iter().any(|&j| differs(&p[b.node_slot(j)], &rest[b.node_slot(j)]))),
            None => poses.iter().any(|p| differs(&p[i], &rest[i])),
        })
        .collect();
    let mut warnings = Vec::new();
    let names = |i: usize| b.parts[i].path.clone();
    let rest_w: Vec<Option<World>> = (0..n).map(|i| world_of(b, i, &geos[i], &rest)).collect();
    let rest_boxes: Vec<Option<(Vec3, Vec3)>> = rest_w.iter().map(|w| w.as_ref().map(|w| w.bbox)).collect();
    let ground = b.solid_bounds().map(|x| x.0.y.min(0.0)).unwrap_or(0.0);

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

    // 2. sinking in: per pair, worst depth over the clip compared with the rest pose; 3. hanging: parts that
    // float in a pose but not at rest. The poses are measured in parallel and merged in time order, so the
    // report is the same as one pose after another; a pair's rest depth is measured once.
    let per_pose: Vec<(Vec<(usize, usize, f32)>, Vec<bool>)> = poses
        .par_iter()
        .map(|pose| {
            let w: Vec<Option<World>> = (0..n).map(|i| if moving[i] { world_of(b, i, &geos[i], pose) } else { None }).collect();
            let get = |i: usize| if moving[i] { w[i].as_ref() } else { rest_w[i].as_ref() };
            let mut deep = Vec::new();
            for a in (0..n).filter(|&i| moving[i]) {
                for o in 0..n {
                    if o == a || (moving[o] && o < a) {
                        continue;
                    }
                    // moving parts that move together (same transform) are not checked against each other
                    if moving[o] && b.parts[a].skin.is_none() && b.parts[o].skin.is_none() && !differs(&pose[a], &pose[o]) && !differs(&rest[a], &rest[o]) {
                        continue;
                    }
                    let (Some(wa), Some(wo)) = (get(a), get(o)) else { continue };
                    let d = pen(wa, wo);
                    if d > TOL {
                        deep.push((a, o, d));
                    }
                }
            }
            let boxes: Vec<Option<(Vec3, Vec3)>> = (0..n).map(|i| get(i).map(|w| w.bbox)).collect();
            (deep, floating(&boxes, ground))
        })
        .collect();
    let mut worst: Vec<(f32, f32, usize, usize)> = Vec::new(); // (extra depth, time, mover, other)
    let mut hang: Vec<Option<f32>> = vec![None; n];
    let mut rest_depth: std::collections::HashMap<(usize, usize), f32> = std::collections::HashMap::new();
    for ((deep, float), &t) in per_pose.iter().zip(&times) {
        for &(a, o, d) in deep {
            let d0 = *rest_depth.entry((a, o)).or_insert_with(|| match (rest_w[a].as_ref(), rest_w[o].as_ref()) {
                (Some(ra), Some(ro)) => pen(ra, ro),
                _ => 0.0,
            });
            let extra = d - d0;
            if extra > TOL {
                match worst.iter_mut().find(|x| x.2 == a && x.3 == o) {
                    Some(x) if x.0 < extra => *x = (extra, t, a, o),
                    Some(_) => {}
                    None => worst.push((extra, t, a, o)),
                }
            }
        }
        for (i, f) in float.iter().enumerate() {
            if *f && !rest_floating[i] && hang[i].is_none() {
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
    let mut nodes_all = Vec::new();
    crate::build::flat_nodes(&b.root, &mut nodes_all);
    let has_feet = nodes_all.iter().any(|x| x.contact);
    for (i, h) in hang.iter().enumerate() {
        if b.parts[i].skin.is_some() && has_feet {
            continue;
        }
        if let Some(t) = h {
            warnings.push(format!("t={t:.2}s: '{}' hangs in the air (it touches nothing that reaches the ground)", names(i)));
        }
    }
    // 4. feet: contact markers, in the ground's frame (in-place clips move the ground at -speed); the ground is
    // y = 0 by convention (a model whose lowest vertex is a few mm off it still stands on y = 0)
    let bones = bones_of(&b.root);
    let mut all = Vec::new();
    crate::build::flat_nodes(&b.root, &mut all);
    let ground = if ground.abs() < 0.01 { 0.0 } else { ground };
    // the skeleton root's rest height above the ground: the size the swing thresholds scale with
    let root_h = bones
        .iter()
        .find(|x| x.parent.is_none())
        .map(|rb| rest[b.node_slot(rb.node.id)].transform_point3(Vec3::ZERO).y - ground)
        .unwrap_or(0.5)
        .max(0.05);
    let mut feet = Vec::new();
    for cn in all.iter().filter(|x| x.contact) {
        let slot = b.node_slot(cn.id);
        let pts: Vec<Vec3> = poses.iter().zip(&times).map(|(p, &t)| p[slot].transform_point3(Vec3::ZERO) + c.speed * t).collect();
        let min_y = pts.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let still = !pts.iter().any(|p| (*p - pts[0]).length() > 1e-4);
        if min_y < ground - SINK {
            warnings.push(format!("foot '{}' goes {:.3} m below the ground", cn.name, ground - min_y));
        }
        let planted: Vec<bool> = pts.iter().map(|p| p.y <= ground + PLANT).collect();
        let share = planted.iter().filter(|x| **x).count() as f32 / pts.len().max(1) as f32;
        if !still && share == 0.0 && min_y > ground + PLANT {
            warnings.push(format!("foot '{}' never touches the ground in this clip (lowest {:.3} m above it)", cn.name, min_y - ground));
        }
        // slide: horizontal drift inside each planted run
        let (mut slide, mut slide_t) = (0.0f32, 0.0f32);
        let mut start: Option<usize> = None;
        for k in 0..pts.len() {
            if planted[k] {
                let s0 = *start.get_or_insert(k);
                let d = Vec3::new(pts[k].x - pts[s0].x, 0.0, pts[k].z - pts[s0].z).length();
                if d > slide {
                    slide = d;
                    slide_t = times[k];
                }
            } else {
                start = None;
            }
        }
        if slide > SLIDE {
            warnings.push(format!("t={slide_t:.2}s: foot '{}' slides {:.3} m while planted (speed {:.2} m/s)", cn.name, slide, c.speed.length()));
        }
        // floating: standing still (in the ground's frame) above the ground
        for k in 1..pts.len() {
            let dt = (times[k] - times[k - 1]).max(1e-4);
            let v = (pts[k] - pts[k - 1]).length() / dt;
            let h = pts[k].y - ground;
            if v < 0.02 && h > SINK && h < 0.05 {
                warnings.push(format!("t={:.2}s: foot '{}' stands still {:.3} m above the ground (floating)", times[k], cn.name, h));
                break;
            }
        }
        let sw = swing_stats(&pts, &times, &planted, c, ground, root_h);
        if let Some(st) = &sw {
            if st.low_share > 0.4 {
                warnings.push(format!(
                    "foot '{}' skims: {:.0}% of its swing distance is covered below {:.3} m (half its {:.3} m lift); lift it before it travels",
                    cn.name, st.low_share * 100.0, st.low_h, st.lift
                ));
            }
            if st.peak_x > 5.0 {
                warnings.push(format!("foot '{}' darts forward at {:.1}x the ground speed in its swing (5x at most reads as a walk)", cn.name, st.peak_x));
            }
            if st.peak_h < 0.5 * st.lift {
                warnings.push(format!(
                    "foot '{}' moves fastest only {:.3} m up ({:.0}% of its lift): it should be highest when it is fastest",
                    cn.name, st.peak_h, 100.0 * st.peak_h / st.lift.max(1e-4)
                ));
            }
            if st.land > 0.5 {
                warnings.push(format!("t={:.2}s: foot '{}' stamps down at {:.2} m/s (0.5 at most: ease it onto the ground)", st.land_t, cn.name, st.land));
            }
        }
        let r3 = |x: f32| (x * 1000.0).round() / 1000.0;
        let r2 = |x: f32| (x * 100.0).round() / 100.0;
        feet.push(FootReport {
            name: cn.name.clone(),
            planted: r2(share),
            slide_m: r3(slide),
            min_y: r3(min_y),
            lift_m: sw.as_ref().map_or(0.0, |x| r3(x.lift)),
            low_share: sw.as_ref().map_or(0.0, |x| r2(x.low_share)),
            peak_x: sw.as_ref().map_or(0.0, |x| r2(x.peak_x)),
            land_mps: sw.as_ref().map_or(0.0, |x| r2(x.land)),
        });
    }

    // 5. limbs passing through each other: capsules around limb bones, sized from the skin
    let pos_of = |p: &[Mat4], id: usize| p[b.node_slot(id)].transform_point3(Vec3::ZERO);
    let mut radius: Vec<Option<f32>> = vec![None; bones.len()];
    // leaf bones (tail tip, head) have no child to end at: their segment runs from the joint to twice the
    // centroid of the vertices they carry, kept in the bone's local frame so it follows the pose
    let mut leaf_end: Vec<Option<Vec3>> = vec![None; bones.len()];
    for (bi, bn) in bones.iter().enumerate() {
        if bn.limb.is_none() {
            continue;
        }
        let dominant = |bn: &Bone| -> Vec<Vec3> {
            let mut out = Vec::new();
            for (pi, part) in b.parts.iter().enumerate() {
                let Some(sk) = &part.skin else { continue };
                let Some(j) = sk.joints.iter().position(|&x| x == bn.node.id) else { continue };
                for s in part.subs.iter().filter(|s| !s.card) {
                    let m = b.sub_world(pi, s, &rest);
                    for (v, (jj, ww)) in s.joints.iter().zip(&s.weights).enumerate() {
                        if jj[0] as usize == j && ww[0] > 0.5 {
                            out.push(m.pos[v]);
                        }
                    }
                }
            }
            out
        };
        let pts = dominant(bn);
        if pts.len() < 8 {
            continue;
        }
        let a = pos_of(&rest, bn.node.id);
        let e = match bn.end {
            Some(x) => pos_of(&rest, x),
            None => {
                let c = pts.iter().fold(Vec3::ZERO, |s, p| s + *p) / pts.len() as f32;
                let e = a + (c - a) * 2.0;
                leaf_end[bi] = Some(rest[b.node_slot(bn.node.id)].inverse().transform_point3(e));
                e
            }
        };
        // the limb's core: 30th percentile of its vertices' distance from the bone (a median counts the
        // muscle bulk of haunches and shoulders, which overlaps its neighbours without anything passing through)
        let mut ds: Vec<f32> = pts.iter().map(|p| point_seg(*p, a, e)).collect();
        ds.sort_by(|x, y| x.total_cmp(y));
        radius[bi] = Some(ds[ds.len() * 3 / 10]);
    }
    let seg = |p: &[Mat4], bi: usize| {
        let bn = &bones[bi];
        let a = pos_of(p, bn.node.id);
        let e = match (bn.end, leaf_end[bi]) {
            (Some(x), _) => pos_of(p, x),
            (None, Some(local)) => p[b.node_slot(bn.node.id)].transform_point3(local),
            _ => a,
        };
        (a, e)
    };
    let mut crossing: Vec<(f32, f32, usize, usize)> = Vec::new();
    for i in 0..bones.len() {
        for j in i + 1..bones.len() {
            let (Some(ri), Some(rj)) = (radius[i], radius[j]) else { continue };
            if bones[i].limb == bones[j].limb {
                continue;
            }
            let ((a0, a1), (b0, b1)) = (seg(&rest, i), seg(&rest, j));
            let d0 = (ri + rj - seg_dist(a0, a1, b0, b1)).max(0.0);
            for (p, &t) in poses.iter().zip(&times) {
                let ((a0, a1), (b0, b1)) = (seg(p, i), seg(p, j));
                let extra = ri + rj - seg_dist(a0, a1, b0, b1) - d0;
                if extra > 0.01 {
                    match crossing.iter_mut().find(|x| x.2 == i && x.3 == j) {
                        Some(x) if x.0 < extra => *x = (extra, t, i, j),
                        Some(_) => {}
                        None => crossing.push((extra, t, i, j)),
                    }
                }
            }
        }
    }
    // the capsules only flag candidates; confirm on the deformed skin at the worst moment
    crossing.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut confirmed = Vec::new();
    for (_, t, i, j) in crossing.iter().take(12) {
        let k = times.iter().position(|x| x == t).unwrap_or(0);
        let ((a0, a1), (b0, b1)) = (seg(&poses[k], *i), seg(&poses[k], *j));
        let (ri, rj) = (radius[*i].unwrap_or(0.0), radius[*j].unwrap_or(0.0));
        if let Some(depth) = skin_crossing(b, &poses[k], bones[*i].node.id, bones[*j].node.id, (a0, a1, ri), (b0, b1, rj)) {
            confirmed.push((depth, *t, *i, *j));
        }
    }
    confirmed.sort_by(|x, y| y.0.total_cmp(&x.0));
    for (depth, t, i, j) in confirmed.iter().take(6) {
        warnings.push(format!("t={t:.2}s: limbs '{}' and '{}' pass through each other ({:.3} m deep)", bones[*i].node.name, bones[*j].node.name, depth));
    }

    // 6. bob: vertical travel of the skeleton's root bone
    let bob_m = bones.iter().find(|x| x.parent.is_none()).map(|rb| {
        let ys: Vec<f32> = poses.iter().map(|p| pos_of(p, rb.node.id).y).collect();
        let range = ys.iter().fold(f32::MIN, |a, &y| a.max(y)) - ys.iter().fold(f32::MAX, |a, &y| a.min(y));
        let h = (pos_of(&rest, rb.node.id).y - ground).max(0.1);
        if range > 0.05 * h {
            warnings.push(format!("the body ('{}') bobs {:.3} m, {:.0}% of its height: more than 5% looks bouncy", rb.node.name, range, range / h * 100.0));
        }
        (range * 1000.0).round() / 1000.0
    });

    MotionReport { clip: c.name.clone(), moving: (0..n).filter(|&i| moving[i]).map(names).collect(), warnings, feet, bob_m }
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

    /// A small skinned quadruped; `clip` is Luau inserted after the rig (it can use `rig`).
    fn dog(clip: &str) -> Built {
        scene(&format!(
            r#"
local rig = quadruped{{
  hips = {{0, 0.5, -0.3}}, spine = {{0, 0.5, 0}}, chest = {{0, 0.5, 0.3}}, neck = {{0, 0.6, 0.4}}, head = {{0, 0.7, 0.5}},
  front = {{ {{0.1, 0.45, 0.3}}, {{0.1, 0.25, 0.27}}, {{0.1, 0.04, 0.3}}, {{0.1, 0, 0.36}} }},
  hind = {{ {{0.1, 0.45, -0.3}}, {{0.1, 0.25, -0.26}}, {{0.1, 0.04, -0.33}}, {{0.1, 0, -0.27}} }},
}}
{clip}
return group{{ name = "dog", rig,
  sculpt{{ name = "body", voxel = 0.02, skin = "hips", bone = "spine", parts = {{
    S.capsule{{ a = {{0, 0.5, -0.32}}, b = {{0, 0.5, 0.32}}, r = 0.11 }},
    S.capsule{{ bone = "upperarm_L", a = {{0.1, 0.45, 0.3}}, b = {{0.1, 0.25, 0.27}}, r = 0.035, blend = 0.03, mirror = "x" }},
    S.capsule{{ bone = "forearm_L", a = {{0.1, 0.25, 0.27}}, b = {{0.1, 0.06, 0.3}}, r = 0.03, blend = 0.02, mirror = "x" }},
    S.capsule{{ bone = "paw_L", a = {{0.1, 0.04, 0.29}}, b = {{0.1, 0.04, 0.33}}, r = 0.04, blend = 0.02, mirror = "x" }},
    S.capsule{{ bone = "thigh_L", a = {{0.1, 0.45, -0.3}}, b = {{0.1, 0.25, -0.26}}, r = 0.04, blend = 0.03, mirror = "x" }},
    S.capsule{{ bone = "shin_L", a = {{0.1, 0.25, -0.26}}, b = {{0.1, 0.06, -0.33}}, r = 0.03, blend = 0.02, mirror = "x" }},
    S.capsule{{ bone = "foot_L", a = {{0.1, 0.04, -0.32}}, b = {{0.1, 0.04, -0.28}}, r = 0.04, blend = 0.02, mirror = "x" }},
  }} }},
}}"#
        ))
    }

    fn warn(b: &Built) -> String {
        check_clip(b, 0).warnings.join("\n")
    }

    #[test]
    fn a_reachable_walk_is_clean_and_reports_feet() {
        let b = dog(r#"walk{ rig = rig, length = 1, stride = 0.12, lift = 0.04 }"#);
        let r = check_clip(&b, 0);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(r.feet.len(), 4);
        for f in &r.feet {
            assert!(f.slide_m <= SLIDE && f.planted > 0.5 && f.planted < 0.75, "{f:?}");
        }
        assert!(r.bob_m.unwrap() > 0.01 && r.bob_m.unwrap() < 0.03);
        // the clip carries the ground speed, and the skinned body counts as moving
        assert!((b.clips[0].speed.z - 0.12 / (0.62 * 1.0)).abs() < 1e-4);
        assert_eq!(r.moving.len(), 1);
    }

    #[test]
    fn catches_sliding_sinking_floating_feet_and_bob() {
        // the whole body glides 10 cm forward with no ground speed: every planted paw slides
        let w = warn(&dog(r#"clip{ name = "glide", length = 1, { node = "hips", pos = { {0, {0,0.5,-0.3}}, {1, {0,0.5,-0.2}} }, ease = "linear" } }"#));
        assert!(w.contains("foot 'contact_front_L' slides 0.10"), "{w}");
        // ... but the same motion with a matching clip speed is a clean in-place cycle
        let w = warn(&dog(r#"clip{ name = "glide", length = 1, speed = {0, 0, -0.1}, { node = "hips", pos = { {0, {0,0.5,-0.3}}, {1, {0,0.5,-0.2}} }, ease = "linear" } }"#));
        assert!(!w.contains("slides"), "{w}");
        // sinking into the ground
        let w = warn(&dog(r#"clip{ name = "sink", length = 1, { node = "hips", pos = { {0, {0,0.5,-0.3}}, {1, {0,0.44,-0.3}} } } }"#));
        assert!(w.contains("foot 'contact_hind_R' goes 0.06"), "{w}");
        // hovering 2 cm above the ground: paws stand still in the air
        let w = warn(&dog(r#"clip{ name = "hover", length = 1, { node = "hips", pos = { {0, {0,0.52,-0.3}}, {1, {0,0.52,-0.3}} } }, { node = "head", rot = { {0, {0,0,0}}, {1, {10,0,0}} } } }"#));
        assert!(w.contains("never touches the ground") || w.contains("floating"), "{w}");
        // a big bounce
        let w = warn(&dog(r#"clip{ name = "bounce", length = 1, loop = true, { node = "hips", pos = { {0, {0,0.5,-0.3}}, {0.5, {0,0.6,-0.3}}, {1, {0,0.5,-0.3}} } } }"#));
        assert!(w.contains("bobs 0.10"), "{w}");
    }

    #[test]
    fn catches_skimming_and_stamping_swings() {
        // planted for half the cycle, then the paws sweep back 2 cm above the ground: a shuffle
        let w = warn(&dog(r#"clip{ name = "skim", length = 1, loop = true, speed = {0, 0, -0.4}, { node = "hips", ease = "linear",
            pos = { {0, {0,0.5,-0.3}}, {0.5, {0,0.5,-0.1}}, {0.55, {0,0.52,-0.12}}, {0.95, {0,0.52,-0.28}}, {1, {0,0.5,-0.3}} } } }"#));
        assert!(w.contains("foot 'contact_front_L' skims"), "{w}");
        // lifted 10 cm, then dropped onto the ground in a thirtieth of a second
        let w = warn(&dog(r#"clip{ name = "stamp", length = 1, loop = true, { node = "hips", ease = "linear",
            pos = { {0, {0,0.5,-0.3}}, {0.3, {0,0.5,-0.3}}, {0.4, {0,0.6,-0.3}}, {0.9, {0,0.6,-0.3}}, {0.933, {0,0.5,-0.3}}, {1, {0,0.5,-0.3}} } } }"#));
        assert!(w.contains("stamps down"), "{w}");
    }

    #[test]
    fn catches_legs_passing_through_each_other() {
        // the left foreleg swings inwards across the right one
        let w = warn(&dog(r#"clip{ name = "cross", length = 1, { node = "upperarm_L", rot = { {0, {0,0,0}}, {1, {0,0,-55}} } } }"#));
        assert!(w.contains("_L' and '") && w.contains("pass through each other"), "{w}");
        // swinging it forwards and back stays clear of the other legs
        let w = warn(&dog(r#"clip{ name = "swing", length = 1, { node = "upperarm_L", rot = { {0, {0,0,0}}, {1, {-30,0,0}} } } }"#));
        assert!(!w.contains("pass through"), "{w}");
    }

    #[test]
    fn an_unreachable_stride_is_an_error_with_a_suggestion() {
        let e = crate::script::run_source(
            r#"
local rig = quadruped{ hips = {0, 0.5, -0.3}, spine = {0, 0.5, 0}, chest = {0, 0.5, 0.3}, neck = {0, 0.6, 0.4}, head = {0, 0.7, 0.5},
  front = { {0.1, 0.45, 0.3}, {0.1, 0.25, 0.27}, {0.1, 0.04, 0.3}, {0.1, 0, 0.36} },
  hind = { {0.1, 0.45, -0.3}, {0.1, 0.25, -0.26}, {0.1, 0.04, -0.33}, {0.1, 0, -0.27} } }
walk{ rig = rig, stride = 0.9 }
return group{ rig, box{ size = {0.1, 0.1, 0.1}, at = {0, 0.05, 0} } }"#,
            "test",
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("stride 0.900 is too long") && e.contains("Use stride <="), "{e}");
    }
}

