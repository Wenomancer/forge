//! Procedural primitives: rounded box, lathe family (cylinder, cone, sphere, capsule, torus),
//! extrusion of 2D outlines with bevel, swept tubes and planes.

use crate::mesh::Mesh;
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

// ---------------------------------------------------------------- box

pub fn rbox(size: Vec3, bevel: f32, bseg: usize) -> Mesh {
    let h = size.abs() * 0.5;
    let r = bevel.max(0.0).min(h.min_element());
    let inner = h - Vec3::splat(r);
    let bseg = bseg.max(1);
    let rounded = r > 1e-7;
    let coords = |ia: f32| -> Vec<f32> {
        let mut v = Vec::new();
        if rounded {
            for k in (1..=bseg).rev() {
                let th = k as f32 / bseg as f32 * FRAC_PI_4;
                v.push(-ia - r * th.tan());
            }
        }
        v.push(-ia);
        if ia > 1e-7 {
            v.push(ia);
        }
        if rounded {
            for k in 1..=bseg {
                let th = k as f32 / bseg as f32 * FRAC_PI_4;
                v.push(ia + r * th.tan());
            }
        }
        v
    };
    // (outward normal, u dir, v dir) with u x v = normal
    let faces: [(Vec3, Vec3, Vec3); 6] = [
        (Vec3::X, -Vec3::Z, Vec3::Y),
        (-Vec3::X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, -Vec3::Z),
        (-Vec3::Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (-Vec3::Z, -Vec3::X, Vec3::Y),
    ];
    let mut m = Mesh::default();
    for (n, ud, vd) in faces {
        let pick = |d: Vec3, v: Vec3| (d.abs() * v).element_sum();
        let (hu, hv, hn) = (pick(ud, h), pick(vd, h), pick(n, h));
        let cu = coords(pick(ud, inner));
        let cv = coords(pick(vd, inner));
        let base = m.pos.len() as u32;
        for &v in &cv {
            for &u in &cu {
                let p = n * hn + ud * u + vd * v;
                let q = p.clamp(-inner, inner);
                let d = p - q;
                let (pos, nrm) = if rounded && d.length_squared() > 1e-18 {
                    let dn = d.normalize();
                    (q + dn * r, dn)
                } else {
                    (p, n)
                };
                m.vert(pos, nrm, Vec2::new(u + hu, v + hv));
            }
        }
        let w = cu.len() as u32;
        for j in 0..cv.len() as u32 - 1 {
            for i in 0..w - 1 {
                let a = base + j * w + i;
                m.quad(a, a + 1, a + 1 + w, a + w);
            }
        }
    }
    m
}

/// A box whose every edge is cut by one flat 45° chamfer, `c` wide along each face: 6 faces, 12 edge strips and
/// 8 corner triangles (44 triangles), each flat. UVs are planar in metres like `rbox`'s; a chamfer takes the
/// projection of the face it leans towards most.
pub fn cbox(size: Vec3, c: f32) -> Mesh {
    let h = size.abs() * 0.5;
    let c = c.max(0.0).min(h.min_element());
    if c <= 1e-7 {
        return rbox(size, 0.0, 1);
    }
    let i = h - Vec3::splat(c);
    let faces: [(Vec3, Vec3, Vec3); 6] = [
        (Vec3::X, -Vec3::Z, Vec3::Y),
        (-Vec3::X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, -Vec3::Z),
        (-Vec3::Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (-Vec3::Z, -Vec3::X, Vec3::Y),
    ];
    // corner (sx, sy, sz): its three points, each pushed out to one face
    let corner = |s: Vec3, axis: usize| -> Vec3 {
        let mut p = s * i;
        p[axis] = s[axis] * h[axis];
        p
    };
    let mut m = Mesh::default();
    let mut poly = |pts: &[Vec3], out: Vec3| {
        let mut n = Vec3::ZERO;
        for k in 0..pts.len() {
            n += pts[k].cross(pts[(k + 1) % pts.len()]);
        }
        if n.length() < 1e-12 {
            return; // a chamfer as wide as half a side leaves no face here
        }
        let mut pts = pts.to_vec();
        if n.dot(out) < 0.0 {
            pts.reverse();
        }
        let n = n.normalize() * n.dot(out).signum();
        let (_, ud, vd) = faces.iter().copied().max_by(|a, b| a.0.dot(n).total_cmp(&b.0.dot(n))).unwrap();
        let off = Vec2::new((ud.abs() * h).element_sum(), (vd.abs() * h).element_sum());
        let ids: Vec<u32> = pts.iter().map(|&p| m.vert(p, n, Vec2::new(ud.dot(p), vd.dot(p)) + off)).collect();
        for k in 1..ids.len() - 1 {
            let (a, b, d) = (pts[0], pts[k], pts[k + 1]);
            if (b - a).cross(d - a).length() > 1e-12 {
                m.tri(ids[0], ids[k], ids[k + 1]);
            }
        }
    };
    let signs = |a: f32, b: f32, c: f32| Vec3::new(a, b, c);
    // faces
    for (n, ud, vd) in faces {
        let axis = if n.x != 0.0 { 0 } else if n.y != 0.0 { 1 } else { 2 };
        let pts: Vec<Vec3> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|&(u, v)| {
                let s = n + ud * u + vd * v;
                corner(s, axis)
            })
            .collect();
        poly(&pts, n);
    }
    // edge strips: between the faces of axes a and b, along the third axis
    for (a, b, e) in [(0usize, 1usize, 2usize), (1, 2, 0), (0, 2, 1)] {
        for sa in [-1.0f32, 1.0] {
            for sb in [-1.0f32, 1.0] {
                let mut lo = Vec3::ZERO;
                lo[a] = sa;
                lo[b] = sb;
                let mut hi = lo;
                lo[e] = -1.0;
                hi[e] = 1.0;
                let out = {
                    let mut o = Vec3::ZERO;
                    o[a] = sa;
                    o[b] = sb;
                    o
                };
                poly(&[corner(lo, a), corner(hi, a), corner(hi, b), corner(lo, b)], out);
            }
        }
    }
    // corners
    for sx in [-1.0f32, 1.0] {
        for sy in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                let s = signs(sx, sy, sz);
                poly(&[corner(s, 0), corner(s, 1), corner(s, 2)], s);
            }
        }
    }
    m
}

