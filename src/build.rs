//! Turn the scene description into meshes: one Part per geometry node, plus the node tree for export.

use crate::mesh::Mesh;
use crate::prims;
use crate::scene::{Geo, MatDesc, Node, SceneDesc};
use crate::sdf;
use anyhow::{Context, Result, bail};
use glam::{Mat4, Quat, Vec2, Vec3};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Material {
    pub name: String,
    /// linear RGB
    pub color: Vec3,
    pub metal: f32,
    pub rough: f32,
    /// linear RGB
    pub emit: Vec3,
    pub glow: f32,
}

pub struct Sub {
    pub mesh: Mesh,
    pub mat: usize,
}

pub struct Part {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub world: Mat4,
    pub subs: Vec<Sub>,
}

pub struct ExNode {
    pub name: String,
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
    pub part: Option<usize>,
    pub children: Vec<ExNode>,
}

pub struct Built {
    pub name: String,
    pub parts: Vec<Part>,
    pub root: ExNode,
    pub mats: Vec<Material>,
    pub notes: Vec<String>,
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn lin3(c: [f32; 3]) -> Vec3 {
    Vec3::new(srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2]))
}

pub fn node_trs(n: &Node) -> (Vec3, Quat, Vec3) {
    let t = Vec3::from_array(n.t.pos);
    let mut r = sdf::euler_deg(n.t.rot);
    if let Some(a) = n.t.align {
        let a = Vec3::from_array(a);
        if a.length_squared() > 1e-12 {
            r *= Quat::from_rotation_arc(Vec3::Y, a.normalize());
        }
    }
    (t, r, Vec3::from_array(n.t.scale))
}

struct Ctx {
    parts: Vec<Part>,
    mats: Vec<Material>,
    default_mat: Option<usize>,
    names: HashMap<String, usize>,
    notes: Vec<String>,
}

fn count(x: f32, lo: usize, what: &str) -> Result<usize> {
    if !x.is_finite() || x < 0.0 {
        bail!("{what} must be a positive number");
    }
    Ok((x.round() as usize).max(lo))
}

impl Ctx {
    fn default_mat(&mut self) -> usize {
        if let Some(m) = self.default_mat {
            return m;
        }
        self.mats.push(Material {
            name: "default".into(),
            color: lin3([0.72, 0.72, 0.72]),
            metal: 0.0,
            rough: 0.6,
            emit: Vec3::ZERO,
            glow: 1.0,
        });
        self.default_mat = Some(self.mats.len() - 1);
        self.mats.len() - 1
    }

    fn unique(&mut self, base: &str) -> String {
        let c = self.names.entry(base.to_string()).or_insert(0);
        *c += 1;
        if *c == 1 { base.to_string() } else { format!("{base}_{}", *c) }
    }

    fn check_mat(&self, m: usize, path: &str) -> Result<usize> {
        if m >= self.mats.len() {
            bail!("{path}: material id {m} does not exist");
        }
        Ok(m)
    }

    fn geometry(&mut self, geo: &Geo, mat: usize, path: &str) -> Result<Vec<Sub>> {
        let one = |mesh: Mesh| vec![Sub { mesh, mat }];
        Ok(match geo {
            Geo::Group => vec![],
            Geo::Box { size, bevel, bseg } => one(prims::rbox(Vec3::from_array(*size), *bevel, count(*bseg, 1, "bseg")?)),
            Geo::Cyl { r1, r2, h, seg, bevel, bseg } => {
                one(prims::cyl(*r1, *r2, *h, count(*seg, 3, "seg")?, *bevel, count(*bseg, 1, "bseg")?))
            }
            Geo::Sphere { r, seg } => one(prims::sphere(*r, count(*seg, 6, "seg")?)),
            Geo::Capsule { r, h, seg } => one(prims::capsule(*r, *h, count(*seg, 6, "seg")?)),
            Geo::Torus { major, minor, seg, rseg } => {
                one(prims::torus(*major, *minor, count(*seg, 3, "seg")?, count(*rseg, 3, "rseg")?))
            }
            Geo::Lathe { pts, seg, smooth, closed } => {
                let p: Vec<Vec2> = pts.iter().map(|q| Vec2::from_array(*q)).collect();
                if p.len() < 2 {
                    bail!("{path}: lathe needs at least 2 points");
                }
                one(prims::lathe(&p, count(*seg, 3, "seg")?, *closed, *smooth))
            }
            Geo::Extrude { pts, depth, bevel, bseg, smooth } => {
                let p: Vec<Vec2> = pts.iter().map(|q| Vec2::from_array(*q)).collect();
                if p.len() < 3 {
                    bail!("{path}: extrude needs at least 3 points");
                }
                one(prims::extrude(&p, *depth, *bevel, count(*bseg, 1, "bseg")?, *smooth))
            }
            Geo::Tube { path: pp, radii, seg, caps, smooth } => {
                let p: Vec<Vec3> = pp.iter().map(|q| Vec3::from_array(*q)).collect();
                if p.len() < 2 {
                    bail!("{path}: tube needs at least 2 path points");
                }
                if radii.len() != p.len() {
                    bail!("{path}: tube radii must have one value per path point");
                }
                one(prims::tube(&p, radii, count(*seg, 3, "seg")?, *caps, count(*smooth, 0, "smooth")?))
            }
            Geo::Plane { size, div } => one(prims::plane(size[0], size[1], count(*div, 1, "div")?)),
            Geo::Sculpt { voxel, parts, refine, tris } => {
                for (i, p) in parts.iter().enumerate() {
                    if let Some(m) = p.mat {
                        self.check_mat(m as usize, &format!("{path} part #{}", i + 1))?;
                    }
                }
                let field = sdf::Field::from_desc(parts).with_context(|| path.to_string())?;
                let refine = if *refine > 0.0 { refine.round() as usize } else { 3 };
                let (mesh, vmat, info) = sdf::mesh_field(&field, *voxel, refine, count(*tris, 0, "tris")?)?;
                if let Some(n) = info.note {
                    self.notes.push(format!("{path}: {n}"));
                }
                sdf::split_by_material(&mesh, &vmat, mat)
                    .into_iter()
                    .map(|(mesh, mat)| Sub { mesh, mat })
                    .collect()
            }
        })
    }

