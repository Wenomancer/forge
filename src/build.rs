//! Turn the scene description into meshes: one Part per geometry node, plus the node tree for export.

use crate::mesh::Mesh;
use crate::prims;
use crate::scene::{ClipDesc, Geo, MatDesc, Node, SceneDesc};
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
    /// Pre-order index (same order as the glTF node list).
    pub id: usize,
    pub name: String,
    pub path: String,
    /// Rotation from `align` (applied before animated euler rotations).
    pub align: Quat,
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
    pub part: Option<usize>,
    pub children: Vec<ExNode>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChanPath {
    Pos,
    Rot,
    Scale,
}

pub struct Channel {
    /// ExNode id
    pub node: usize,
    pub node_name: String,
    pub path: ChanPath,
    /// pos/scale values, or euler-derived rotations (hemisphere-continuous quaternions)
    pub vecs: Vec<Vec3>,
    pub quats: Vec<Quat>,
}

pub struct Clip {
    pub name: String,
    pub length: f32,
    pub looping: bool,
    pub times: Vec<f32>,
    pub channels: Vec<Channel>,
}

pub struct Built {
    pub name: String,
    pub parts: Vec<Part>,
    pub root: ExNode,
    pub mats: Vec<Material>,
    pub notes: Vec<String>,
    pub clips: Vec<Clip>,
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn lin3(c: [f32; 3]) -> Vec3 {
    Vec3::new(srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2]))
}

fn align_quat(n: &Node) -> Quat {
    if let Some(a) = n.t.align {
        let a = Vec3::from_array(a);
        if a.length_squared() > 1e-12 {
            return Quat::from_rotation_arc(Vec3::Y, a.normalize());
        }
    }
    Quat::IDENTITY
}

pub fn node_trs(n: &Node) -> (Vec3, Quat, Vec3) {
    let t = Vec3::from_array(n.t.pos);
    let r = sdf::euler_deg(n.t.rot) * align_quat(n);
    (t, r, Vec3::from_array(n.t.scale))
}

struct Ctx {
    parts: Vec<Part>,
    mats: Vec<Material>,
    default_mat: Option<usize>,
    names: HashMap<String, usize>,
    notes: Vec<String>,
    next_id: usize,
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

    /// A copy of material `m` with a white base colour, for meshes that carry vertex colours.
    fn white_variant(&mut self, m: usize) -> usize {
        let name = format!("{}_vc", self.mats[m].name);
        if let Some(i) = self.mats.iter().position(|x| x.name == name) {
            return i;
        }
        let mut v = self.mats[m].clone();
        v.name = name;
        v.color = Vec3::ONE;
        self.mats.push(v);
        self.mats.len() - 1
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
            Geo::Sculpt { voxel, parts, refine, tris, noise } => {
                for (i, p) in parts.iter().enumerate() {
                    if let Some(m) = p.mat {
                        self.check_mat(m as usize, &format!("{path} part #{}", i + 1))?;
                    }
                }
                let field = sdf::Field::from_desc(parts, noise.as_ref()).with_context(|| path.to_string())?;
                let refine = if *refine > 0.0 { refine.round() as usize } else { 3 };
                let (mut mesh, vmat, info) = sdf::mesh_field(&field, *voxel, refine, count(*tris, 0, "tris")?)?;
                if let Some(n) = info.note {
                    self.notes.push(format!("{path}: {n}"));
                }
                if !field.has_soft_paint() {
                    return Ok(sdf::split_by_material(&mesh, &vmat, mat).into_iter().map(|(mesh, mat)| Sub { mesh, mat }).collect());
                }
                // soft paint: colour goes into vertex colours on white copies of the materials
                // (roughness/metal stay per triangle); hard paints keep their own plain material
                use rayon::prelude::*;
                let colors: Vec<Vec3> = self.mats.iter().map(|m| m.color).collect();
                let def = colors[mat];
                let tol = info.voxel;
                mesh.col = mesh.pos.par_iter().map(|p| field.color_at(*p, tol, &colors, def)).collect();
                let hard: Vec<bool> = mesh
                    .idx
                    .par_chunks(3)
                    .map(|t| field.hard_paint_at((mesh.pos[t[0] as usize] + mesh.pos[t[1] as usize] + mesh.pos[t[2] as usize]) / 3.0).is_some())
                    .collect();
                let mut subs = Vec::new();
                for (mut m, k, is_hard) in sdf::split_by_key(&mesh, &vmat, Some(&hard), mat) {
                    if is_hard {
                        m.col.clear();
                        subs.push(Sub { mesh: m, mat: k });
                    } else {
                        let vc = self.white_variant(k);
                        subs.push(Sub { mesh: m, mat: vc });
                    }
                }
                subs
            }
        })
    }

    fn walk(&mut self, node: &Node, parent_world: Mat4, parent_mat: Option<usize>, parent_path: &str) -> Result<ExNode> {
        let id = self.next_id;
        self.next_id += 1;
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
            let uvm = match node.uv.as_deref() {
                None => crate::uv::UvMode::Auto,
                Some(u) => crate::uv::UvMode::parse(u).ok_or_else(|| anyhow::anyhow!("{path}: uv must be auto, box, cyl, sphere or none"))?,
            };
            for sb in &mut subs {
                crate::uv::apply(&mut sb.mesh, uvm, node.uvscale.unwrap_or(1.0));
            }
            self.parts.push(Part { name: name.clone(), path: path.clone(), kind, world, subs });
            Some(self.parts.len() - 1)
        };
        let mut children = Vec::with_capacity(node.children.len());
        for c in &node.children {
            children.push(self.walk(c, world, mat, &path)?);
        }
        Ok(ExNode { id, name, path, align: align_quat(node), t, r, s, part, children })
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
    let mut ctx = Ctx { parts: Vec::new(), mats, default_mat: None, names: HashMap::new(), notes: Vec::new(), next_id: 0 };
    let root = ctx.walk(&desc.root, Mat4::IDENTITY, None, "")?;
    let clips = resolve_clips(&desc.clips, &root)?;
    Ok(Built { name: name.to_string(), parts: ctx.parts, root, mats: ctx.mats, notes: ctx.notes, clips })
}

