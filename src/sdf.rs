//! Signed-distance sculpting: shapes combined with (smooth) add / subtract / intersect,
//! meshed with surface nets and refined by projecting vertices onto the surface.

use crate::mesh::Mesh;
use crate::scene::SdfDesc;
use anyhow::{Result, bail};
use glam::{Quat, Vec2, Vec3};
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Inter,
}

#[derive(Clone, Debug)]
enum Shape {
    Sphere(f32),
    Ellipsoid(Vec3),
    Box(Vec3, f32),
    Capsule(Vec3, Vec3, f32),
    RoundCone(Vec3, Vec3, f32, f32),
    Torus(f32, f32),
    Cyl(Vec3, Vec3, f32, f32),
}

#[derive(Clone, Debug)]
pub struct Part {
    shape: Shape,
    pos: Vec3,
    inv_rot: Quat,
    pub op: Op,
    pub k: f32,
    pub mat: Option<usize>,
    mirror: Option<usize>,
    pub bmin: Vec3,
    pub bmax: Vec3,
}

fn gsign(x: f32) -> f32 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn dot2(v: Vec3) -> f32 {
    v.dot(v)
}

impl Shape {
    fn dist(&self, p: Vec3) -> f32 {
        match *self {
            Shape::Sphere(r) => p.length() - r,
            Shape::Ellipsoid(r) => {
                let r = r.max(Vec3::splat(1e-5));
                let k0 = (p / r).length();
                let k1 = (p / (r * r)).length();
                if k1 < 1e-12 { -r.min_element() } else { k0 * (k0 - 1.0) / k1 }
            }
            Shape::Box(h, round) => {
                let q = p.abs() - h + Vec3::splat(round);
                q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - round
            }
            Shape::Capsule(a, b, r) => {
                let (pa, ba) = (p - a, b - a);
                let h = (pa.dot(ba) / ba.dot(ba).max(1e-12)).clamp(0.0, 1.0);
                (pa - ba * h).length() - r
            }
            Shape::RoundCone(a, b, r1, r2) => {
                let ba = b - a;
                let l2 = ba.dot(ba);
                if l2 < 1e-12 {
                    return (p - a).length() - r1.max(r2);
                }
                let rr = r1 - r2;
                let a2 = l2 - rr * rr;
                let il2 = 1.0 / l2;
                let pa = p - a;
                let y = pa.dot(ba);
                let z = y - l2;
                let x2 = dot2(pa * l2 - ba * y);
                let y2 = y * y * l2;
                let z2 = z * z * l2;
                let k = gsign(rr) * rr * rr * x2;
                if gsign(z) * a2 * z2 > k {
                    return (x2 + z2).sqrt() * il2 - r2;
                }
                if gsign(y) * a2 * y2 < k {
                    return (x2 + y2).sqrt() * il2 - r1;
                }
                ((x2 * a2 * il2).max(0.0).sqrt() + y * rr) * il2 - r1
            }
            Shape::Torus(major, minor) => {
                let q = Vec2::new(Vec2::new(p.x, p.z).length() - major, p.y);
                q.length() - minor
            }
            Shape::Cyl(a, b, r, round) => {
                let r = (r - round).max(1e-5);
                let ba = b - a;
                let pa = p - a;
                let baba = ba.dot(ba).max(1e-12);
                let paba = pa.dot(ba);
                let x = (pa * baba - ba * paba).length() - r * baba;
                let y = (paba - baba * 0.5).abs() - baba * 0.5;
                let x2 = x * x;
                let y2 = y * y * baba;
                let d = if x.max(y) < 0.0 {
                    -x2.min(y2)
                } else {
                    (if x > 0.0 { x2 } else { 0.0 }) + (if y > 0.0 { y2 } else { 0.0 })
                };
                gsign(d) * d.abs().sqrt() / baba - round
            }
        }
    }