// ---------------------------------------------------------------- 2D helpers

pub fn dedupe2(pts: &[Vec2], closed: bool) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(pts.len());
    for &p in pts {
        if out.last().map_or(true, |l: &Vec2| l.distance_squared(p) > 1e-14) {
            out.push(p);
        }
    }
    if closed && out.len() > 1 && out[0].distance_squared(*out.last().unwrap()) < 1e-14 {
        out.pop();
    }
    out
}

/// Signed area of the closed polygon (positive = counter-clockwise).
pub fn signed_area(p: &[Vec2]) -> f32 {
    let n = p.len();
    let mut a = 0.0;
    for i in 0..n {
        a += p[i].perp_dot(p[(i + 1) % n]);
    }
    a * 0.5
}

/// Replace corner `p` (between prev and next) with a circular arc of radius r.
fn round_corner(prev: Vec2, p: Vec2, next: Vec2, r: f32, segs: usize, out: &mut Vec<Vec2>) {
    let (d1, d2) = (prev - p, next - p);
    let (l1, l2) = (d1.length(), d2.length());
    if l1 < 1e-9 || l2 < 1e-9 || r <= 0.0 {
        out.push(p);
        return;
    }
    let (d1, d2) = (d1 / l1, d2 / l2);
    let ang = d1.dot(d2).clamp(-1.0, 1.0).acos();
    if ang > PI - 1e-3 || ang < 1e-3 {
        out.push(p);
        return;
    }
    let half = ang * 0.5;
    let mut t = r / half.tan();
    let tmax = 0.5 * l1.min(l2);
    let rr = if t > tmax {
        t = tmax;
        t * half.tan()
    } else {
        r
    };
    let t1 = p + d1 * t;
    let t2 = p + d2 * t;
    let c = p + (d1 + d2).normalize() * (rr / half.sin());
    let s = (t1 - c).to_angle();
    let mut delta = (t2 - c).to_angle() - s;
    while delta > PI {
        delta -= TAU;
    }
    while delta < -PI {
        delta += TAU;
    }
    for k in 0..=segs {
        let a = s + delta * k as f32 / segs as f32;
        out.push(c + Vec2::from_angle(a) * rr);
    }
}

