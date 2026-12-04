//! Numeric checks the AI can read: size, triangle counts, ground contact, open edges,
//! inverted parts, disconnected pieces, parts that float and declared relations (crate::semantic).

use crate::build::Built;
use glam::Vec3;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize)]
pub struct PartReport {
    pub path: String,
    pub kind: &'static str,
    pub tris: usize,
    pub size: [f32; 3],
    pub center: [f32; 3],
}

/// One requirement the scene states (`constraints{}` / an IR's `constraints`), checked on the built asset.
#[derive(Serialize)]
pub struct ConstraintResult {
    pub name: &'static str,
    /// a hard one that fails stops `forge build`
    pub hard: bool,
    pub ok: bool,
    pub detail: String,
}

#[derive(Serialize)]
pub struct Report {
    pub name: String,
    pub size_m: [f32; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub tris: usize,
    /// of `tris`: triangles in cards (open ribbons: hair, leaves), not part of the closed-surface checks
    #[serde(skip_serializing_if = "is_zero")]
    pub card_tris: usize,
    pub verts: usize,
    pub parts: usize,
    pub materials: Vec<String>,
    pub ground: String,
    /// "all N parts reach the ground" or how many float: from exact surface contacts, not bounding boxes
    pub support: String,
    /// relations the scene declares (rel.contact / rel.supports / rel.connects), checked on the geometry
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub relations: Vec<crate::semantic::RelResult>,
    /// the scene's stated requirements (triangle budget, UVs, ...) and whether the asset meets them
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<ConstraintResult>,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
    /// "all parts" or the parts without texture coordinates
    pub uv: String,
    pub part_list: Vec<PartReport>,
}

fn r3(v: Vec3) -> [f32; 3] {
    let r = |x: f32| (x * 1000.0).round() / 1000.0;
    [r(v.x), r(v.y), r(v.z)]
}

struct Dsu(Vec<u32>);
impl Dsu {
    fn find(&mut self, mut x: u32) -> u32 {
        while self.0[x as usize] != x {
            self.0[x as usize] = self.0[self.0[x as usize] as usize];
            x = self.0[x as usize];
        }
        x
    }
    fn union(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a as usize] = b;
        }
    }
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