    fn local_bounds(&self) -> (Vec3, Vec3) {
        match *self {
            Shape::Sphere(r) => (Vec3::splat(-r), Vec3::splat(r)),
            Shape::Ellipsoid(r) => (-r, r),
            Shape::Box(h, _) => (-h, h),
            Shape::Capsule(a, b, r) | Shape::Cyl(a, b, r, _) => (a.min(b) - Vec3::splat(r), a.max(b) + Vec3::splat(r)),
            Shape::RoundCone(a, b, r1, r2) => (
                (a - Vec3::splat(r1)).min(b - Vec3::splat(r2)),
                (a + Vec3::splat(r1)).max(b + Vec3::splat(r2)),
            ),
            Shape::Torus(ma, mi) => (Vec3::new(-ma - mi, -mi, -ma - mi), Vec3::new(ma + mi, mi, ma + mi)),
        }
    }
}

impl Part {
    #[inline]
    fn dist_one(&self, p: Vec3) -> f32 {
        self.shape.dist(self.inv_rot * (p - self.pos))
    }

    #[inline]
    pub fn dist(&self, p: Vec3) -> f32 {
        let d = self.dist_one(p);
        match self.mirror {
            Some(ax) => {
                let mut m = p;
                m[ax] = -m[ax];
                d.min(self.dist_one(m))
            }
            None => d,
        }
    }
}

#[inline]
fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

#[inline]
fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

pub struct Field {
    pub parts: Vec<Part>,
}

fn v3(a: [f32; 3]) -> Vec3 {
    Vec3::from_array(a)
}

pub fn euler_deg(r: [f32; 3]) -> Quat {
    Quat::from_rotation_z(r[2].to_radians()) * Quat::from_rotation_y(r[1].to_radians()) * Quat::from_rotation_x(r[0].to_radians())
}

impl Field {
    pub fn from_desc(descs: &[SdfDesc]) -> Result<Field> {
        let mut parts = Vec::new();
        for (i, d) in descs.iter().enumerate() {
            let shape = match d.shape.as_str() {
                "sphere" => Shape::Sphere(d.r),
                "ellipsoid" => Shape::Ellipsoid(v3(d.size)),
                "box" => Shape::Box(v3(d.size) * 0.5, d.round.min(v3(d.size).min_element() * 0.5)),
                "capsule" => Shape::Capsule(v3(d.a), v3(d.b), d.r),
                "cone" => Shape::RoundCone(v3(d.a), v3(d.b), d.r, d.r2),
                "torus" => Shape::Torus(d.r, d.r2),
                "cyl" => Shape::Cyl(v3(d.a), v3(d.b), d.r, d.round),
                other => bail!("sculpt part #{}: unknown shape '{}'", i + 1, other),
            };
            let op = match d.op.as_str() {
                "add" => Op::Add,
                "sub" => Op::Sub,
                "inter" => Op::Inter,
                other => bail!("sculpt part #{}: unknown op '{}' (add|sub|inter)", i + 1, other),
            };
            let mirror = match d.mirror.as_deref() {
                None => None,
                Some("x") => Some(0),
                Some("y") => Some(1),
                Some("z") => Some(2),
                Some(o) => bail!("sculpt part #{}: mirror must be x, y or z (got '{}')", i + 1, o),
            };
            let rot = euler_deg(d.rot);
            let pos = v3(d.pos);
            let (lmin, lmax) = shape.local_bounds();
            let (mut bmin, mut bmax) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for c in 0..8 {
                let corner = Vec3::new(
                    if c & 1 == 0 { lmin.x } else { lmax.x },
                    if c & 2 == 0 { lmin.y } else { lmax.y },
                    if c & 4 == 0 { lmin.z } else { lmax.z },
                );
                let w = rot * corner + pos;
                bmin = bmin.min(w);
                bmax = bmax.max(w);
            }
            if let Some(ax) = mirror {
                let (mut mn, mut mx) = (bmin, bmax);
                mn[ax] = -bmax[ax];
                mx[ax] = -bmin[ax];
                bmin = bmin.min(mn);
                bmax = bmax.max(mx);
            }
            parts.push(Part {
                shape,
                pos,
                inv_rot: rot.inverse(),
                op,
                k: d.blend.max(0.0),
                mat: d.mat.map(|m| m as usize),
                mirror,
                bmin,
                bmax,
            });
        }
        if !parts.iter().any(|p| p.op == Op::Add) {
            bail!("sculpt needs at least one part with op = 'add'");
        }
        Ok(Field { parts })
    }

