//! Triangle mesh container and basic operations.

use glam::{Mat3, Mat4, Vec2, Vec3};

#[derive(Clone, Default, Debug)]
pub struct Mesh {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    /// Either empty (no UVs) or the same length as `pos`.
    pub uv: Vec<Vec2>,
    /// Vertex colours (linear RGB, multiplied with the material colour): empty or the length of `pos`.
    pub col: Vec<Vec3>,
    pub idx: Vec<u32>,
}

impl Mesh {
    pub fn vert(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        self.pos.push(p);
        self.nrm.push(n);
        self.uv.push(uv);
        (self.pos.len() - 1) as u32
    }

    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend_from_slice(&[a, b, c]);
    }

    /// Quad a-b-c-d, counter-clockwise seen from the front.
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    pub fn tri_count(&self) -> usize {
        self.idx.len() / 3
    }

    pub fn has_uv(&self) -> bool {
        !self.uv.is_empty() && self.uv.len() == self.pos.len()
    }

    pub fn has_col(&self) -> bool {
        !self.col.is_empty() && self.col.len() == self.pos.len()
    }

    pub fn translate(&mut self, d: Vec3) {
        for p in &mut self.pos {
            *p += d;
        }
    }

    pub fn transform(&mut self, m: &Mat4) {
        let m3 = Mat3::from_mat4(*m);
        let det = m3.determinant();
        let nm = if det.abs() > 1e-12 { m3.inverse().transpose() } else { m3 };
        for p in &mut self.pos {
            *p = m.transform_point3(*p);
        }
        for n in &mut self.nrm {
            *n = (nm * *n).normalize_or_zero();
        }
        if det < 0.0 {
            self.flip_winding();
        }
    }

    pub fn flip_winding(&mut self) {
        for t in self.idx.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut it = self.idx.iter().map(|&i| self.pos[i as usize]);
        let first = it.next()?;
        let (mut lo, mut hi) = (first, first);
        for p in it {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        Some((lo, hi))
    }

    #[allow(dead_code)]
    pub fn append(&mut self, o: &Mesh) {
        let base = self.pos.len() as u32;
        let self_uv = self.has_uv() || self.pos.is_empty();
        let o_uv = o.has_uv();
        if self_uv && !o_uv && !self.pos.is_empty() {
            // keep uv array consistent
            self.uv.extend(std::iter::repeat(Vec2::ZERO).take(o.pos.len()));
        } else if self_uv && o_uv {
            self.uv.extend_from_slice(&o.uv);
        } else if !self_uv && o_uv {
            // self had no uvs: drop uvs entirely
            self.uv.clear();
        } else if self.pos.is_empty() && !o_uv {
            self.uv.clear();
        }
        if self.has_col() && o.has_col() {
            self.col.extend_from_slice(&o.col);
        } else {
            self.col.clear();
        }
        self.pos.extend_from_slice(&o.pos);
        self.nrm.extend_from_slice(&o.nrm);
        self.idx.extend(o.idx.iter().map(|i| i + base));
        if !self.uv.is_empty() && self.uv.len() != self.pos.len() {
            self.uv.clear();
        }
    }

    /// Drop triangles with (near) zero area.
    pub fn remove_degenerate(&mut self) {
        let pos = &self.pos;
        let mut out = Vec::with_capacity(self.idx.len());
        for t in self.idx.chunks_exact(3) {
            let (a, b, c) = (pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
            if (b - a).cross(c - a).length_squared() > 1e-18 {
                out.extend_from_slice(t);
            }
        }
        self.idx = out;
    }

    /// Merge vertices closer than `eps` (grid-quantised), drop triangles that become degenerate
    /// (repeated indices) and unreferenced vertices. Keeps the mesh watertight, unlike area-based removal.
    pub fn weld(&mut self, eps: f32) {
        use std::collections::HashMap;
        let inv = 1.0 / eps.max(1e-9);
        let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
        let mut remap = vec![0u32; self.pos.len()];
        for (i, p) in self.pos.iter().enumerate() {
            let k = ((p.x * inv).round() as i64, (p.y * inv).round() as i64, (p.z * inv).round() as i64);
            remap[i] = *map.entry(k).or_insert(i as u32);
        }
        let mut idx = Vec::with_capacity(self.idx.len());
        for t in self.idx.chunks_exact(3) {
            let (a, b, c) = (remap[t[0] as usize], remap[t[1] as usize], remap[t[2] as usize]);
            if a != b && b != c && a != c {
                idx.extend_from_slice(&[a, b, c]);
            }
        }
        // compact
        let mut newi = vec![u32::MAX; self.pos.len()];
        let (mut pos, mut nrm, mut uv, mut col) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (hn, hu, hc) = (self.nrm.len() == self.pos.len(), self.has_uv(), self.has_col());
        for i in idx.iter_mut() {
            let o = *i as usize;
            if newi[o] == u32::MAX {
                newi[o] = pos.len() as u32;
                pos.push(self.pos[o]);
                if hn {
                    nrm.push(self.nrm[o]);
                }
                if hu {
                    uv.push(self.uv[o]);
                }
                if hc {
                    col.push(self.col[o]);
                }
            }
            *i = newi[o];
        }
        self.pos = pos;
        self.nrm = nrm;
        self.uv = uv;
        self.col = col;
        self.idx = idx;
    }

    /// Unweld every triangle and give it a flat face normal (low-poly look).
    pub fn flatten(&mut self) {
        let mut m = Mesh::default();
        let has_uv = self.has_uv();
        for t in self.idx.chunks_exact(3) {
            let (ia, ib, ic) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let (a, b, c) = (self.pos[ia], self.pos[ib], self.pos[ic]);
            let n = (b - a).cross(c - a).normalize_or_zero();
            let uv = |i: usize| if has_uv { self.uv[i] } else { Vec2::ZERO };
            let va = m.vert(a, n, uv(ia));
            let vb = m.vert(b, n, uv(ib));
            let vc = m.vert(c, n, uv(ic));
            m.tri(va, vb, vc);
            if self.has_col() {
                m.col.extend([self.col[ia], self.col[ib], self.col[ic]]);
            }
        }
        if !has_uv {
            m.uv.clear();
        }
        *self = m;
    }
}