fn flat_nodes<'a>(n: &'a ExNode, out: &mut Vec<&'a ExNode>) {
    out.push(n);
    for c in &n.children {
        flat_nodes(c, out);
    }
}

fn resolve_clips(descs: &[ClipDesc], root: &ExNode) -> Result<Vec<Clip>> {
    let mut nodes = Vec::new();
    flat_nodes(root, &mut nodes);
    let mut clips = Vec::new();
    for c in descs {
        let mut channels = Vec::new();
        for ch in &c.channels {
            let hit: Vec<&&ExNode> = nodes.iter().filter(|n| n.name == ch.node || n.path == ch.node).collect();
            let n = match hit.as_slice() {
                [one] => **one,
                _ => {
                    let near: Vec<&str> = nodes
                        .iter()
                        .filter(|n| n.name.starts_with(&ch.node) || n.path.ends_with(&ch.node))
                        .map(|n| n.path.as_str())
                        .take(12)
                        .collect();
                    if near.is_empty() {
                        let all: Vec<&str> = nodes.iter().map(|n| n.name.as_str()).take(40).collect();
                        bail!("clip '{}': no node named '{}' (nodes: {})", c.name, ch.node, all.join(", "));
                    }
                    bail!("clip '{}': no node named exactly '{}'; did you mean: {}", c.name, ch.node, near.join(", "));
                }
            };
            if ch.values.len() != c.times.len() {
                bail!("clip '{}': channel value count does not match its times", c.name);
            }
            let path = match ch.path.as_str() {
                "pos" => ChanPath::Pos,
                "rot" => ChanPath::Rot,
                "scale" => ChanPath::Scale,
                o => bail!("clip '{}': unknown channel '{o}'", c.name),
            };
            if channels.iter().any(|x: &Channel| x.node == n.id && x.path == path) {
                bail!("clip '{}': node '{}' has two '{}' tracks", c.name, n.name, ch.path);
            }
            let (mut vecs, mut quats) = (Vec::new(), Vec::new());
            if path == ChanPath::Rot {
                let mut prev = Quat::IDENTITY;
                for (i, v) in ch.values.iter().enumerate() {
                    let mut q = (sdf::euler_deg(*v) * n.align).normalize();
                    if i > 0 && prev.dot(q) < 0.0 {
                        q = -q;
                    }
                    quats.push(q);
                    prev = q;
                }
            } else {
                vecs = ch.values.iter().map(|v| Vec3::from_array(*v)).collect();
            }
            channels.push(Channel { node: n.id, node_name: n.name.clone(), path, vecs, quats });
        }
        clips.push(Clip { name: c.name.clone(), length: c.length, looping: c.looping, times: c.times.clone(), channels });
    }
    Ok(clips)
}