    #[inline]
    pub fn eval(&self, p: Vec3) -> f32 {
        let mut d = 1e9f32;
        for part in &self.parts {
            let di = part.dist(p);
            d = match part.op {
                Op::Add => smin(d, di, part.k),
                Op::Sub => smax(d, -di, part.k),
                Op::Inter => smax(d, di, part.k),
            };
        }
        d
    }

    pub fn grad(&self, p: Vec3, h: f32) -> Vec3 {
        let dx = self.eval(p + Vec3::X * h) - self.eval(p - Vec3::X * h);
        let dy = self.eval(p + Vec3::Y * h) - self.eval(p - Vec3::Y * h);
        let dz = self.eval(p + Vec3::Z * h) - self.eval(p - Vec3::Z * h);
        Vec3::new(dx, dy, dz) / (2.0 * h)
    }

    /// Material at a surface point: a carving part with its own material paints its cut surface;
    /// otherwise the additive part that is most "inside" at p (smallest signed distance) wins.
    /// `None` means the sculpt's own material.
    pub fn mat_at(&self, p: Vec3, tol: f32) -> Option<usize> {
        for part in self.parts.iter().rev() {
            if part.op != Op::Add {
                if let Some(m) = part.mat {
                    if part.dist(p).abs() < tol {
                        return Some(m);
                    }
                }
            }
        }
        let mut best: Option<(f32, Option<usize>)> = None;
        for part in &self.parts {
            if part.op == Op::Add {
                let d = part.dist(p);
                if best.map_or(true, |(s, _)| d < s) {
                    best = Some((d, part.mat));
                }
            }
        }
        best.and_then(|b| b.1)
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut bmin = Vec3::splat(f32::MAX);
        let mut bmax = Vec3::splat(f32::MIN);
        let mut kmax = 0.0f32;
        for p in &self.parts {
            kmax = kmax.max(p.k);
            if p.op == Op::Add {
                bmin = bmin.min(p.bmin);
                bmax = bmax.max(p.bmax);
            }
        }
        (bmin - Vec3::splat(kmax), bmax + Vec3::splat(kmax))
    }
}

#[allow(dead_code)]
pub struct SculptInfo {
    pub voxel: f32,
    pub dims: [usize; 3],
    pub note: Option<String>,
}

const MAX_SAMPLES: usize = 24_000_000;

