//! Geometry queries on world-space triangle meshes for the semantic checks: a bounding-volume tree,
//! exact distances (point, segment and mesh to mesh, overlap counts as 0), containment and a part's
//! long axis. Distances are exact (not bounding boxes), so a strut 16 mm off a wall reads 16 mm.

use glam::Vec3;
use std::collections::HashSet;

/// A closed surface in world space with its edges and a tree over its triangles.
pub struct Solid {
    pub tris: Vec<[Vec3; 3]>,
    pub edges: Vec<[Vec3; 2]>,
    pub verts: Vec<Vec3>,
    pub lo: Vec3,
    pub hi: Vec3,
    bvh: Vec<Node>,
    order: Vec<u32>,
}

struct Node {
    lo: Vec3,
    hi: Vec3,
    /// leaf: first index into `order`; inner: index of the left child (the right one follows it)
    first: u32,
    /// leaf: triangle count; inner: 0
    count: u32,
}

const LEAF: usize = 4;

impl Solid {
    /// From indexed meshes (positions + triangle indices) already in world space.
    pub fn new<'a>(meshes: impl IntoIterator<Item = (&'a [Vec3], &'a [u32])>) -> Solid {
        let mut tris = Vec::new();
        let mut edges = Vec::new();
        let mut verts = Vec::new();
        for (pos, idx) in meshes {
            let mut seen: HashSet<(u32, u32)> = HashSet::new();
            for t in idx.chunks_exact(3) {
                let (a, b, c) = (pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
                tris.push([a, b, c]);
                for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    if seen.insert((i.min(j), i.max(j))) {
                        edges.push([pos[i as usize], pos[j as usize]]);
                    }
                }
            }
            let used: HashSet<u32> = idx.iter().copied().collect();
            let mut used: Vec<u32> = used.into_iter().collect();
            used.sort_unstable();
            verts.extend(used.iter().map(|&i| pos[i as usize]));
        }
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for t in &tris {
            for p in t {
                lo = lo.min(*p);
                hi = hi.max(*p);
            }
        }
        let mut s = Solid { tris, edges, verts, lo, hi, bvh: Vec::new(), order: Vec::new() };
        s.build_tree();
        s
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    fn build_tree(&mut self) {
        let n = self.tris.len();
        self.order = (0..n as u32).collect();
        if n == 0 {
            return;
        }
        let cent: Vec<Vec3> = self.tris.iter().map(|t| (t[0] + t[1] + t[2]) / 3.0).collect();
        self.bvh.push(Node { lo: Vec3::ZERO, hi: Vec3::ZERO, first: 0, count: 0 });
        let mut stack = vec![(0usize, 0usize, n)];
        while let Some((ni, start, end)) = stack.pop() {
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let (mut clo, mut chi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for &ti in &self.order[start..end] {
                for p in &self.tris[ti as usize] {
                    lo = lo.min(*p);
                    hi = hi.max(*p);
                }
                clo = clo.min(cent[ti as usize]);
                chi = chi.max(cent[ti as usize]);
            }
            self.bvh[ni].lo = lo;
            self.bvh[ni].hi = hi;
            if end - start <= LEAF {
                self.bvh[ni].first = start as u32;
                self.bvh[ni].count = (end - start) as u32;
                continue;
            }
            let ext = chi - clo;
            let ax = if ext.x >= ext.y && ext.x >= ext.z { 0 } else if ext.y >= ext.z { 1 } else { 2 };
            let mid = (start + end) / 2;
            self.order[start..end].select_nth_unstable_by(mid - start, |a, b| {
                cent[*a as usize][ax].partial_cmp(&cent[*b as usize][ax]).unwrap_or(std::cmp::Ordering::Equal)
            });
            let left = self.bvh.len();
            self.bvh.push(Node { lo: Vec3::ZERO, hi: Vec3::ZERO, first: 0, count: 0 });
            self.bvh.push(Node { lo: Vec3::ZERO, hi: Vec3::ZERO, first: 0, count: 0 });
            self.bvh[ni].first = left as u32;
            self.bvh[ni].count = 0;
            stack.push((left, start, mid));
            stack.push((left + 1, mid, end));
        }
    }

    /// Smallest distance from segment `a`-`b` to the surface, if below `best` (else `best`).
    /// A segment that crosses a triangle is at distance 0.
    pub fn seg_dist(&self, a: Vec3, b: Vec3, mut best: f32) -> f32 {
        if self.bvh.is_empty() {
            return best;
        }
        let (slo, shi) = (a.min(b), a.max(b));
        let mut stack = vec![0usize];
        while let Some(ni) = stack.pop() {
            let n = &self.bvh[ni];
            if box_gap(slo, shi, n.lo, n.hi) >= best {
                continue;
            }
            if n.count == 0 {
                stack.push(n.first as usize);
                stack.push(n.first as usize + 1);
                continue;
            }
            for &ti in &self.order[n.first as usize..(n.first + n.count) as usize] {
                let d = seg_tri_dist(a, b, &self.tris[ti as usize]);
                if d < best {
                    best = d;
                    if best <= 0.0 {
                        return 0.0;
                    }
                }
            }
        }
        best
    }

    /// Distance from a point to the surface (not to the inside: see `contains`).
    pub fn point_dist(&self, p: Vec3, best: f32) -> f32 {
        self.seg_dist(p, p, best)
    }

    /// Is `p` inside the closed surface? (generalised winding number, robust to small holes)
    pub fn contains(&self, p: Vec3) -> bool {
        if p.cmplt(self.lo).any() || p.cmpgt(self.hi).any() {
            return false;
        }
        let mut w = 0.0f64;
        for t in &self.tris {
            let (a, b, c) = ((t[0] - p).as_dvec3(), (t[1] - p).as_dvec3(), (t[2] - p).as_dvec3());
            let (la, lb, lc) = (a.length(), b.length(), c.length());
            if la < 1e-12 || lb < 1e-12 || lc < 1e-12 {
                return true; // on a vertex: count as inside (touching)
            }
            let num = a.dot(b.cross(c));
            let den = la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb;
            w += 2.0 * num.atan2(den);
        }
        (w / (4.0 * std::f64::consts::PI)).abs() > 0.5
    }

    /// Distance from a point to the solid: 0 inside it.
    pub fn point_dist_solid(&self, p: Vec3, best: f32) -> f32 {
        let d = self.point_dist(p, best);
        if d > 0.0 && self.contains(p) { 0.0 } else { d }
    }

    /// The direction the solid is longest in (principal axis of its vertices) and its extent along it.
    pub fn long_axis(&self) -> (Vec3, f32, f32, Vec3) {
        let n = self.verts.len().max(1) as f32;
        let c = self.verts.iter().fold(Vec3::ZERO, |s, v| s + *v) / n;
        let mut m = [[0.0f32; 3]; 3];
        for v in &self.verts {
            let d = *v - c;
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] += d[i] * d[j];
                }
            }
        }
        // power iteration from the bounding box's longest side
        let ext = self.hi - self.lo;
        let mut v = if ext.x >= ext.y && ext.x >= ext.z { Vec3::X } else if ext.y >= ext.z { Vec3::Y } else { Vec3::Z };
        v += Vec3::new(1e-3, 2e-3, 3e-3);
        for _ in 0..64 {
            let w = Vec3::new(
                m[0][0] * v.x + m[0][1] * v.y + m[0][2] * v.z,
                m[1][0] * v.x + m[1][1] * v.y + m[1][2] * v.z,
                m[2][0] * v.x + m[2][1] * v.y + m[2][2] * v.z,
            );
            if w.length_squared() < 1e-20 {
                break;
            }
            v = w.normalize();
        }
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for p in &self.verts {
            let t = (*p - c).dot(v);
            lo = lo.min(t);
            hi = hi.max(t);
        }
        (v, lo, hi, c)
    }
}