/// Round the corners selected by `which` (open polyline: endpoints are never rounded).
pub fn round_corners(pts: &[Vec2], r: f32, segs: usize, which: impl Fn(usize) -> bool) -> Vec<Vec2> {
    let n = pts.len();
    let mut out = Vec::new();
    for i in 0..n {
        if i == 0 || i == n - 1 || !which(i) {
            out.push(pts[i]);
        } else {
            round_corner(pts[i - 1], pts[i], pts[i + 1], r, segs.max(1), &mut out);
        }
    }
    out
}

// ---------------------------------------------------------------- lathe family

/// Revolve a profile of (radius, y) points around the Y axis.
/// Corners sharper than `smooth_deg` get split normals.
pub fn lathe(profile: &[Vec2], seg: usize, closed: bool, smooth_deg: f32) -> Mesh {
    let seg = seg.max(3);
    let clamped: Vec<Vec2> = profile.iter().map(|p| Vec2::new(p.x.max(0.0), p.y)).collect();
    let mut pts = dedupe2(&clamped, closed);
    if pts.len() < 2 {
        return Mesh::default();
    }
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    let n = pts.len();
    let nseg = if closed { n } else { n - 1 };
    let seg_n: Vec<Vec2> = (0..nseg)
        .map(|i| {
            let t = pts[(i + 1) % n] - pts[i];
            Vec2::new(t.y, -t.x).normalize_or_zero()
        })
        .collect();
    // cumulative length for v
    let mut cum = vec![0.0f32; n + 1];
    for i in 0..nseg {
        cum[i + 1] = cum[i] + pts[(i + 1) % n].distance(pts[i]);
    }
    let total = cum[nseg].max(1e-9);
    let cos_thr = smooth_deg.to_radians().cos();

    struct Ring {
        p: Vec2,
        n: Vec2,
        v: f32,
    }
    let mut rings: Vec<Ring> = Vec::new();
    let mut ring_in = vec![usize::MAX; n];
    let mut ring_out = vec![usize::MAX; n];
    for i in 0..n {
        let nin = if closed || i > 0 { Some(seg_n[(i + nseg - 1) % nseg]) } else { None };
        let nout = if closed || i + 1 < n { Some(seg_n[i % nseg]) } else { None };
        let v = cum[i] / total;
        match (nin, nout) {
            (Some(a), Some(b)) => {
                let smooth = a.dot(b) >= cos_thr;
                if smooth && !(closed && i == 0) {
                    rings.push(Ring { p: pts[i], n: (a + b).normalize_or(a), v });
                    ring_in[i] = rings.len() - 1;
                    ring_out[i] = rings.len() - 1;
                } else {
                    let (na, nb) = if smooth { let s = (a + b).normalize_or(a); (s, s) } else { (a, b) };
                    let vin = if closed && i == 0 { 1.0 } else { v };
                    rings.push(Ring { p: pts[i], n: na, v: vin });
                    ring_in[i] = rings.len() - 1;
                    rings.push(Ring { p: pts[i], n: nb, v });
                    ring_out[i] = rings.len() - 1;
                }
            }
            (Some(a), None) => {
                rings.push(Ring { p: pts[i], n: a, v });
                ring_in[i] = rings.len() - 1;
            }
            (None, Some(b)) => {
                rings.push(Ring { p: pts[i], n: b, v });
                ring_out[i] = rings.len() - 1;
            }
            _ => {}
        }
    }
    let mut m = Mesh::default();
    let mut base = vec![0u32; rings.len()];
    for (ri, r) in rings.iter().enumerate() {
        base[ri] = m.pos.len() as u32;
        for j in 0..=seg {
            let phi = j as f32 / seg as f32 * TAU;
            let (s, c) = phi.sin_cos();
            m.vert(
                Vec3::new(r.p.x * c, r.p.y, -r.p.x * s),
                Vec3::new(r.n.x * c, r.n.y, -r.n.x * s).normalize_or_zero(),
                Vec2::new(j as f32 / seg as f32, r.v),
            );
        }
    }
    for i in 0..nseg {
        let (ar, br) = (ring_out[i], ring_in[(i + 1) % n]);
        let pa = rings[ar].p.x < 1e-6;
        let pb = rings[br].p.x < 1e-6;
        if pa && pb {
            continue;
        }
        for j in 0..seg as u32 {
            let (a0, b0) = (base[ar] + j, base[br] + j);
            let (a1, b1) = (a0 + 1, b0 + 1);
            if pa {
                m.tri(a0, b1, b0);
            } else if pb {
                m.tri(a0, a1, b0);
            } else {
                m.tri(a0, a1, b1);
                m.tri(a0, b1, b0);
            }
        }
    }
    m
}

