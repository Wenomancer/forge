//! Quadric error metric edge-collapse decimation (Garland & Heckbert) for closed, welded meshes.
//! Keeps the mesh manifold (link condition), rejects collapses that flip faces and never merges
//! vertices of different materials.

use glam::{DMat3, DVec3, Vec3};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(n: DVec3, d: f64, w: f64) -> Quadric {
        let (a, b, c) = (n.x, n.y, n.z);
        Quadric([
            a * a * w, a * b * w, a * c * w, a * d * w,
            b * b * w, b * c * w, b * d * w,
            c * c * w, c * d * w,
            d * d * w,
        ])
    }
    fn add(&self, o: &Quadric) -> Quadric {
        let mut r = *self;
        for i in 0..10 {
            r.0[i] += o.0[i];
        }
        r
    }
    fn eval(&self, v: DVec3) -> f64 {
        let q = &self.0;
        let (x, y, z) = (v.x, v.y, v.z);
        q[0] * x * x + 2.0 * q[1] * x * y + 2.0 * q[2] * x * z + 2.0 * q[3] * x
            + q[4] * y * y + 2.0 * q[5] * y * z + 2.0 * q[6] * y
            + q[7] * z * z + 2.0 * q[8] * z
            + q[9]
    }
    fn optimal(&self) -> Option<DVec3> {
        let q = &self.0;
        let m = DMat3::from_cols(
            DVec3::new(q[0], q[1], q[2]),
            DVec3::new(q[1], q[4], q[5]),
            DVec3::new(q[2], q[5], q[7]),
        );
        let det = m.determinant();
        if det.abs() < 1e-15 {
            return None;
        }
        let v = m.inverse() * -DVec3::new(q[3], q[6], q[8]);
        v.is_finite().then_some(v)
    }
}

struct Cand {
    cost: f64,
    a: u32,
    b: u32,
    va: u32,
    vb: u32,
    target: DVec3,
}
impl PartialEq for Cand {
    fn eq(&self, o: &Self) -> bool {
        self.cost == o.cost
    }
}
impl Eq for Cand {}
impl PartialOrd for Cand {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Cand {
    fn cmp(&self, o: &Self) -> Ordering {
        // min-heap on cost
        o.cost.total_cmp(&self.cost)
    }
}

struct State<'a> {
    pos: Vec<DVec3>,
    faces: Vec<[u32; 3]>,
    fdead: Vec<bool>,
    vfaces: Vec<Vec<u32>>,
    vdead: Vec<bool>,
    ver: Vec<u32>,
    quad: Vec<Quadric>,
    mats: Option<&'a [Option<usize>]>,
}

impl State<'_> {
    fn neighbors(&self, v: u32) -> Vec<u32> {
        let mut n = Vec::with_capacity(8);
        for &f in &self.vfaces[v as usize] {
            if self.fdead[f as usize] {
                continue;
            }
            for &x in &self.faces[f as usize] {
                if x != v && !n.contains(&x) {
                    n.push(x);
                }
            }
        }
        n
    }

    fn candidate(&self, a: u32, b: u32) -> Option<Cand> {
        if let Some(m) = self.mats {
            if m[a as usize] != m[b as usize] {
                return None;
            }
        }
        let q = self.quad[a as usize].add(&self.quad[b as usize]);
        let (pa, pb) = (self.pos[a as usize], self.pos[b as usize]);
        let mid = (pa + pb) * 0.5;
        let elen = pa.distance(pb);
        let mut best = (q.eval(mid), mid);
        for p in [pa, pb] {
            let c = q.eval(p);
            if c < best.0 {
                best = (c, p);
            }
        }
        if let Some(o) = q.optimal() {
            if o.distance(mid) < elen * 1.5 {
                let c = q.eval(o);
                if c < best.0 {
                    best = (c, o);
                }
            }
        }
        Some(Cand {
            cost: best.0.max(0.0),
            a,
            b,
            va: self.ver[a as usize],
            vb: self.ver[b as usize],
            target: best.1,
        })
    }

    fn valid(&self, a: u32, b: u32, t: DVec3) -> bool {
        // shared faces and link condition
        let mut opp = Vec::new();
        for &f in &self.vfaces[a as usize] {
            if self.fdead[f as usize] {
                continue;
            }
            let fv = self.faces[f as usize];
            if fv.contains(&b) {
                opp.push(fv.iter().copied().find(|&x| x != a && x != b).unwrap());
            }
        }
        if opp.len() != 2 {
            return false;
        }
        let na = self.neighbors(a);
        let nb = self.neighbors(b);
        let common = na.iter().filter(|x| nb.contains(x)).count();
        if common != 2 {
            return false;
        }
        // flip / sliver check
        for (v, other) in [(a, b), (b, a)] {
            for &f in &self.vfaces[v as usize] {
                if self.fdead[f as usize] {
                    continue;
                }
                let fv = self.faces[f as usize];
                if fv.contains(&other) {
                    continue;
                }
                let p: Vec<DVec3> = fv.iter().map(|&x| self.pos[x as usize]).collect();
                let n0 = (p[1] - p[0]).cross(p[2] - p[0]);
                let q: Vec<DVec3> = fv.iter().map(|&x| if x == v { t } else { self.pos[x as usize] }).collect();
                let n1 = (q[1] - q[0]).cross(q[2] - q[0]);
                let l1 = n1.length();
                if l1 < 1e-14 || n0.length() < 1e-18 {
                    return false;
                }
                if n0.normalize().dot(n1 / l1) < 0.25 {
                    return false;
                }
            }
        }
        true
    }
}