/// Mesh the field. Returns (mesh, per-triangle material) plus info.
pub fn mesh_field(field: &Field, voxel: f32, refine: usize, target_tris: usize) -> Result<(Mesh, Vec<Option<usize>>, SculptInfo)> {
    if !(voxel > 0.0) {
        bail!("sculpt: voxel must be > 0");
    }
    let (lo, hi) = field.bounds();
    let mut vox = voxel;
    let mut note = None;
    let dims_for = |v: f32| {
        let pad = 2.0 * v;
        let ext = (hi - lo) + Vec3::splat(2.0 * pad);
        let n = (ext / v).ceil() + Vec3::ONE;
        [n.x as usize + 1, n.y as usize + 1, n.z as usize + 1]
    };
    let mut dims = dims_for(vox);
    let total = dims[0] * dims[1] * dims[2];
    if total > MAX_SAMPLES {
        vox *= (total as f32 / MAX_SAMPLES as f32).cbrt() * 1.02;
        dims = dims_for(vox);
        note = Some(format!("voxel {voxel} too fine for this size; used {vox:.4}"));
    }
    let [nx, ny, nz] = dims;
    let origin = lo - Vec3::splat(2.0 * vox);
    let gp = |i: usize, j: usize, k: usize| origin + Vec3::new(i as f32, j as f32, k as f32) * vox;
    let vals: Vec<f32> = (0..nx * ny * nz)
        .into_par_iter()
        .map(|idx| {
            let i = idx % nx;
            let j = (idx / nx) % ny;
            let k = idx / (nx * ny);
            field.eval(gp(i, j, k))
        })
        .collect();
    let vi = |i: usize, j: usize, k: usize| i + j * nx + k * nx * ny;
    let (cx, cy, cz) = (nx - 1, ny - 1, nz - 1);
    let ci = |i: usize, j: usize, k: usize| i + j * cx + k * cx * cy;

    // one vertex per surface cell
    const EDGES: [(usize, usize); 12] = [
        (0, 1), (2, 3), (4, 5), (6, 7), // x edges
        (0, 2), (1, 3), (4, 6), (5, 7), // y edges
        (0, 4), (1, 5), (2, 6), (3, 7), // z edges
    ];
    let cell_verts: Vec<Option<Vec3>> = (0..cx * cy * cz)
        .into_par_iter()
        .map(|c| {
            let i = c % cx;
            let j = (c / cx) % cy;
            let k = c / (cx * cy);
            let mut v = [0.0f32; 8];
            let mut inside = 0;
            for corner in 0..8 {
                let (di, dj, dk) = (corner & 1, (corner >> 1) & 1, (corner >> 2) & 1);
                v[corner] = vals[vi(i + di, j + dj, k + dk)];
                if v[corner] < 0.0 {
                    inside += 1;
                }
            }
            if inside == 0 || inside == 8 {
                return None;
            }
            let mut sum = Vec3::ZERO;
            let mut cnt = 0.0;
            for (a, b) in EDGES {
                if (v[a] < 0.0) != (v[b] < 0.0) {
                    let t = v[a] / (v[a] - v[b]);
                    let pa = Vec3::new((a & 1) as f32, ((a >> 1) & 1) as f32, ((a >> 2) & 1) as f32);
                    let pb = Vec3::new((b & 1) as f32, ((b >> 1) & 1) as f32, ((b >> 2) & 1) as f32);
                    sum += pa + (pb - pa) * t;
                    cnt += 1.0;
                }
            }
            Some(gp(i, j, k) + sum / cnt * vox)
        })
        .collect();
    let mut cell_index = vec![u32::MAX; cell_verts.len()];
    let mut pos = Vec::new();
    for (c, v) in cell_verts.iter().enumerate() {
        if let Some(p) = v {
            cell_index[c] = pos.len() as u32;
            pos.push(*p);
        }
    }
    // quads across sign-changing grid edges
    let mut quads: Vec<[u32; 4]> = Vec::new();
    let mut emit = |c: [u32; 4], inside_low: bool| {
        if c.iter().any(|&x| x == u32::MAX) {
            return;
        }
        if inside_low { quads.push(c) } else { quads.push([c[3], c[2], c[1], c[0]]) }
    };
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                let v0 = vals[vi(i, j, k)];
                // x edge
                if i + 1 < nx && j >= 1 && k >= 1 && j < cy && k < cz {
                    let v1 = vals[vi(i + 1, j, k)];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        emit(
                            [cell_index[ci(i, j - 1, k - 1)], cell_index[ci(i, j, k - 1)], cell_index[ci(i, j, k)], cell_index[ci(i, j - 1, k)]],
                            v0 < 0.0,
                        );
                    }
                }
                // y edge
                if j + 1 < ny && i >= 1 && k >= 1 && i < cx && k < cz {
                    let v1 = vals[vi(i, j + 1, k)];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        emit(
                            [cell_index[ci(i - 1, j, k - 1)], cell_index[ci(i - 1, j, k)], cell_index[ci(i, j, k)], cell_index[ci(i, j, k - 1)]],
                            v0 < 0.0,
                        );
                    }
                }
                // z edge
                if k + 1 < nz && i >= 1 && j >= 1 && i < cx && j < cy {
                    let v1 = vals[vi(i, j, k + 1)];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        emit(
                            [cell_index[ci(i - 1, j - 1, k)], cell_index[ci(i, j - 1, k)], cell_index[ci(i, j, k)], cell_index[ci(i - 1, j, k)]],
                            v0 < 0.0,
                        );
                    }
                }
            }
        }
    }
    // refine: project onto the surface
    let h = vox * 0.5;
    let project = |pos: &mut Vec<Vec3>, steps: usize, limit: f32| {
        pos.par_iter_mut().for_each(|p| {
            let start = *p;
            for _ in 0..steps {
                let d = field.eval(*p);
                let g = field.grad(*p, h);
                let gl2 = g.length_squared();
                if gl2 < 1e-12 {
                    break;
                }
                *p -= g * (d / gl2);
            }
            if p.distance(start) > limit || !p.is_finite() {
                *p = start;
            }
        });
    };
    project(&mut pos, refine, vox * 1.5);
    let mut m = Mesh { pos, nrm: Vec::new(), uv: Vec::new(), idx: Vec::with_capacity(quads.len() * 6) };
    for q in quads {
        let [a, b, c, d] = q;
        let (pa, pb, pc, pd) = (m.pos[a as usize], m.pos[b as usize], m.pos[c as usize], m.pos[d as usize]);
        if pa.distance_squared(pc) <= pb.distance_squared(pd) {
            m.tri(a, b, c);
            m.tri(a, c, d);
        } else {
            m.tri(a, b, d);
            m.tri(b, c, d);
        }
    }
    m.weld(vox * 0.02);
    let mut mats: Vec<Option<usize>> = m.pos.par_iter().map(|p| field.mat_at(*p, vox)).collect();
    if target_tris > 0 && m.tri_count() > target_tris {
        let debug = std::env::var("FORGE_DEBUG").is_ok();
        if debug {
            eprintln!("pre-decimate: {}", crate::decimate::edge_stats(&m.idx));
        }
        let (p2, i2, kept) = crate::decimate::decimate(&m.pos, &m.idx, Some(&mats), target_tris);
        if debug {
            eprintln!("post-decimate: {}", crate::decimate::edge_stats(&i2));
        }
        // collapses never cross materials, so each kept vertex keeps its original material
        mats = kept.iter().map(|&k| mats[k as usize]).collect();
        m.pos = p2;
        m.idx = i2;
        project(&mut m.pos, 2, vox * 4.0);
    }
    let tmats = split_material_boundaries(&mut m, &mats, |p| {
        let mut p = p;
        for _ in 0..2 {
            let d = field.eval(p);
            let g = field.grad(p, h);
            let gl2 = g.length_squared();
            if gl2 < 1e-12 {
                break;
            }
            p -= g * (d / gl2);
        }
        p
    });
    m.nrm = m.pos.par_iter().map(|p| field.grad(*p, h).normalize_or(Vec3::Y)).collect();
    Ok((m, tmats, SculptInfo { voxel: vox, dims, note }))
}