impl Clip {
    /// Sample index and blend factor for time `t` (wrapped when looping, clamped otherwise).
    fn locate(&self, t: f32) -> (usize, usize, f32) {
        let t = if self.looping && self.length > 0.0 { t.rem_euclid(self.length) } else { t.clamp(0.0, self.length) };
        let n = self.times.len();
        let j = self.times.partition_point(|&x| x <= t).clamp(1, n.max(1)) ;
        if n < 2 || j >= n {
            return (n - 1, n - 1, 0.0);
        }
        let (a, b) = (self.times[j - 1], self.times[j]);
        let f = if b > a { ((t - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 };
        (j - 1, j, f)
    }
}

impl Built {
    /// Rest-pose world matrix of every part.
    pub fn rest(&self) -> Vec<Mat4> {
        self.parts.iter().map(|p| p.world).collect()
    }

    pub fn clip_index(&self, name: Option<&str>) -> Result<usize> {
        if self.clips.is_empty() {
            bail!("this scene has no animation clips (add clip{{ ... }} before 'return')");
        }
        match name {
            None => Ok(0),
            Some(n) => self.clips.iter().position(|c| c.name == n).ok_or_else(|| {
                let names: Vec<&str> = self.clips.iter().map(|c| c.name.as_str()).collect();
                anyhow::anyhow!("no clip named '{n}' (clips: {})", names.join(", "))
            }),
        }
    }

    /// Part world matrices with clip `clip` applied at time `t` (seconds).
    pub fn pose(&self, clip: usize, t: f32) -> Vec<Mat4> {
        let c = &self.clips[clip];
        let (i, j, f) = c.locate(t);
        let mut out = self.rest();
        fn go(n: &ExNode, parent: Mat4, c: &Clip, i: usize, j: usize, f: f32, out: &mut Vec<Mat4>) {
            let (mut t, mut r, mut s) = (n.t, n.r, n.s);
            for ch in c.channels.iter().filter(|ch| ch.node == n.id) {
                match ch.path {
                    ChanPath::Pos => t = ch.vecs[i].lerp(ch.vecs[j], f),
                    ChanPath::Scale => s = ch.vecs[i].lerp(ch.vecs[j], f),
                    ChanPath::Rot => r = ch.quats[i].slerp(ch.quats[j], f),
                }
            }
            let w = parent * Mat4::from_scale_rotation_translation(s, r, t);
            if let Some(p) = n.part {
                out[p] = w;
            }
            for k in &n.children {
                go(k, w, c, i, j, f, out);
            }
        }
        go(&self.root, Mat4::IDENTITY, c, i, j, f, &mut out);
        out
    }

    /// World-space copy of every sub-mesh: (mesh, material index, part index).
    pub fn world_meshes(&self) -> Vec<(Mesh, usize, usize)> {
        self.world_meshes_with(&self.rest())
    }

    pub fn world_meshes_with(&self, worlds: &[Mat4]) -> Vec<(Mesh, usize, usize)> {
        let mut out = Vec::new();
        for (pi, p) in self.parts.iter().enumerate() {
            for s in &p.subs {
                let mut m = s.mesh.clone();
                m.transform(&worlds[pi]);
                out.push((m, s.mat, pi));
            }
        }
        out
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.bounds_with(&self.rest())
    }

    pub fn bounds_with(&self, worlds: &[Mat4]) -> Option<(Vec3, Vec3)> {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let mut any = false;
        for (pi, p) in self.parts.iter().enumerate() {
            for s in &p.subs {
                for &i in &s.mesh.idx {
                    let w = worlds[pi].transform_point3(s.mesh.pos[i as usize]);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(src: &str) -> Result<Built> {
        let desc = crate::script::run_source(src, "test")?;
        build(&desc, "test")
    }

    const LID: &str = r#"
clip{ name = "open", length = 1, { node = "lid", rot = { {0, {0,0,0}}, {1, {-90,0,0}} }, ease = "linear" } }
clip{ name = "spin", length = 2, loop = true, { node = "lid", rot = function(t) return {0, t * 180, 0} end } }
return group{ group{ name = "lid", at = {0, 1, 0}, box{ name = "slab", size = {1, 0.1, 1}, at = {0, 0, 0.5} } } }
"#;

    #[test]
    fn clip_pose_rotates_child_around_pivot() {
        let b = scene(LID).unwrap();
        let slab = b.parts.iter().position(|p| p.name == "slab").unwrap();
        let at = |c: usize, t: f32| b.pose(c, t)[slab].transform_point3(Vec3::ZERO);
        assert!((at(0, 0.0) - Vec3::new(0.0, 1.0, 0.5)).length() < 1e-4);
        // -90 about X lifts the +Z side straight up
        assert!((at(0, 1.0) - Vec3::new(0.0, 1.5, 0.0)).length() < 1e-4, "{}", at(0, 1.0));
        let h = 0.5 * std::f32::consts::FRAC_1_SQRT_2;
        assert!((at(0, 0.5) - Vec3::new(0.0, 1.0 + h, h)).length() < 2e-3, "{}", at(0, 0.5));
        // clamped after the end, wrapped when looping
        assert!((at(0, 3.0) - at(0, 1.0)).length() < 1e-5);
        assert!((at(1, 2.5) - at(1, 0.5)).length() < 1e-3);
        // 90 degrees about Y at t = 0.5: +Z goes to +X
        assert!((at(1, 0.5) - Vec3::new(0.5, 1.0, 0.0)).length() < 2e-3, "{}", at(1, 0.5));
    }

    #[test]
    fn clip_errors_are_helpful() {
        let e = scene(&LID.replace("node = \"lid\", rot = { {0", "node = \"lidd\", rot = { {0")).err().unwrap().to_string();
        assert!(e.contains("no node named 'lidd'"), "{e}");
        let e = scene(&LID.replace("{1, {-90,0,0}}", "{2, {-90,0,0}}")).err().unwrap().to_string();
        assert!(e.contains("outside the clip"), "{e}");
        let e = scene(&LID.replace("ease = \"linear\"", "ease = \"wobbly\"")).err().unwrap().to_string();
        assert!(e.contains("unknown ease") && e.contains(":2:"), "{e}");
    }
}