pub fn check(b: &Built) -> Report {
    let mut warnings = Vec::new();
    let mut part_list = Vec::new();
    let (mut tris, mut verts) = (0usize, 0usize);
    // topology is checked on closed surfaces; cards (open ribbons) are counted apart
    let world = b.world_surfaces();
    let card_tris: usize = b.parts.iter().flat_map(|p| &p.subs).filter(|s| s.card).map(|s| s.mesh.tri_count()).sum();
    // per-part aggregation in world space
    let mut per_part: HashMap<usize, Vec<&crate::mesh::Mesh>> = HashMap::new();
    for (m, _, pi) in &world {
        per_part.entry(*pi).or_default().push(m);
    }
    for (pi, p) in b.parts.iter().enumerate() {
        let meshes = per_part.get(&pi).cloned().unwrap_or_default();
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let mut ptris = 0;
        // weld by position for topology checks: points within 10 µm are one vertex, also when they fall on
        // both sides of a grid line (a rotated seam's copies differ in the last bits)
        let mut weld: HashMap<(i64, i64, i64), Vec<(Vec3, u32)>> = HashMap::new();
        let mut nverts = 0u32;
        let mut tri_ids: Vec<[u32; 3]> = Vec::new();
        let mut vol = 0.0f64;
        for m in &meshes {
            verts += m.pos.len();
            ptris += m.tri_count();
            if let Some((a, c)) = m.bounds() {
                lo = lo.min(a);
                hi = hi.max(c);
            }
            for t in m.idx.chunks_exact(3) {
                let mut ids = [0u32; 3];
                for k in 0..3 {
                    let q = m.pos[t[k] as usize];
                    let key = ((q.x * 1e5).round() as i64, (q.y * 1e5).round() as i64, (q.z * 1e5).round() as i64);
                    let mut found = None;
                    'near: for dx in -1..=1 {
                        for dy in -1..=1 {
                            for dz in -1..=1 {
                                if let Some(list) = weld.get(&(key.0 + dx, key.1 + dy, key.2 + dz)) {
                                    if let Some(&(_, id)) = list.iter().find(|(p, _)| p.distance(q) <= 1e-5) {
                                        found = Some(id);
                                        break 'near;
                                    }
                                }
                            }
                        }
                    }
                    ids[k] = found.unwrap_or_else(|| {
                        weld.entry(key).or_default().push((q, nverts));
                        nverts += 1;
                        nverts - 1
                    });
                }
                let (a, bb, c) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
                vol += (a.dot(bb.cross(c)) / 6.0) as f64;
                tri_ids.push(ids);
            }
        }
        tris += ptris;
        if ptris == 0 {
            warnings.push(format!("'{}' ({}) produced no triangles", p.path, p.kind));
            continue;
        }
        part_list.push(PartReport { path: p.path.clone(), kind: p.kind, tris: ptris, size: r3(hi - lo), center: r3((lo + hi) * 0.5) });
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        for t in &tri_ids {
            for (a, c) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if a != c {
                    *edges.entry((a.min(c), a.max(c))).or_insert(0) += 1;
                }
            }
        }
        let open = edges.values().filter(|&&c| c == 1).count();
        let nonman = edges.values().filter(|&&c| c > 2).count();
        let expect_closed = !matches!(p.kind, "plane" | "tube");
        if expect_closed && open > 0 {
            warnings.push(format!("'{}' has {open} open edges (holes)", p.path));
        }
        if nonman > 0 {
            warnings.push(format!("'{}' has {nonman} non-manifold edges", p.path));
        }
        if expect_closed && open == 0 && vol < 0.0 {
            warnings.push(format!("'{}' is inside-out (negative volume)", p.path));
        }
        if p.kind == "sculpt" {
            let mut d = Dsu((0..nverts).collect());
            for t in &tri_ids {
                d.union(t[0], t[1]);
                d.union(t[1], t[2]);
            }
            let mut sizes: HashMap<u32, usize> = HashMap::new();
            for t in &tri_ids {
                *sizes.entry(d.find(t[0])).or_insert(0) += 1;
            }
            if sizes.len() > 1 {
                let largest = *sizes.values().max().unwrap();
                warnings.push(format!(
                    "sculpt '{}' has {} disconnected pieces (largest has {:.0}% of triangles); blend parts or move them to touch",
                    p.path,
                    sizes.len(),
                    100.0 * largest as f32 / tri_ids.len() as f32
                ));
            }
        }
    }
    // parts that float and declared relations, from exact surface distances (crate::semantic)
    let sem = crate::semantic::analyze(b, &world);
    warnings.extend(sem.warnings);
    let (lo, hi) = b.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO));
    let size = hi - lo;
    let ground = if lo.y.abs() <= 0.002 {
        "on ground (min y = 0)".to_string()
    } else if lo.y > 0.0 {
        format!("floating: lowest point is {:.3} m above y=0", lo.y)
    } else {
        format!("below ground: lowest point is {:.3} m under y=0", -lo.y)
    };
    let mut materials: Vec<String> = Vec::new();
    for p in &b.parts {
        for s in &p.subs {
            let n = b.mats[s.mat].name.clone();
            if !materials.contains(&n) {
                materials.push(n);
            }
        }
    }
    if part_list.len() > 60 {
        part_list.truncate(60);
    }
    for ci in 0..b.clips.len() {
        let m = crate::motion::check_clip(b, ci);
        for w in m.warnings {
            warnings.push(format!("clip '{}': {w}", m.clip));
        }
    }
    let no_uv: Vec<&str> = b
        .parts
        .iter()
        .filter(|p| p.subs.iter().any(|s| !s.mesh.idx.is_empty() && !s.mesh.has_uv()))
        .map(|p| p.path.as_str())
        .collect();
    let uv = if no_uv.is_empty() {
        "all parts".to_string()
    } else {
        format!("missing on {}: {}", no_uv.len(), no_uv.iter().take(8).cloned().collect::<Vec<_>>().join(", "))
    };
    let constraints = b.constraints.as_ref().map(|c| requirements(c, tris + card_tris, &no_uv)).unwrap_or_default();
    for c in constraints.iter().filter(|c| !c.ok) {
        warnings.push(format!("constraint {}{}: {}", c.name, if c.hard { "" } else { " (soft)" }, c.detail));
    }
    Report {
        name: b.name.clone(),
        size_m: r3(size),
        min: r3(lo),
        max: r3(hi),
        tris: tris + card_tris,
        card_tris,
        verts,
        parts: b.parts.len(),
        materials,
        ground,
        support: sem.support,
        relations: sem.relations,
        constraints,
        warnings,
        notes: b.notes.clone(),
        uv,
        part_list,
    }
}

/// The stated requirements against the built asset. Collision proxies and LODs are made by the game-ready
/// pack (not yet in forge): asking for them only warns.
fn requirements(c: &crate::ir::Constraints, tris: usize, no_uv: &[&str]) -> Vec<ConstraintResult> {
    let mut out = Vec::new();
    if let Some(max) = c.max_triangles {
        let ok = tris as u64 <= max;
        let detail = if ok {
            format!("{tris} triangles, within {max}")
        } else {
            format!("{tris} triangles, over the limit of {max} by {}", tris as u64 - max)
        };
        out.push(ConstraintResult { name: "max_triangles", hard: true, ok, detail });
    }
    if c.generate_uv {
        let ok = no_uv.is_empty();
        let detail = if ok {
            "every part has texture coordinates".to_string()
        } else {
            format!("{} part(s) without texture coordinates: {}", no_uv.len(), no_uv.iter().take(8).cloned().collect::<Vec<_>>().join(", "))
        };
        out.push(ConstraintResult { name: "generate_uv", hard: true, ok, detail });
    }
    if c.generate_collision {
        out.push(ConstraintResult {
            name: "generate_collision",
            hard: false,
            ok: false,
            detail: "this export is the model only: `forge pack` makes the collision proxy".into(),
        });
    }
    if c.lod_levels > 1 {
        out.push(ConstraintResult {
            name: "lod_levels",
            hard: false,
            ok: false,
            detail: format!("{} levels asked; this export is LOD0 only: `forge pack` makes the lower levels", c.lod_levels),
        });
    }
    out
}