    fn walk(&mut self, node: &Node, parent_world: Mat4, parent_mat: Option<usize>, parent_path: &str) -> Result<ExNode> {
        let (t, r, s) = node_trs(node);
        let world = parent_world * Mat4::from_scale_rotation_translation(s, r, t);
        let kind = node.geo.kind();
        let name = self.unique(node.name.as_deref().unwrap_or(kind));
        let path = if parent_path.is_empty() { name.clone() } else { format!("{parent_path}/{name}") };
        let mat = match node.mat {
            Some(m) => Some(self.check_mat(m as usize, &path)?),
            None => parent_mat,
        };
        let part = if matches!(node.geo, Geo::Group) {
            None
        } else {
            let m = match mat {
                Some(m) => m,
                None => self.default_mat(),
            };
            let mut subs = self.geometry(&node.geo, m, &path)?;
            if let Some(pv) = node.pivot.as_deref() {
                let mut lo = Vec3::splat(f32::MAX);
                let mut hi = Vec3::splat(f32::MIN);
                for sb in &subs {
                    if let Some((a, b)) = sb.mesh.bounds() {
                        lo = lo.min(a);
                        hi = hi.max(b);
                    }
                }
                if lo.x <= hi.x {
                    let shift = match pv {
                        "center" => Vec3::ZERO,
                        "bottom" => Vec3::new(-(lo.x + hi.x) * 0.5, -lo.y, -(lo.z + hi.z) * 0.5),
                        "top" => Vec3::new(-(lo.x + hi.x) * 0.5, -hi.y, -(lo.z + hi.z) * 0.5),
                        "bbox" => -(lo + hi) * 0.5,
                        other => bail!("{path}: pivot must be center, bottom, top or bbox (got '{other}')"),
                    };
                    for sb in &mut subs {
                        sb.mesh.translate(shift);
                    }
                }
            }
            if node.flat {
                for sb in &mut subs {
                    sb.mesh.flatten();
                }
            }
            self.parts.push(Part { name: name.clone(), path: path.clone(), kind, world, subs });
            Some(self.parts.len() - 1)
        };
        let mut children = Vec::with_capacity(node.children.len());
        for c in &node.children {
            children.push(self.walk(c, world, mat, &path)?);
        }
        Ok(ExNode { name, t, r, s, part, children })
    }
}

pub fn build(desc: &SceneDesc, name: &str) -> Result<Built> {
    let mats = desc
        .materials
        .iter()
        .enumerate()
        .map(|(i, m): (usize, &MatDesc)| {
            debug_assert_eq!(m.id as usize, i);
            Material {
                name: m.name.clone(),
                color: lin3(m.color),
                metal: m.metal.clamp(0.0, 1.0),
                rough: m.rough.clamp(0.02, 1.0),
                emit: lin3(m.emit),
                glow: m.glow.max(0.0),
            }
        })
        .collect();
    let mut ctx = Ctx { parts: Vec::new(), mats, default_mat: None, names: HashMap::new(), notes: Vec::new() };
    let root = ctx.walk(&desc.root, Mat4::IDENTITY, None, "")?;
    Ok(Built { name: name.to_string(), parts: ctx.parts, root, mats: ctx.mats, notes: ctx.notes })
}

impl Built {
    /// World-space copy of every sub-mesh: (mesh, material index, part index).
    pub fn world_meshes(&self) -> Vec<(Mesh, usize, usize)> {
        let mut out = Vec::new();
        for (pi, p) in self.parts.iter().enumerate() {
            for s in &p.subs {
                let mut m = s.mesh.clone();
                m.transform(&p.world);
                out.push((m, s.mat, pi));
            }
        }
        out
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let mut any = false;
        for p in &self.parts {
            for s in &p.subs {
                for &i in &s.mesh.idx {
                    let w = p.world.transform_point3(s.mesh.pos[i as usize]);
                    lo = lo.min(w);
                    hi = hi.max(w);
                    any = true;
                }
            }
        }
        any.then_some((lo, hi))
    }

    #[allow(dead_code)]
    pub fn tri_count(&self) -> usize {
        self.parts.iter().flat_map(|p| p.subs.iter()).map(|s| s.mesh.tri_count()).sum()
    }
}