/// Decimate to roughly `target_tris` triangles. Returns (positions, indices, kept original vertex ids).
pub fn decimate(pos: &[Vec3], idx: &[u32], mats: Option<&[Option<usize>]>, target_tris: usize) -> (Vec<Vec3>, Vec<u32>, Vec<u32>) {
    let nv = pos.len();
    let faces: Vec<[u32; 3]> = idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    let mut st = State {
        pos: pos.iter().map(|p| p.as_dvec3()).collect(),
        fdead: vec![false; faces.len()],
        vfaces: vec![Vec::new(); nv],
        vdead: vec![false; nv],
        ver: vec![0; nv],
        quad: vec![Quadric::default(); nv],
        faces,
        mats,
    };
    for (fi, f) in st.faces.iter().enumerate() {
        let p: Vec<DVec3> = f.iter().map(|&x| st.pos[x as usize]).collect();
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let area = n.length() * 0.5;
        if area < 1e-18 {
            continue;
        }
        let nn = n.normalize();
        let q = Quadric::plane(nn, -nn.dot(p[0]), area);
        for &x in f {
            st.quad[x as usize] = st.quad[x as usize].add(&q);
            st.vfaces[x as usize].push(fi as u32);
        }
    }
    let mut heap = BinaryHeap::new();
    for f in &st.faces {
        for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
            if a < b {
                if let Some(c) = st.candidate(a, b) {
                    heap.push(c);
                }
            }
        }
    }
    let mut alive = st.faces.len();
    while alive > target_tris {
        let Some(c) = heap.pop() else { break };
        let (a, b) = (c.a as usize, c.b as usize);
        if st.vdead[a] || st.vdead[b] || st.ver[a] != c.va || st.ver[b] != c.vb {
            continue;
        }
        if !st.valid(c.a, c.b, c.target) {
            continue;
        }
        // collapse b into a
        st.pos[a] = c.target;
        st.quad[a] = st.quad[a].add(&st.quad[b]);
        let bf = std::mem::take(&mut st.vfaces[b]);
        for f in bf {
            if st.fdead[f as usize] {
                continue;
            }
            let fv = &mut st.faces[f as usize];
            if fv.contains(&c.a) {
                st.fdead[f as usize] = true;
                alive -= 1;
            } else {
                for x in fv.iter_mut() {
                    if *x == c.b {
                        *x = c.a;
                    }
                }
                st.vfaces[a].push(f);
            }
        }
        st.vdead[b] = true;
        st.ver[a] += 1;
        let fd = &st.fdead;
        st.vfaces[a].retain(|&f| !fd[f as usize]);
        for n in st.neighbors(c.a) {
            if let Some(nc) = st.candidate(c.a, n) {
                heap.push(nc);
            }
        }
    }
    // compact
    let mut remap = vec![u32::MAX; nv];
    let mut out_pos = Vec::new();
    let mut kept = Vec::new();
    let mut out_idx = Vec::with_capacity(alive * 3);
    for (fi, f) in st.faces.iter().enumerate() {
        if st.fdead[fi] {
            continue;
        }
        for &x in f {
            if remap[x as usize] == u32::MAX {
                remap[x as usize] = out_pos.len() as u32;
                out_pos.push(st.pos[x as usize].as_vec3());
                kept.push(x);
            }
            out_idx.push(remap[x as usize]);
        }
    }
    (out_pos, out_idx, kept)
}

pub fn edge_stats(idx: &[u32]) -> String {
    let mut edges = std::collections::HashMap::new();
    let mut degen = 0;
    for t in idx.chunks_exact(3) {
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] { degen += 1; }
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *edges.entry((a.min(b), a.max(b))).or_insert(0u32) += 1;
        }
    }
    let open = edges.values().filter(|&&c| c == 1).count();
    let nm = edges.values().filter(|&&c| c > 2).count();
    let mut faces = std::collections::HashSet::new();
    let mut dup = 0;
    for t in idx.chunks_exact(3) { let mut k = [t[0], t[1], t[2]]; k.sort(); if !faces.insert(k) { dup += 1; } }
    format!("tris {} open {} nonmanifold {} degenerate {} duplicate {}", idx.len() / 3, open, nm, degen, dup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prims;

    #[test]
    fn sphere_decimates_and_stays_closed() {
        let mut m = prims::sphere(1.0, 96);
        // weld the seam so the mesh is closed
        let mut map = std::collections::HashMap::new();
        let mut pos = Vec::new();
        let mut remap = Vec::new();
        for p in &m.pos {
            let k = ((p.x * 1e5) as i64, (p.y * 1e5) as i64, (p.z * 1e5) as i64);
            let id = *map.entry(k).or_insert_with(|| {
                pos.push(*p);
                pos.len() as u32 - 1
            });
            remap.push(id);
        }
        m.idx = m.idx.iter().map(|&i| remap[i as usize]).collect();
        m.pos = pos;
        m.remove_degenerate();
        let (p, i, _) = decimate(&m.pos, &m.idx, None, 800);
        assert!(i.len() / 3 <= 900, "{}", i.len() / 3);
        let vol: f32 = i
            .chunks_exact(3)
            .map(|t| p[t[0] as usize].dot(p[t[1] as usize].cross(p[t[2] as usize])) / 6.0)
            .sum();
        assert!((vol - 4.18879).abs() < 0.15, "{vol}");
        let mut edges = std::collections::HashMap::new();
        for t in i.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        assert!(edges.values().all(|&c| c == 2), "mesh not closed/manifold after decimation");
    }
}