/// Smallest distance between two solids, if below `limit` (else `limit`); touching or overlapping is 0.
/// Exact: every pair of triangles is covered by edge-against-triangle distances in both directions;
/// a solid entirely inside the other is found with a winding-number test.
pub fn solid_dist(a: &Solid, b: &Solid, limit: f32) -> f32 {
    if a.is_empty() || b.is_empty() {
        return limit;
    }
    let mut best = limit;
    if box_gap(a.lo, a.hi, b.lo, b.hi) >= best {
        return best;
    }
    for (x, y) in [(a, b), (b, a)] {
        for e in &x.edges {
            let (lo, hi) = (e[0].min(e[1]), e[0].max(e[1]));
            if box_gap(lo, hi, y.lo, y.hi) >= best {
                continue;
            }
            best = y.seg_dist(e[0], e[1], best);
            if best <= 0.0 {
                return 0.0;
            }
        }
    }
    // no surface within reach: one may still sit entirely inside the other
    for (x, y) in [(a, b), (b, a)] {
        if x.lo.cmpge(y.lo).all() && x.hi.cmple(y.hi).all() && !x.verts.is_empty() && y.contains(x.verts[0]) {
            return 0.0;
        }
    }
    best
}

/// Gap between two boxes (0 if they overlap): a lower bound of the distance between anything inside them.
pub fn box_gap(alo: Vec3, ahi: Vec3, blo: Vec3, bhi: Vec3) -> f32 {
    let d = (blo - ahi).max(alo - bhi).max(Vec3::ZERO);
    d.length()
}