pub fn cyl(r1: f32, r2: f32, h: f32, seg: usize, bevel: f32, bseg: usize) -> Mesh {
    let hh = h * 0.5;
    let mut prof = vec![Vec2::new(0.0, -hh), Vec2::new(r1, -hh)];
    if r2 > 1e-6 {
        prof.push(Vec2::new(r2, hh));
    }
    prof.push(Vec2::new(0.0, hh));
    let prof = dedupe2(&prof, false);
    let prof = if bevel > 0.0 {
        let pr = prof.clone();
        round_corners(&prof, bevel, bseg, |i| pr[i].x > 1e-6)
    } else {
        prof
    };
    lathe(&prof, seg, false, 40.0)
}

pub fn sphere(r: f32, seg: usize) -> Mesh {
    let rings = (seg / 2).max(3);
    let prof: Vec<Vec2> = (0..=rings)
        .map(|k| {
            let th = k as f32 / rings as f32 * PI;
            Vec2::new(r * th.sin(), -r * th.cos())
        })
        .collect();
    lathe(&prof, seg, false, 75.0)
}

/// Capsule along Y; `h` is the distance between the two sphere centres.
pub fn capsule(r: f32, h: f32, seg: usize) -> Mesh {
    let hl = h.max(0.0) * 0.5;
    let q = (seg / 4).max(2);
    let mut prof = Vec::new();
    for k in 0..=q {
        let th = k as f32 / q as f32 * FRAC_PI_2;
        prof.push(Vec2::new(r * th.sin(), -hl - r * th.cos()));
    }
    for k in 0..=q {
        let th = FRAC_PI_2 + k as f32 / q as f32 * FRAC_PI_2;
        prof.push(Vec2::new(r * th.sin(), hl - r * th.cos()));
    }
    lathe(&prof, seg, false, 75.0)
}

pub fn torus(major: f32, minor: f32, seg: usize, rseg: usize) -> Mesh {
    let rseg = rseg.max(3);
    let prof: Vec<Vec2> = (0..rseg)
        .map(|k| {
            let a = k as f32 / rseg as f32 * TAU;
            Vec2::new(major + minor * a.cos(), minor * a.sin())
        })
        .collect();
    lathe(&prof, seg, true, 75.0)
}

// ---------------------------------------------------------------- extrude

fn point_in_tri(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let e = 1e-12;
    (b - a).perp_dot(p - a) > e && (c - b).perp_dot(p - b) > e && (a - c).perp_dot(p - c) > e
}