/// Triangles whose corners have different materials are cut at edge midpoints so colour
/// boundaries follow half-edges instead of whole triangles. Returns one material per triangle.
fn split_material_boundaries(m: &mut Mesh, vmat: &[Option<usize>], project: impl Fn(Vec3) -> Vec3) -> Vec<Option<usize>> {
    use std::collections::HashMap;
    let mut mids: HashMap<(u32, u32), u32> = HashMap::new();
    let mut idx = Vec::with_capacity(m.idx.len());
    let mut tm = Vec::with_capacity(m.idx.len() / 3);
    let old = std::mem::take(&mut m.idx);
    let mut mid = |a: u32, b: u32, m: &mut Mesh| -> u32 {
        *mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
            let p = project((m.pos[a as usize] + m.pos[b as usize]) * 0.5);
            m.pos.push(p);
            (m.pos.len() - 1) as u32
        })
    };
    for t in old.chunks_exact(3) {
        let (a, b, c) = (t[0], t[1], t[2]);
        let (ma, mb, mc) = (vmat[a as usize], vmat[b as usize], vmat[c as usize]);
        if ma == mb && mb == mc {
            idx.extend_from_slice(&[a, b, c]);
            tm.push(ma);
            continue;
        }
        if ma != mb && mb != mc && ma != mc {
            // three materials: split every edge so neighbours stay crack-free
            let (mab, mbc, mca) = (mid(a, b, m), mid(b, c, m), mid(c, a, m));
            idx.extend_from_slice(&[a, mab, mca, mab, b, mbc, mca, mbc, c, mab, mbc, mca]);
            tm.extend_from_slice(&[ma, mb, mc, ma]);
            continue;
        }
        // rotate so the odd corner comes first, keeping the winding
        let (o, p, q) = if mb == mc { (a, b, c) } else if ma == mc { (b, c, a) } else { (c, a, b) };
        let m1 = mid(o, p, m);
        let m2 = mid(o, q, m);
        let (mo, mp) = (vmat[o as usize], vmat[p as usize]);
        idx.extend_from_slice(&[o, m1, m2]);
        tm.push(mo);
        idx.extend_from_slice(&[m1, p, q]);
        tm.push(mp);
        idx.extend_from_slice(&[m1, q, m2]);
        tm.push(mp);
    }
    m.idx = idx;
    tm
}