/// Closest point on triangle abc to p (Ericson, Real-Time Collision Detection 5.1.5).
pub fn closest_on_tri(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let den = 1.0 / (va + vb + vc);
    let (v, w) = (vb * den, vc * den);
    a + ab * v + ac * w
}

/// Distance between segments p1-q1 and p2-q2 (Ericson 5.1.9).
pub fn seg_seg_dist(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> f32 {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    let eps = 1e-12;
    let (s, t);
    if a <= eps && e <= eps {
        return (p1 - p2).length();
    }
    if a <= eps {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= eps {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let den = a * e - b * b;
            let mut s0 = if den > eps { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
            let mut t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                t0 = 0.0;
                s0 = (-c / a).clamp(0.0, 1.0);
            } else if t0 > 1.0 {
                t0 = 1.0;
                s0 = ((b - c) / a).clamp(0.0, 1.0);
            }
            s = s0;
            t = t0;
        }
    }
    ((p1 + d1 * s) - (p2 + d2 * t)).length()
}

/// Does segment p-q cross triangle abc? (Möller-Trumbore, both sides, endpoints included)
pub fn seg_hits_tri(p: Vec3, q: Vec3, t: &[Vec3; 3]) -> bool {
    let d = q - p;
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let h = d.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-12 {
        return false; // parallel: the edge-to-edge distances cover the touching cases
    }
    let inv = 1.0 / det;
    let s = p - t[0];
    let u = inv * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let qv = s.cross(e1);
    let v = inv * d.dot(qv);
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let tt = inv * e2.dot(qv);
    (0.0..=1.0).contains(&tt)
}

/// Exact distance from segment p-q to triangle t (0 if they cross).
pub fn seg_tri_dist(p: Vec3, q: Vec3, t: &[Vec3; 3]) -> f32 {
    if p != q && seg_hits_tri(p, q, t) {
        return 0.0;
    }
    let mut d = (closest_on_tri(p, t[0], t[1], t[2]) - p).length();
    if p != q {
        d = d.min((closest_on_tri(q, t[0], t[1], t[2]) - q).length());
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            d = d.min(seg_seg_dist(p, q, a, b));
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prims;
    use glam::{Mat4, Quat};

    fn solid(m: &crate::mesh::Mesh, at: Mat4) -> Solid {
        let pos: Vec<Vec3> = m.pos.iter().map(|p| at.transform_point3(*p)).collect();
        Solid::new([(pos.as_slice(), m.idx.as_slice())])
    }

    fn cube(size: Vec3, at: Vec3) -> Solid {
        solid(&prims::rbox(size, 0.0, 1), Mat4::from_translation(at))
    }

    #[test]
    fn gaps_touches_overlaps_and_containment() {
        let a = cube(Vec3::ONE, Vec3::ZERO);
        // 16 mm gap along x
        let b = cube(Vec3::ONE, Vec3::new(1.016, 0.3, 0.2));
        assert!((solid_dist(&a, &b, 1.0) - 0.016).abs() < 1e-4, "{}", solid_dist(&a, &b, 1.0));
        // touching faces
        let c = cube(Vec3::ONE, Vec3::new(1.0, 0.5, 0.0));
        assert!(solid_dist(&a, &c, 1.0) < 1e-5);
        // overlapping
        let d = cube(Vec3::ONE, Vec3::new(0.4, 0.0, 0.0));
        assert_eq!(solid_dist(&a, &d, 1.0), 0.0);
        // a small box entirely inside: no surfaces near each other, still 0
        let e = cube(Vec3::splat(0.1), Vec3::ZERO);
        assert_eq!(solid_dist(&a, &e, 1.0), 0.0);
        // far apart: the limit comes back
        let f = cube(Vec3::ONE, Vec3::new(5.0, 0.0, 0.0));
        assert_eq!(solid_dist(&a, &f, 0.5), 0.5);
        assert!(a.contains(Vec3::new(0.2, 0.3, -0.4)) && !a.contains(Vec3::new(0.6, 0.0, 0.0)));
    }

    #[test]
    fn crossing_beams_without_vertices_near_each_other() {
        // two long thin beams in an X, 3 mm apart where they cross: only edge-to-edge distance sees it
        let beam = prims::rbox(Vec3::new(4.0, 0.1, 0.1), 0.0, 1);
        let a = solid(&beam, Mat4::from_rotation_translation(Quat::from_rotation_y(0.6), Vec3::ZERO));
        let b = solid(&beam, Mat4::from_rotation_translation(Quat::from_rotation_y(-0.6), Vec3::new(0.0, 0.103, 0.0)));
        let d = solid_dist(&a, &b, 1.0);
        assert!((d - 0.003).abs() < 2e-4, "{d}");
        let c = solid(&beam, Mat4::from_rotation_translation(Quat::from_rotation_y(-0.6), Vec3::new(0.0, 0.05, 0.0)));
        assert_eq!(solid_dist(&a, &c, 1.0), 0.0);
    }

    #[test]
    fn long_axis_of_a_tilted_strut() {
        let dir = Vec3::new(0.0, 0.643, 0.766).normalize();
        let m = prims::rbox(Vec3::new(0.12, 0.9, 0.12), 0.0, 1);
        let s = solid(&m, Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, dir), Vec3::new(1.0, 2.0, 3.0)));
        let (ax, lo, hi, c) = s.long_axis();
        assert!(ax.dot(dir).abs() > 0.999, "{ax}");
        assert!((hi - lo - 0.9).abs() < 0.02, "{}", hi - lo);
        assert!((c - Vec3::new(1.0, 2.0, 3.0)).length() < 1e-4);
    }

    #[test]
    fn segment_and_point_distances() {
        let t = [Vec3::ZERO, Vec3::X, Vec3::Z];
        assert!((seg_tri_dist(Vec3::new(0.2, 1.0, 0.2), Vec3::new(0.2, 0.5, 0.2), &t) - 0.5).abs() < 1e-6);
        assert_eq!(seg_tri_dist(Vec3::new(0.2, 1.0, 0.2), Vec3::new(0.2, -1.0, 0.2), &t), 0.0);
        assert!((seg_seg_dist(Vec3::new(0.0, 1.0, -1.0), Vec3::new(0.0, 1.0, 1.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0)) - 1.0).abs() < 1e-6);
        let a = cube(Vec3::ONE, Vec3::ZERO);
        assert!((a.point_dist(Vec3::new(0.0, 0.8, 0.0), 9.0) - 0.3).abs() < 1e-5);
        assert_eq!(a.point_dist_solid(Vec3::new(0.0, 0.2, 0.0), 9.0), 0.0);
    }
}