/// Ear-clipping triangulation of a simple counter-clockwise polygon.
pub fn earclip(poly: &[Vec2]) -> Vec<[usize; 3]> {
    let n = poly.len();
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::new();
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n + 8 {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (poly[ia], poly[ib], poly[ic]);
            if (b - a).perp_dot(c - a) <= 1e-12 {
                continue;
            }
            if idx
                .iter()
                .any(|&j| j != ia && j != ib && j != ic && point_in_tri(poly[j], a, b, c))
            {
                continue;
            }
            out.push([ia, ib, ic]);
            idx.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            let m = idx.len();
            out.push([idx[m - 1], idx[0], idx[1]]);
            idx.remove(0);
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// Extrude a 2D outline (XY plane) along Z by `depth`, centred on z = 0, with rounded bevel.
pub fn extrude(shape: &[Vec2], depth: f32, bevel: f32, bseg: usize, smooth_deg: f32) -> Mesh {
    let mut poly = dedupe2(shape, true);
    if poly.len() < 3 {
        return Mesh::default();
    }
    if signed_area(&poly) < 0.0 {
        poly.reverse();
    }
    let n = poly.len();
    let hd = depth.abs() * 0.5;
    let b = bevel.max(0.0).min(hd);
    let en: Vec<Vec2> = (0..n)
        .map(|i| {
            let t = poly[(i + 1) % n] - poly[i];
            Vec2::new(t.y, -t.x).normalize_or_zero()
        })
        .collect();
    let miter: Vec<Vec2> = (0..n)
        .map(|i| {
            let (a, c) = (en[(i + n - 1) % n], en[i]);
            let d = 1.0 + a.dot(c);
            if d < 1e-3 {
                a
            } else {
                let m = (a + c) / d;
                if m.length() > 4.0 { m.normalize() * 4.0 } else { m }
            }
        })
        .collect();
    let inset = |i: usize, k: f32| poly[i] - miter[i] * k;

    // side profile: (inset k, z, outward component, z component of normal)
    let mut prof: Vec<(f32, f32, f32, f32)> = Vec::new();
    if b > 1e-6 {
        let bs = bseg.max(1);
        for s in 0..=bs {
            let al = s as f32 / bs as f32 * FRAC_PI_2;
            prof.push((b - b * al.sin(), -hd + b - b * al.cos(), al.sin(), -al.cos()));
        }
        for s in 0..=bs {
            let al = FRAC_PI_2 - s as f32 / bs as f32 * FRAC_PI_2;
            prof.push((b - b * al.sin(), hd - b + b * al.cos(), al.sin(), al.cos()));
        }
    } else {
        prof.push((0.0, -hd, 1.0, 0.0));
        prof.push((0.0, hd, 1.0, 0.0));
    }
    let mut pv = vec![0.0f32; prof.len()];
    for r in 1..prof.len() {
        pv[r] = pv[r - 1] + Vec2::new(prof[r].0 - prof[r - 1].0, prof[r].1 - prof[r - 1].1).length();
    }
    let mut ulen = vec![0.0f32; n + 1];
    for i in 0..n {
        ulen[i + 1] = ulen[i] + poly[(i + 1) % n].distance(poly[i]);
    }
    let cos_thr = smooth_deg.to_radians().cos();
    let mut cols: Vec<(usize, Vec2, f32)> = Vec::new();
    let mut col_in = vec![0usize; n];
    let mut col_out = vec![0usize; n];
    for i in 0..n {
        let (a, c) = (en[(i + n - 1) % n], en[i]);
        if a.dot(c) >= cos_thr && i != 0 {
            cols.push((i, (a + c).normalize_or(c), ulen[i]));
            col_in[i] = cols.len() - 1;
            col_out[i] = cols.len() - 1;
        } else {
            let (na, nc) = if a.dot(c) >= cos_thr { let s = (a + c).normalize_or(c); (s, s) } else { (a, c) };
            cols.push((i, na, if i == 0 { ulen[n] } else { ulen[i] }));
            col_in[i] = cols.len() - 1;
            cols.push((i, nc, ulen[i]));
            col_out[i] = cols.len() - 1;
        }
    }
    let mut m = Mesh::default();
    let nc = cols.len() as u32;
    for (r, &(k, z, o, nz)) in prof.iter().enumerate() {
        for &(vi, n2, u) in &cols {
            let p = inset(vi, k);
            let nrm = Vec3::new(n2.x * o, n2.y * o, nz).normalize_or_zero();
            m.vert(Vec3::new(p.x, p.y, z), nrm, Vec2::new(u, pv[r]));
        }
    }
    for e in 0..n {
        let (c0, c1) = (col_out[e] as u32, col_in[(e + 1) % n] as u32);
        for r in 0..prof.len() as u32 - 1 {
            let (r0, r1) = (r * nc, (r + 1) * nc);
            m.quad(r0 + c0, r0 + c1, r1 + c1, r1 + c0);
        }
    }
    // caps
    let cap: Vec<Vec2> = (0..n).map(|i| inset(i, b)).collect();
    let tris = earclip(&cap);
    for (z, nz) in [(hd, 1.0f32), (-hd, -1.0f32)] {
        let base = m.pos.len() as u32;
        for p in &cap {
            m.vert(Vec3::new(p.x, p.y, z), Vec3::new(0.0, 0.0, nz), *p);
        }
        for t in &tris {
            let (a, b, c) = (base + t[0] as u32, base + t[1] as u32, base + t[2] as u32);
            if nz > 0.0 { m.tri(a, b, c) } else { m.tri(a, c, b) }
        }
    }
    m.remove_degenerate();
    m
}

// ---------------------------------------------------------------- tube

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// Sweep a circle along a 3D path. `radii` has one radius per path point.
pub fn tube(path_in: &[Vec3], radii_in: &[f32], seg: usize, caps: bool, smooth: usize) -> Mesh {
    let seg = seg.max(3);
    let (mut path, mut radii) = (Vec::new(), Vec::new());
    let np = path_in.len();
    if np < 2 {
        return Mesh::default();
    }
    if smooth > 0 {
        let steps = smooth + 1;
        for i in 0..np - 1 {
            let p0 = path_in[i.saturating_sub(1)];
            let (p1, p2) = (path_in[i], path_in[i + 1]);
            let p3 = path_in[(i + 2).min(np - 1)];
            for s in 0..steps {
                let t = s as f32 / steps as f32;
                path.push(catmull(p0, p1, p2, p3, t));
                radii.push(radii_in[i] + (radii_in[i + 1] - radii_in[i]) * t);
            }
        }
        path.push(path_in[np - 1]);
        radii.push(radii_in[np - 1]);
    } else {
        path = path_in.to_vec();
        radii = radii_in.to_vec();
    }
    // dedupe
    let (mut p2, mut r2) = (Vec::new(), Vec::new());
    for (p, r) in path.iter().zip(radii.iter()) {
        if p2.last().map_or(true, |l: &Vec3| l.distance_squared(*p) > 1e-14) {
            p2.push(*p);
            r2.push(r.max(0.0));
        }
    }
    let (path, radii) = (p2, r2);
    let n = path.len();
    if n < 2 {
        return Mesh::default();
    }
    let tang: Vec<Vec3> = (0..n)
        .map(|i| {
            let a = path[i.saturating_sub(1)];
            let b = path[(i + 1).min(n - 1)];
            (b - a).normalize_or(Vec3::Y)
        })
        .collect();
    let mut nrm = Vec::with_capacity(n);
    let t0 = tang[0];
    let a = if t0.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
    nrm.push((a - t0 * t0.dot(a)).normalize());
    for i in 1..n {
        let q = Quat::from_rotation_arc(tang[i - 1], tang[i]);
        let v = q * nrm[i - 1];
        let v = (v - tang[i] * tang[i].dot(v)).normalize_or(nrm[i - 1]);
        nrm.push(v);
    }
    let mut vlen = vec![0.0f32; n];
    for i in 1..n {
        vlen[i] = vlen[i - 1] + path[i].distance(path[i - 1]);
    }
    let mut m = Mesh::default();
    for i in 0..n {
        let b = tang[i].cross(nrm[i]);
        for j in 0..=seg {
            let phi = j as f32 / seg as f32 * TAU;
            let d = nrm[i] * phi.cos() + b * phi.sin();
            m.vert(path[i] + d * radii[i], d, Vec2::new(j as f32 / seg as f32, vlen[i]));
        }
    }
    let w = (seg + 1) as u32;
    for i in 0..n as u32 - 1 {
        for j in 0..seg as u32 {
            let a = i * w + j;
            m.quad(a, a + 1, a + 1 + w, a + w);
        }
    }
    if caps {
        for (end, sign) in [(0usize, -1.0f32), (n - 1, 1.0f32)] {
            if radii[end] < 1e-6 {
                continue;
            }
            let nn = tang[end] * sign;
            let c = m.vert(path[end], nn, Vec2::new(0.5, 0.5));
            let base = m.pos.len() as u32;
            let b = tang[end].cross(nrm[end]);
            for j in 0..=seg {
                let phi = j as f32 / seg as f32 * TAU;
                let d = nrm[end] * phi.cos() + b * phi.sin();
                m.vert(path[end] + d * radii[end], nn, Vec2::new(0.5 + 0.5 * phi.cos(), 0.5 + 0.5 * phi.sin()));
            }
            for j in 0..seg as u32 {
                if sign < 0.0 {
                    m.tri(c, base + j + 1, base + j);
                } else {
                    m.tri(c, base + j, base + j + 1);
                }
            }
        }
    }
    m.remove_degenerate();
    m
}

// ---------------------------------------------------------------- plane

/// Flat grid on XZ at y = 0, facing +Y.
pub fn plane(w: f32, d: f32, div: usize) -> Mesh {
    let div = div.max(1);
    let mut m = Mesh::default();
    for j in 0..=div {
        for i in 0..=div {
            let u = i as f32 / div as f32;
            let v = j as f32 / div as f32;
            let x = -w * 0.5 + u * w;
            let z = d * 0.5 - v * d;
            m.vert(Vec3::new(x, 0.0, z), Vec3::Y, Vec2::new(u * w, v * d));
        }
    }
    let s = (div + 1) as u32;
    for j in 0..div as u32 {
        for i in 0..div as u32 {
            let a = j * s + i;
            m.quad(a, a + 1, a + 1 + s, a + s);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sum over triangles of the signed tetra volume: positive means outward-facing normals.
    fn volume(m: &Mesh) -> f32 {
        m.idx
            .chunks_exact(3)
            .map(|t| {
                let (a, b, c) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    #[test]
    fn box_volume_and_orientation() {
        let v = volume(&rbox(Vec3::new(1.0, 2.0, 3.0), 0.0, 1));
        assert!((v - 6.0).abs() < 1e-4, "{v}");
        let vb = volume(&rbox(Vec3::new(1.0, 1.0, 1.0), 0.1, 4));
        assert!(vb > 0.95 && vb < 1.0, "{vb}");
    }

    #[test]
    fn a_chamfered_box_is_closed_flat_and_44_triangles() {
        use std::collections::HashMap;
        for (size, c) in [(Vec3::new(1.0, 2.0, 3.0), 0.1f32), (Vec3::new(0.04, 1.0, 0.04), 0.02)] {
            let m = cbox(size, c);
            // closed: after welding equal positions every edge has exactly one partner running the other way
            let key = |p: Vec3| ((p.x * 1e5).round() as i64, (p.y * 1e5).round() as i64, (p.z * 1e5).round() as i64);
            let mut edges: HashMap<_, i32> = HashMap::new();
            for t in m.idx.chunks_exact(3) {
                for k in 0..3 {
                    let (a, b) = (key(m.pos[t[k] as usize]), key(m.pos[t[(k + 1) % 3] as usize]));
                    *edges.entry((a, b)).or_default() += 1;
                    *edges.entry((b, a)).or_default() -= 1;
                }
            }
            assert!(edges.values().all(|&n| n == 0), "open or doubled edges at {size}");
            // flat: each corner's normal is its triangle's normal
            for t in m.idx.chunks_exact(3) {
                let (a, b, d) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
                let n = (b - a).cross(d - a).normalize();
                assert!(t.iter().all(|&i| m.nrm[i as usize].dot(n) > 0.9999));
            }
        }
        let m = cbox(Vec3::new(1.0, 2.0, 3.0), 0.1);
        assert_eq!(m.tri_count(), 44);
        // the box less 12 edge prisms (c^2/2 per metre between the corners) and 8 corners (5/6 c^3 each)
        let exact = 6.0 - 0.005 * (4.0 * 0.8 + 4.0 * 1.8 + 4.0 * 2.8) - 8.0 * 5.0 / 6.0 * 0.001;
        assert!((volume(&m) - exact).abs() < 1e-4, "{} vs {exact}", volume(&m));
        assert_eq!(cbox(Vec3::ONE, 0.0).tri_count(), 12);
    }

    #[test]
    fn lathe_family_orientation() {
        let vc = volume(&cyl(1.0, 1.0, 1.0, 64, 0.0, 1));
        assert!((vc - PI).abs() < 0.02, "{vc}");
        let vs = volume(&sphere(1.0, 64));
        assert!((vs - 4.0 / 3.0 * PI).abs() < 0.05, "{vs}");
        let vt = volume(&torus(1.0, 0.25, 64, 32));
        let exact = 2.0 * PI * PI * 1.0 * 0.25 * 0.25;
        assert!((vt - exact).abs() < 0.02, "{vt} vs {exact}");
        assert!(volume(&cyl(0.5, 0.0, 1.0, 32, 0.0, 1)) > 0.0);
        assert!(volume(&capsule(0.2, 1.0, 32)) > 0.0);
    }

    #[test]
    fn extrude_and_tube_orientation() {
        let sq = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
        let v = volume(&extrude(&sq, 1.0, 0.0, 1, 30.0));
        assert!((v - 1.0).abs() < 1e-4, "{v}");
        let cw: Vec<Vec2> = sq.iter().rev().copied().collect();
        assert!(volume(&extrude(&cw, 1.0, 0.1, 3, 30.0)) > 0.0);
        let t = tube(&[Vec3::ZERO, Vec3::new(0.0, 0.0, 2.0)], &[0.5, 0.5], 64, true, 0);
        let vt = volume(&t);
        assert!((vt - PI * 0.25 * 2.0).abs() < 0.02, "{vt}");
    }
}
