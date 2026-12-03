//! Fur: short textured cards grown over a sculpt's surface. Roots are spread evenly by area over the chosen
//! materials; each card leans along a comb direction (laid flat on the surface by `lift` 0, standing out at 1),
//! bends towards the comb at its tip and stands like a fin across the surface (turned by a random twist), so it
//! shows edge-on (and fades out) where the surface faces the viewer and face-on along the outline, where real
//! fur shows. A card takes the colour of the surface under its root (paints and baked occlusion included).

use crate::mesh::Mesh;
use crate::scene::{CardDesc, FurDesc};
use anyhow::{Result, bail};
use glam::Vec3;

/// splitmix64: a small seeded generator, so the same scene grows the same fur
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The cards for `f` over `mesh` (per triangle material `tmat`, `default` where None). `surf_col(m)` is the
/// colour of material m (used where the mesh has no vertex colours); `card_col` the fur material's colour
/// (each card's tint divides it out, so the card shows the surface colour times its texture).
#[allow(clippy::too_many_arguments)]
pub fn grow(
    mesh: &Mesh,
    tmat: &[Option<usize>],
    default: usize,
    surf_col: &dyn Fn(usize) -> Vec3,
    on: &[usize],
    f: &FurDesc,
    card_mat: usize,
    card_col: Vec3,
    count: usize,
    path: &str,
) -> Result<Vec<CardDesc>> {
    if !(f.len[0] > 0.0 && f.len[1] >= f.len[0]) {
        bail!("{path}: fur.len must be {{ shortest, longest }} with 0 < shortest <= longest");
    }
    if f.w[0] < 0.0 || f.w[1] < 0.0 {
        bail!("{path}: fur.w must be >= 0");
    }
    if !(0.0..=1.0).contains(&f.lift) {
        bail!("{path}: fur.lift must be 0..1 (0 lies on the surface, 1 stands straight out)");
    }
    let tris = mesh.idx.len() / 3;
    let mut cdf = Vec::with_capacity(tris);
    let mut total = 0.0f32;
    for t in 0..tris {
        let m = tmat.get(t).copied().flatten().unwrap_or(default);
        let ok = on.is_empty() || on.contains(&m);
        if ok {
            let [a, b, c] = [0, 1, 2].map(|k| mesh.pos[mesh.idx[3 * t + k] as usize]);
            total += 0.5 * (b - a).cross(c - a).length();
        }
        cdf.push(total);
    }
    if total <= 0.0 {
        bail!("{path}: fur.on names no material this sculpt's surface uses");
    }
    // no fur below the surface's lowest point (it would stand in the ground under the feet)
    let floor = mesh.pos.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let comb = Vec3::from_array(f.comb);
    let mut rng = Rng(f.seed as u64 ^ 0x5EED);
    let hc = mesh.has_col();
    let inv = Vec3::ONE / card_col.max(Vec3::splat(1e-3));
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let x = rng.next() * total;
        let t = cdf.partition_point(|&c| c < x).min(tris - 1);
        let ids = [0, 1, 2].map(|k| mesh.idx[3 * t + k] as usize);
        // uniform point in the triangle
        let (r1, r2) = (rng.next().sqrt(), rng.next());
        let w = [1.0 - r1, r1 * (1.0 - r2), r1 * r2];
        let p = ids.iter().zip(w).fold(Vec3::ZERO, |s, (&i, k)| s + mesh.pos[i] * k);
        let mut n = ids.iter().zip(w).fold(Vec3::ZERO, |s, (&i, k)| s + mesh.nrm[i] * k);
        if n.length_squared() < 1e-12 {
            let [a, b, c] = ids.map(|i| mesh.pos[i]);
            n = (b - a).cross(c - a);
        }
        let n = n.normalize_or(Vec3::Y);
        let col = if hc {
            ids.iter().zip(w).fold(Vec3::ZERO, |s, (&i, k)| s + mesh.col[i] * k)
        } else {
            surf_col(tmat.get(t).copied().flatten().unwrap_or(default))
        };
        // the comb laid into the surface's tangent plane
        let mut ct = comb - n * comb.dot(n);
        if ct.length_squared() < 1e-6 {
            ct = n.any_orthonormal_vector();
        }
        let ct = ct.normalize();
        let lift = (f.lift + (rng.next() - 0.5) * 0.3).clamp(0.0, 1.0);
        let d = (ct * (1.0 - lift) + n * lift).normalize_or(n);
        let len = f.len[0] + (f.len[1] - f.len[0]) * rng.next();
        let root = p - n * (0.15 * len);
        let mid = root + d * (0.5 * len);
        let tip = mid + (d * 0.5 + ct).normalize_or(d) * (0.5 * len);
        let side = n.cross(d).normalize_or(n.any_orthonormal_vector());
        let a = (rng.next() - 0.5) * 2.0 * f.twist;
        let face = (side * a.cos() + n * a.sin()).normalize_or(side);
        if mid.y.min(tip.y) < floor {
            continue;
        }
        let tint = (col * inv).clamp(Vec3::ZERO, Vec3::splat(4.0));
        out.push(CardDesc {
            pts: vec![root.to_array(), mid.to_array(), tip.to_array()],
            w: f.w,
            face: face.to_array(),
            mat: Some(card_mat as f32),
            shade: f.shade,
            tint: Some(tint.to_array()),
            nrm: Some(n.to_array()),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad() -> Mesh {
        // a 1 x 1 square in the xz plane facing +y
        let mut m = Mesh::default();
        for p in [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]] {
            m.pos.push(Vec3::from_array(p));
            m.nrm.push(Vec3::Y);
        }
        m.idx = vec![0, 2, 1, 0, 3, 2];
        // the rest of the body reaches lower (the square is not the floor)
        m.pos.push(Vec3::new(0.5, -1.0, 0.5));
        m.nrm.push(Vec3::Y);
        m
    }

    #[test]
    fn fur_grows_on_the_chosen_material_along_the_comb() {
        let m = quad();
        let f = FurDesc { mat: 1.0, count: 200.0, len: [0.02, 0.04], w: [0.01, 0.004], comb: [0.0, 0.0, -1.0], lift: 0.3, twist: 0.5,
                          on: vec![], seed: 3.0, shade: 0.6 };
        let tm = vec![Some(0), Some(2)];
        let cards = grow(&m, &tm, 0, &|_| Vec3::new(0.5, 0.4, 0.3), &[2], &f, 1, Vec3::splat(0.5), 200, "t").unwrap();
        assert_eq!(cards.len(), 200);
        for c in &cards {
            let r = Vec3::from_array(c.pts[0]);
            let tip = Vec3::from_array(c.pts[2]);
            // only on the second triangle (x <= z side) and leaning towards -z, out of the surface
            assert!(r.x <= r.z + 1e-4, "{r}");
            assert!(tip.z < r.z && tip.y > r.y);
            let len = (Vec3::from_array(c.pts[1]) - r).length() + (tip - Vec3::from_array(c.pts[1])).length();
            assert!((0.019..=0.041).contains(&len), "{len}");
            // takes the surface colour: tint x card colour = surface colour
            let t = Vec3::from_array(c.tint.unwrap());
            assert!((t * 0.5 - Vec3::new(0.5, 0.4, 0.3)).length() < 1e-5);
        }
        // the same seed grows the same fur
        let again = grow(&m, &tm, 0, &|_| Vec3::ONE, &[2], &f, 1, Vec3::splat(0.5), 200, "t").unwrap();
        assert_eq!(cards[17].pts, again[17].pts);
        assert!(grow(&m, &tm, 0, &|_| Vec3::ONE, &[5], &f, 1, Vec3::ONE, 10, "t").is_err());
        // a sole facing the ground: no fur hangs below the lowest point
        let mut sole = quad();
        sole.pos.pop();
        sole.nrm.pop();
        sole.nrm.iter_mut().for_each(|n| *n = -Vec3::Y);
        let down = grow(&sole, &tm, 0, &|_| Vec3::ONE, &[], &f, 1, Vec3::ONE, 100, "t").unwrap();
        assert!(down.len() < 100);
        assert!(down.iter().all(|c| c.pts[1][1] >= 0.0 && c.pts[2][1] >= 0.0));
    }
}
