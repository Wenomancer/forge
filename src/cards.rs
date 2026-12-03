//! Cards: textured ribbons along polylines (hair locks, fur tufts, leaves). Each card turns about its own
//! length to face `face` as well as it can; u runs across it (0..1), v along it from the root (0) to the tip (1).

use crate::mesh::Mesh;
use crate::scene::CardDesc;
use anyhow::{Result, bail};
use glam::{Vec2, Vec3};

/// Append one card to `m`; `anchor` gets the card's root for every new vertex (cards are skinned like the
/// surface under their root, so a whole lock moves with the bone that carries its root).
pub fn ribbon(m: &mut Mesh, anchor: &mut Vec<Vec3>, c: &CardDesc, path: &str) -> Result<()> {
    let p: Vec<Vec3> = c.pts.iter().map(|q| Vec3::from_array(*q)).collect();
    if p.len() < 2 {
        bail!("{path}: a card needs at least 2 points");
    }
    if c.w[0] < 0.0 || c.w[1] < 0.0 {
        bail!("{path}: card widths must be >= 0");
    }
    let mut s = vec![0f32; p.len()];
    for i in 1..p.len() {
        s[i] = s[i - 1] + (p[i] - p[i - 1]).length();
    }
    let total = s[p.len() - 1];
    if total <= 1e-6 {
        bail!("{path}: a card's points must not all coincide");
    }
    let face = Vec3::from_array(c.face).normalize_or(Vec3::Y);
    let shade = c.shade.clamp(0.0, 1.0);
    let tint = Vec3::from_array(c.tint.unwrap_or([1.0; 3])).max(Vec3::ZERO);
    let shade_n = c.nrm.map(|n| Vec3::from_array(n).normalize_or(face));
    let base = m.pos.len() as u32;
    let n = p.len();
    for i in 0..n {
        let t = (p[(i + 1).min(n - 1)] - p[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let mut side = t.cross(face);
        if side.length_squared() < 1e-8 {
            side = t.any_orthonormal_vector();
        }
        let side = side.normalize();
        let mut nrm = side.cross(t).normalize_or(face);
        if nrm.dot(face) < 0.0 {
            nrm = -nrm;
        }
        let v = s[i] / total;
        let hw = 0.5 * (c.w[0] + (c.w[1] - c.w[0]) * v);
        let col = tint * (shade + (1.0 - shade) * v.sqrt());
        for (k, sign) in [(0.0f32, -1.0f32), (1.0, 1.0)] {
            m.pos.push(p[i] + side * (hw * sign));
            m.nrm.push(shade_n.unwrap_or(nrm));
            m.uv.push(Vec2::new(k, v));
            m.col.push(col);
            anchor.push(p[0]);
        }
    }
    for i in 0..n as u32 - 1 {
        let (l0, r0, l1, r1) = (base + 2 * i, base + 2 * i + 1, base + 2 * i + 2, base + 2 * i + 3);
        // counter-clockwise seen from the side the normal points to
        m.quad(l0, r0, r1, l1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ribbon_faces_its_face_and_tapers() {
        let c = CardDesc { pts: vec![[0.0, 1.0, 0.0], [0.0, 0.5, 0.0], [0.0, 0.0, 0.0]], w: [0.2, 0.0], face: [0.0, 0.0, 1.0], mat: None, shade: 0.5, tint: None, nrm: None };
        let mut m = Mesh::default();
        let mut a = Vec::new();
        ribbon(&mut m, &mut a, &c, "t").unwrap();
        assert_eq!(m.pos.len(), 6);
        assert_eq!(m.tri_count(), 4);
        assert!(m.nrm.iter().all(|n| n.z > 0.99));
        assert!((m.pos[0] - m.pos[1]).length() > 0.19 && (m.pos[4] - m.pos[5]).length() < 1e-5);
        assert_eq!(m.uv[5], Vec2::new(1.0, 1.0));
        assert!(a.iter().all(|p| *p == Vec3::new(0.0, 1.0, 0.0)));
        // winding agrees with the normal
        let (p0, p1, p2) = (m.pos[m.idx[0] as usize], m.pos[m.idx[1] as usize], m.pos[m.idx[2] as usize]);
        assert!((p1 - p0).cross(p2 - p0).dot(Vec3::Z) > 0.0);
        assert!(m.col[0].x < m.col[4].x);
    }
}