/// Split a mesh with per-triangle materials into one mesh per material.
pub fn split_by_material(m: &Mesh, tmat: &[Option<usize>], default: usize) -> Vec<(Mesh, usize)> {
    use std::collections::HashMap;
    let mut out: Vec<(Mesh, usize)> = Vec::new();
    let mut slot: HashMap<usize, usize> = HashMap::new();
    let mut remap: Vec<HashMap<u32, u32>> = Vec::new();
    for (ti, t) in m.idx.chunks_exact(3).enumerate() {
        let mat = tmat[ti].unwrap_or(default);
        let s = *slot.entry(mat).or_insert_with(|| {
            out.push((Mesh::default(), mat));
            remap.push(HashMap::new());
            out.len() - 1
        });
        let mut tri = [0u32; 3];
        for (k, &i) in t.iter().enumerate() {
            let (mesh, map) = (&mut out[s].0, &mut remap[s]);
            tri[k] = *map.entry(i).or_insert_with(|| {
                mesh.pos.push(m.pos[i as usize]);
                mesh.nrm.push(m.nrm[i as usize]);
                (mesh.pos.len() - 1) as u32
            });
        }
        out[s].0.tri(tri[0], tri[1], tri[2]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desc(shape: &str) -> SdfDesc {
        SdfDesc {
            shape: shape.into(),
            pos: [0.0; 3],
            rot: [0.0; 3],
            r: 0.5,
            r2: 0.2,
            size: [1.0, 1.0, 1.0],
            a: [0.0, -0.5, 0.0],
            b: [0.0, 0.5, 0.0],
            round: 0.0,
            op: "add".into(),
            blend: 0.0,
            mat: None,
            mirror: None,
        }
    }

    #[test]
    fn sphere_mesh_is_closed_and_outward() {
        let f = Field::from_desc(&[desc("sphere")]).unwrap();
        let (m, _, _) = mesh_field(&f, 0.02, 3, 0).unwrap();
        let vol: f32 = m
            .idx
            .chunks_exact(3)
            .map(|t| {
                let (a, b, c) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
                a.dot(b.cross(c)) / 6.0
            })
            .sum();
        let exact = 4.0 / 3.0 * std::f32::consts::PI * 0.125;
        assert!((vol - exact).abs() / exact < 0.02, "{vol} vs {exact}");
    }

    #[test]
    fn distances_are_sane() {
        for s in ["sphere", "ellipsoid", "box", "capsule", "cone", "torus", "cyl"] {
            let f = Field::from_desc(&[desc(s)]).unwrap();
            assert!(f.eval(Vec3::new(5.0, 5.0, 5.0)) > 1.0, "{s}");
        }
        let f = Field::from_desc(&[desc("box")]).unwrap();
        assert!((f.eval(Vec3::new(1.0, 0.0, 0.0)) - 0.5).abs() < 1e-5);
    }
}
