//! Turn the scene description into meshes: one Part per geometry node, plus the node tree for export.

use crate::mesh::Mesh;
use crate::prims;
use crate::scene::{ClipDesc, Geo, MatDesc, Node, SceneDesc};
use crate::sdf;
use anyhow::{Context, Result, bail};
use glam::{Mat4, Quat, Vec2, Vec3};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

/// Draft quality, for fast previews and training-data generation: sculpt voxels this many times
/// coarser, no triangle reduction, no baked occlusion. Stored as f32 bits; 0 = off.
static DRAFT: AtomicU32 = AtomicU32::new(0);

pub fn set_draft(factor: Option<f32>) {
    DRAFT.store(factor.filter(|f| *f > 0.0).map(|f| f.to_bits()).unwrap_or(0), Ordering::Relaxed);
}

pub fn draft() -> Option<f32> {
    match DRAFT.load(Ordering::Relaxed) {
        0 => None,
        b => Some(f32::from_bits(b)),
    }
}

/// Lower levels of detail (`forge pack`): sculpt surfaces keep this fraction of their triangles and fur
/// this fraction of its cards. Stored as f32 bits; 0 = full detail.
static TRIS_SCALE: AtomicU32 = AtomicU32::new(0);

pub fn set_tris_scale(f: Option<f32>) {
    TRIS_SCALE.store(f.filter(|f| *f > 0.0 && *f < 1.0).map(|f| f.to_bits()).unwrap_or(0), Ordering::Relaxed);
}

pub fn tris_scale() -> Option<f32> {
    match TRIS_SCALE.load(Ordering::Relaxed) {
        0 => None,
        b => Some(f32::from_bits(b)),
    }
}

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
    /// index into `Built::textures`: multiplies the base colour, its alpha cuts holes with `cut`
    pub tex: Option<usize>,
    /// alpha cutoff (glTF alphaMode MASK)
    pub cut: Option<f32>,
    /// seen from both sides
    pub double: bool,
}

/// A generated texture: RGBA8, sRGB colour, straight alpha.
pub struct Texture {
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    /// the alpha cutoff its mips keep the coverage for
    pub cut: f32,
}

pub struct Sub {
    pub mesh: Mesh,
    pub mat: usize,
    /// Skinned parts: per vertex, up to four joints (indices into `Skin::joints`) and weights.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    /// Cards (open, double-sided ribbons): left out of the closed-surface checks
    pub card: bool,
    /// Cards: per vertex, the point whose skin weights it takes (the card's root)
    pub anchor: Vec<Vec3>,
}

impl Sub {
    pub fn new(mesh: Mesh, mat: usize) -> Sub {
        Sub { mesh, mat, joints: Vec::new(), weights: Vec::new(), card: false, anchor: Vec::new() }
    }
}

pub struct Skin {
    /// ExNode id of the skeleton's root bone
    pub root: usize,
    /// ExNode ids of the joints (bones), preorder
    pub joints: Vec<usize>,
    /// inverse(joint rest world) * part rest world
    pub ibm: Vec<Mat4>,
}

pub struct Part {
    pub name: String,
    pub path: String,
    pub kind: &'static str,
    pub world: Mat4,
    pub subs: Vec<Sub>,
    pub skin: Option<Skin>,
    /// false when the part or a node above it says `collide = false` (no collision piece in `forge pack`)
    pub collide: bool,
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
    pub bone: bool,
    pub contact: bool,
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
    /// ground speed for in-place locomotion (m/s)
    pub speed: Vec3,
    pub times: Vec<f32>,
    pub channels: Vec<Channel>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelKind {
    /// the parts touch
    Contact,
    /// `part` touches `to` and reaches lower than it: `to` rests on `part`
    Supports,
    /// `part` is a member (strut, beam, leg): each of its two ends touches one of the two `to` parts
    Connects,
}

impl RelKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RelKind::Contact => "contact",
            RelKind::Supports => "supports",
            RelKind::Connects => "connects",
        }
    }
}

/// A declared relation with its names resolved to parts (a group stands for all its parts).
pub struct Relation {
    pub kind: RelKind,
    pub part_ref: String,
    pub part: Vec<usize>,
    pub to_ref: Vec<String>,
    pub to: Vec<Vec<usize>>,
    pub hard: bool,
    pub at: Option<String>,
}

pub struct Built {
    pub name: String,
    pub parts: Vec<Part>,
    pub relations: Vec<Relation>,
    /// Requirements the scene states (`constraints{}`), checked by `check`; `build` refuses hard failures
    pub constraints: Option<crate::ir::Constraints>,
    pub root: ExNode,
    pub mats: Vec<Material>,
    pub textures: Vec<Texture>,
    pub notes: Vec<String>,
    pub clips: Vec<Clip>,
    /// Rest-pose world matrix of every node, by ExNode id. Pose vectors (`rest()`, `pose()`) hold
    /// one matrix per part followed by one per node.
    pub node_rest: Vec<Mat4>,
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
    skins: Vec<PendingSkin>,
    /// Each node's path as the script wrote it (node id -> path), before names are made unique: relations
    /// name parts this way (`rel.contact("floor_2/walls", ...)` while that part is exported as `walls_2`).
    declared: Vec<String>,
    /// how many nodes on the way down from the root said `collide = false`
    no_collide: usize,
}

/// A skinned sculpt waits until the whole tree (and so its skeleton) is built.
struct PendingSkin {
    part: usize,
    path: String,
    root: String,
    default_bone: Option<String>,
    parts: Vec<crate::scene::SdfDesc>,
    noise: Option<crate::scene::NoiseDesc>,
    shift: Vec3,
}

/// A segment count at a lower level of detail (`forge pack`): triangles follow `tris_scale` when the count
/// divides `dims` directions (1: a cylinder's sides, 2: a sphere's sides and rings); never below `lo` (or
/// what the scene gave, if less), never above what it gave.
fn lod(n: usize, dims: i32, lo: usize) -> usize {
    match tris_scale() {
        Some(s) => (((n as f32) * s.powf(1.0 / dims as f32)).round() as usize).max(lo.min(n)).min(n),
        None => n,
    }
}

/// A segment/division count, rounded and checked against its resource limit (crate::limits).
fn count(x: f32, lo: usize, what: &str) -> Result<usize> {
    use crate::limits::*;
    let hi = match what {
        "seg" => SEG_MAX,
        "rseg" => RSEG_MAX,
        "bseg" => BSEG_MAX,
        "div" => DIV_MAX,
        "smooth" => SMOOTH_MAX,
        _ => usize::MAX,
    };
    crate::limits::count(x, lo, hi, what)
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
            tex: None,
            cut: None,
            double: false,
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
        let one = |mesh: Mesh| vec![Sub::new(mesh, mat)];
        Ok(match geo {
            Geo::Group => vec![],
            Geo::Box { size, bevel, bseg, chamfer } if *chamfer > 0.0 => {
                // a chamfer (32 of its 44 triangles) is a close-up detail: every lower level drops it
                let keep = tris_scale().is_none();
                one(if keep { prims::cbox(Vec3::from_array(*size), *chamfer) } else { prims::rbox(Vec3::from_array(*size), *bevel, 1) })
            }
            Geo::Box { size, bevel, bseg, .. } => one(prims::rbox(Vec3::from_array(*size), *bevel, lod(count(*bseg, 1, "bseg")?, 2, 1))),
            Geo::Cyl { r1, r2, h, seg, bevel, bseg } => one(prims::cyl(
                *r1,
                *r2,
                *h,
                lod(count(*seg, 3, "seg")?, 1, 6),
                *bevel,
                lod(count(*bseg, 1, "bseg")?, 2, 1),
            )),
            Geo::Sphere { r, seg } => one(prims::sphere(*r, lod(count(*seg, 6, "seg")?, 2, 8))),
            Geo::Capsule { r, h, seg } => one(prims::capsule(*r, *h, lod(count(*seg, 6, "seg")?, 2, 8))),
            Geo::Torus { major, minor, seg, rseg } => {
                one(prims::torus(*major, *minor, lod(count(*seg, 3, "seg")?, 2, 8), lod(count(*rseg, 3, "rseg")?, 2, 4)))
            }
            Geo::Lathe { pts, seg, smooth, closed } => {
                let p: Vec<Vec2> = pts.iter().map(|q| Vec2::from_array(*q)).collect();
                if p.len() < 2 {
                    bail!("{path}: lathe needs at least 2 points");
                }
                one(prims::lathe(&p, lod(count(*seg, 3, "seg")?, 1, 6), *closed, *smooth))
            }
            Geo::Extrude { pts, depth, bevel, bseg, smooth } => {
                let p: Vec<Vec2> = pts.iter().map(|q| Vec2::from_array(*q)).collect();
                if p.len() < 3 {
                    bail!("{path}: extrude needs at least 3 points");
                }
                one(prims::extrude(&p, *depth, *bevel, lod(count(*bseg, 1, "bseg")?, 2, 1), *smooth))
            }
            Geo::Tube { path: pp, radii, seg, caps, smooth } => {
                let p: Vec<Vec3> = pp.iter().map(|q| Vec3::from_array(*q)).collect();
                if p.len() < 2 {
                    bail!("{path}: tube needs at least 2 path points");
                }
                if radii.len() != p.len() {
                    bail!("{path}: tube radii must have one value per path point");
                }
                let smooth = count(*smooth, 0, "smooth")?;
                one(prims::tube(&p, radii, lod(count(*seg, 3, "seg")?, 1, 4), *caps, lod(smooth, 1, 1)))
            }
            Geo::Plane { size, div } => one(prims::plane(size[0], size[1], count(*div, 1, "div")?)),
            Geo::Sculpt { voxel, parts, refine, tris, noise, ao, cards, fur, .. } => {
                let mut subs = self.sculpt_surface(parts, *voxel, *refine, *tris, noise.as_ref(), ao.as_ref(), fur.as_ref(), mat, path)?;
                subs.extend(self.card_subs(cards, mat, path)?);
                subs
            }
        })
    }

    /// Cards grouped by material: one open, double-sided sub-mesh each.
    fn card_subs(&mut self, cards: &[crate::scene::CardDesc], mat: usize, path: &str) -> Result<Vec<Sub>> {
        let mut by_mat: Vec<(usize, Mesh, Vec<Vec3>)> = Vec::new();
        for (i, c) in cards.iter().enumerate() {
            let m = match c.mat {
                Some(m) => self.check_mat(m as usize, &format!("{path} card #{}", i + 1))?,
                None => mat,
            };
            let k = match by_mat.iter().position(|x| x.0 == m) {
                Some(k) => k,
                None => {
                    by_mat.push((m, Mesh::default(), Vec::new()));
                    by_mat.len() - 1
                }
            };
            let (_, mesh, anchor) = &mut by_mat[k];
            crate::cards::ribbon(mesh, anchor, c, &format!("{path} card #{}", i + 1))?;
        }
        Ok(by_mat
            .into_iter()
            .map(|(m, mesh, anchor)| {
                let mut s = Sub::new(mesh, m);
                s.card = true;
                s.anchor = anchor;
                s
            })
            .collect())
    }

    /// Fur cards over a sculpt's surface (before it is split by material)
    fn fur_subs(&mut self, fur: Option<&crate::scene::FurDesc>, mesh: &Mesh, vmat: &[Option<usize>], mat: usize, path: &str) -> Result<Vec<Sub>> {
        let Some(f) = fur else { return Ok(Vec::new()) };
        let fm = self.check_mat(f.mat as usize, &format!("{path} fur"))?;
        if self.mats[fm].tex.is_none() {
            self.notes.push(format!("{path}: fur.mat has no texture: the cards show as solid ribbons (give it tex = {{ kind = \"hair\" }})"));
        }
        let mut on = Vec::new();
        for m in &f.on {
            on.push(self.check_mat(*m as usize, &format!("{path} fur.on"))?);
        }
        if !(f.count >= 1.0) {
            anyhow::bail!("{path}: fur.count must be at least 1");
        }
        let count = match draft() {
            Some(_) => (f.count / 6.0).ceil() as usize,
            None => f.count.round() as usize,
        };
        let count = match tris_scale() {
            Some(s) => ((count as f32 * s).round() as usize).max(1),
            None => count,
        };
        let cols: Vec<Vec3> = self.mats.iter().map(|m| m.color).collect();
        let cards = crate::fur::grow(mesh, vmat, mat, &|m| cols[m], &on, f, fm, cols[fm], count, path)?;
        self.card_subs(&cards, mat, path)
    }

    #[allow(clippy::too_many_arguments)]
    fn sculpt_surface(
        &mut self,
        parts: &[crate::scene::SdfDesc],
        voxel: f32,
        refine: f32,
        tris: f32,
        noise: Option<&crate::scene::NoiseDesc>,
        ao: Option<&crate::scene::AoDesc>,
        fur: Option<&crate::scene::FurDesc>,
        mat: usize,
        path: &str,
    ) -> Result<Vec<Sub>> {
        let (voxel, refine, tris) = (&voxel, &refine, &tris);
        Ok({
            {
                for (i, p) in parts.iter().enumerate() {
                    if let Some(m) = p.mat {
                        self.check_mat(m as usize, &format!("{path} part #{}", i + 1))?;
                    }
                }
                let field = sdf::Field::from_desc(parts, noise).with_context(|| path.to_string())?;
                let refine = if *refine > 0.0 { refine.round() as usize } else { 3 };
                let (voxel, tris) = match draft() {
                    Some(f) => (*voxel * f, 0),
                    None => (*voxel, count(*tris, 0, "tris")?),
                };
                let (mut mesh, vmat, info) = sdf::mesh_field(&field, voxel, refine, tris)?;
                if let Some(n) = info.note {
                    self.notes.push(format!("{path}: {n}"));
                }
                let ao = ao.copied().filter(|a| a.strength > 0.0 && a.reach > 0.0 && draft().is_none());
                if !field.has_soft_paint() && ao.is_none() {
                    let fur_subs = self.fur_subs(fur, &mesh, &vmat, mat, path)?;
                    let mut subs: Vec<Sub> = sdf::split_by_material(&mesh, &vmat, mat).into_iter().map(|(mesh, mat)| Sub::new(mesh, mat)).collect();
                    subs.extend(fur_subs);
                    return Ok(subs);
                }
                // soft paint and baked occlusion: colour goes into vertex colours on white copies of
                // the materials (roughness/metal stay per triangle); hard paints keep their own plain material
                use rayon::prelude::*;
                let colors: Vec<Vec3> = self.mats.iter().map(|m| m.color).collect();
                let def = colors[mat];
                let tol = info.voxel;
                mesh.col = mesh.pos.par_iter().map(|p| field.color_at(*p, tol, &colors, def)).collect();
                if let Some(a) = ao {
                    let nrm = mesh.nrm.clone();
                    let occ: Vec<f32> = mesh
                        .pos
                        .par_iter()
                        .zip(nrm.par_iter())
                        // start a little off the surface so the vertex's own patch does not count
                        .map(|(p, n)| field.occlusion(*p + *n * tol, *n, a.reach))
                        .collect();
                    for (c, o) in mesh.col.iter_mut().zip(occ) {
                        *c *= 1.0 - a.strength * (1.0 - o);
                    }
                }
                let fur_subs = self.fur_subs(fur, &mesh, &vmat, mat, path)?;
                let hard: Vec<bool> = mesh
                    .idx
                    .par_chunks(3)
                    .map(|t| field.hard_paint_at((mesh.pos[t[0] as usize] + mesh.pos[t[1] as usize] + mesh.pos[t[2] as usize]) / 3.0).is_some())
                    .collect();
                let mut subs = Vec::new();
                for (mut m, k, is_hard) in sdf::split_by_key(&mesh, &vmat, Some(&hard), mat) {
                    if is_hard {
                        m.col.clear();
                        subs.push(Sub::new(m, k));
                    } else {
                        let vc = self.white_variant(k);
                        subs.push(Sub::new(m, vc));
                    }
                }
                subs.extend(fur_subs);
                subs
            }
        })
    }

    fn walk(&mut self, node: &Node, parent_world: Mat4, parent_mat: Option<usize>, parent_path: &str, parent_decl: &str) -> Result<ExNode> {
        let id = self.next_id;
        self.next_id += 1;
        let (t, r, s) = node_trs(node);
        let world = parent_world * Mat4::from_scale_rotation_translation(s, r, t);
        let kind = node.geo.kind();
        let written = node.name.as_deref().unwrap_or(kind);
        let decl = if parent_decl.is_empty() { written.to_string() } else { format!("{parent_decl}/{written}") };
        debug_assert_eq!(self.declared.len(), id);
        self.declared.push(decl.clone());
        let name = self.unique(written);
        let path = if parent_path.is_empty() { name.clone() } else { format!("{parent_path}/{name}") };
        let no_collide = node.collide == Some(false);
        if no_collide {
            self.no_collide += 1;
        }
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
            let mut pivot_shift = Vec3::ZERO;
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
                    pivot_shift = shift;
                    for sb in &mut subs {
                        sb.mesh.translate(shift);
                        for a in &mut sb.anchor {
                            *a += shift;
                        }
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
            for sb in subs.iter_mut().filter(|sb| !sb.card) {
                crate::uv::apply(&mut sb.mesh, uvm, node.uvscale.unwrap_or(1.0));
            }
            self.parts.push(Part { name: name.clone(), path: path.clone(), kind, world, subs, skin: None, collide: self.no_collide == 0 });
            if let Geo::Sculpt { skin: Some(root), bone, parts, noise, .. } = &node.geo {
                if node.flat {
                    bail!("{path}: a skinned sculpt cannot be flat");
                }
                self.skins.push(PendingSkin {
                    part: self.parts.len() - 1,
                    path: path.clone(),
                    root: root.clone(),
                    default_bone: bone.clone(),
                    parts: parts.clone(),
                    noise: noise.clone(),
                    shift: pivot_shift,
                });
            }
            Some(self.parts.len() - 1)
        };
        let mut children = Vec::with_capacity(node.children.len());
        for c in &node.children {
            children.push(self.walk(c, world, mat, &path, &decl)?);
        }
        if no_collide {
            self.no_collide -= 1;
        }
        if (node.bone || node.contact) && !matches!(node.geo, Geo::Group) {
            bail!("{path}: bones and contact markers cannot have geometry");
        }
        Ok(ExNode { id, name, path, align: align_quat(node), t, r, s, part, bone: node.bone, contact: node.contact, children })
    }
}

pub fn build(desc: &SceneDesc, name: &str) -> Result<Built> {
    // textures: one per distinct description, generated once
    let mut textures: Vec<Texture> = Vec::new();
    let mut tex_keys: Vec<crate::scene::TexDesc> = Vec::new();
    let mut mats = Vec::with_capacity(desc.materials.len());
    for (i, m) in desc.materials.iter().enumerate() {
        let m: &MatDesc = m;
        debug_assert_eq!(m.id as usize, i);
        if let Some(a) = m.alpha
            && !(0.0..=1.0).contains(&a)
        {
            bail!("material '{}': alpha (cutoff) must be 0..1", m.name);
        }
        let tex = match &m.tex {
            None => None,
            Some(t) => Some(match tex_keys.iter().position(|k| k == t) {
                Some(k) => k,
                None => {
                    let rgba = crate::tex::generate(t).with_context(|| format!("material '{}'", m.name))?;
                    textures.push(Texture {
                        name: format!("{}_{}", t.kind, textures.len()),
                        w: crate::tex::TEX_W,
                        h: crate::tex::TEX_H,
                        rgba,
                        cut: m.alpha.unwrap_or(0.5),
                    });
                    tex_keys.push(t.clone());
                    textures.len() - 1
                }
            }),
        };
        mats.push(Material {
            name: m.name.clone(),
            color: lin3(m.color),
            metal: m.metal.clamp(0.0, 1.0),
            rough: m.rough.clamp(0.02, 1.0),
            emit: lin3(m.emit),
            glow: m.glow.max(0.0),
            tex,
            cut: m.alpha,
            double: m.double,
        });
    }
    let mut ctx = Ctx { parts: Vec::new(), mats, default_mat: None, names: HashMap::new(), notes: Vec::new(), next_id: 0, skins: Vec::new(), declared: Vec::new(), no_collide: 0 };
    let root = ctx.walk(&desc.root, Mat4::IDENTITY, None, "", "")?;
    let clips = resolve_clips(&desc.clips, &root)?;
    let mut node_rest = vec![Mat4::IDENTITY; ctx.next_id];
    fn rest_worlds(n: &ExNode, parent: Mat4, out: &mut [Mat4]) {
        let w = parent * Mat4::from_scale_rotation_translation(n.s, n.r, n.t);
        out[n.id] = w;
        for c in &n.children {
            rest_worlds(c, w, out);
        }
    }
    rest_worlds(&root, Mat4::IDENTITY, &mut node_rest);
    let skins = std::mem::take(&mut ctx.skins);
    for job in skins {
        bind_skin(&mut ctx.parts, &root, &node_rest, job)?;
    }
    let relations = resolve_relations(&desc.relations, &root, &ctx.parts, &ctx.declared)?;
    let constraints = match &desc.constraints {
        Some(v) => Some(crate::ir::constraints(Some(&lua_json(v.clone())), "constraints").map_err(|e| crate::errors::coded(crate::errors::Code::Param, e.to_string()))?),
        None => None,
    };
    Ok(Built { name: name.to_string(), parts: ctx.parts, relations, constraints, root, mats: ctx.mats, textures, notes: ctx.notes, clips, node_rest })
}

/// Luau has one table type: an empty table arrives as an empty list. Read it as an empty object.
pub fn lua_json(v: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match v {
        Value::Array(a) if a.is_empty() => Value::Object(serde_json::Map::new()),
        Value::Array(a) => Value::Array(a.into_iter().map(lua_json).collect()),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (k, lua_json(v))).collect()),
        x => x,
    }
}

/// The parts a relation name stands for: the part with that name or path (or path ending), or every part
/// in the group with that name or path. A name that could mean two different sets of parts is an error.
fn resolve_ref(r: &str, root: &ExNode, parts: &[Part], declared: &[String]) -> Result<Vec<usize>> {
    use crate::errors::{Code, coded};
    let tail = format!("/{r}");
    let hit = |path: &str| path == r || path.ends_with(&tail);
    let mut nodes = Vec::new();
    flat_nodes(root, &mut nodes);
    // candidates: (what matched, the parts it stands for). A node matches by its exported name or path, or
    // by the path the script wrote (names there need not be unique).
    let mut cands: Vec<(String, Vec<usize>)> = Vec::new();
    for n in nodes.iter().filter(|n| n.name == r || hit(&n.path) || declared.get(n.id).is_some_and(|d| hit(d))) {
        if let Some(i) = n.part {
            cands.push((n.path.clone(), vec![i]));
            continue;
        }
        let pre = format!("{}/", n.path);
        let inside: Vec<usize> = (0..parts.len()).filter(|&i| parts[i].path.starts_with(&pre)).collect();
        if inside.is_empty() {
            return Err(coded(Code::Param, format!("relation: group '{r}' ({}) has no parts", n.path)));
        }
        cands.push((n.path.clone(), inside));
    }
    let mut sets: Vec<&Vec<usize>> = cands.iter().map(|c| &c.1).collect();
    sets.sort();
    sets.dedup();
    match sets.len() {
        1 => Ok(sets[0].clone()),
        0 => {
            let names: Vec<&str> = parts.iter().take(12).map(|p| p.name.as_str()).collect();
            Err(coded(
                Code::Param,
                format!("relation: there is no part or group '{r}' (parts: {}{})", names.join(", "), if parts.len() > 12 { ", ..." } else { "" }),
            ))
        }
        _ => {
            let all: Vec<&str> = cands.iter().map(|c| c.0.as_str()).collect();
            Err(coded(Code::Param, format!("relation: '{r}' matches {} parts or groups ({}); use a longer path", all.len(), all.join(", "))))
        }
    }
}

fn resolve_relations(descs: &[crate::scene::RelDesc], root: &ExNode, parts: &[Part], declared: &[String]) -> Result<Vec<Relation>> {
    let mut out = Vec::new();
    for d in descs {
        let at = d.at.as_ref().map(|a| format!(" ({a})")).unwrap_or_default();
        let kind = match d.kind.as_str() {
            "contact" => RelKind::Contact,
            "supports" => RelKind::Supports,
            "connects" => RelKind::Connects,
            k => {
                return Err(crate::errors::coded(
                    crate::errors::Code::Param,
                    format!("relation{at}: unknown kind '{k}' (contact, supports, connects)"),
                ));
            }
        };
        let want = if kind == RelKind::Connects { 2 } else { 1 };
        if d.to.len() != want {
            return Err(crate::errors::coded(
                crate::errors::Code::Param,
                format!("relation{at}: '{}' needs {want} target part(s), got {}", d.kind, d.to.len()),
            ));
        }
        let ctx = |e: anyhow::Error| crate::errors::coded(crate::errors::Code::Param, format!("{e}{at}"));
        let part = resolve_ref(&d.part, root, parts, declared).map_err(ctx)?;
        let mut to = Vec::new();
        for t in &d.to {
            to.push(resolve_ref(t, root, parts, declared).map_err(ctx)?);
        }
        out.push(Relation { kind, part_ref: d.part.clone(), part, to_ref: d.to.clone(), to, hard: d.hard, at: d.at.clone() });
    }
    Ok(out)
}

/// Skin weights from the sculpt's parts: every vertex follows the bones of the parts it is made
/// of, blended where parts blend (at least 3 cm).
fn bind_skin(parts: &mut [Part], root: &ExNode, node_rest: &[Mat4], job: PendingSkin) -> Result<()> {
    use rayon::prelude::*;
    let mut nodes = Vec::new();
    flat_nodes(root, &mut nodes);
    let bones_all: Vec<&str> = nodes.iter().filter(|n| n.bone).map(|n| n.name.as_str()).collect();
    let Some(rb) = nodes.iter().find(|n| n.name == job.root) else {
        bail!("{}: skin = '{}': there is no node with that name (bones: {})", job.path, job.root, bones_all.join(", "));
    };
    if !rb.bone {
        bail!("{}: skin = '{}' is not a bone (make the skeleton with bone{{}} or quadruped{{}})", job.path, job.root);
    }
    let mut sub_nodes = Vec::new();
    flat_nodes(rb, &mut sub_nodes);
    let joints: Vec<usize> = sub_nodes.iter().filter(|n| n.bone).map(|n| n.id).collect();
    let jname: HashMap<&str, usize> = sub_nodes.iter().filter(|n| n.bone).enumerate().map(|(i, n)| (n.name.as_str(), i)).collect();
    let names: Vec<&str> = sub_nodes.iter().filter(|n| n.bone).map(|n| n.name.as_str()).collect();
    let lookup = |b: &str, what: &str| -> Result<u16> {
        jname.get(b).map(|&i| i as u16).ok_or_else(|| anyhow::anyhow!("{}: {what} bone '{b}' is not in skeleton '{}' (bones: {})", job.path, job.root, names.join(", ")))
    };
    let default = lookup(job.default_bone.as_deref().unwrap_or(&job.root), "default")?;
    let field = sdf::Field::from_desc(&job.parts, job.noise.as_ref()).with_context(|| job.path.clone())?;
    let mut pj: Vec<(u16, u16)> = Vec::with_capacity(field.parts.len());
    for (i, q) in field.parts.iter().enumerate() {
        let a = match &q.bone {
            Some(b) => lookup(b, &format!("part #{}", i + 1))?,
            None => default,
        };
        let m = match &q.bone_mirror {
            Some(b) => lookup(b, &format!("part #{} (mirrored)", i + 1))?,
            None => default,
        };
        pj.push((a, m));
    }
    let part = &mut parts[job.part];
    for sub in &mut part.subs {
        // cards take the weights of their root; surface vertices their own
        let at: &Vec<Vec3> = if sub.card && sub.anchor.len() == sub.mesh.pos.len() { &sub.anchor } else { &sub.mesh.pos };
        let jw: Vec<([u16; 4], [f32; 4])> = at
            .par_iter()
            .map(|v| {
                let mut acc: Vec<(u16, f32)> = Vec::new();
                for (pi, side, w) in field.part_weights(*v - job.shift, 0.03) {
                    let j = if side { pj[pi].1 } else { pj[pi].0 };
                    match acc.iter_mut().find(|x| x.0 == j) {
                        Some(x) => x.1 += w,
                        None => acc.push((j, w)),
                    }
                }
                if acc.is_empty() {
                    acc.push((default, 1.0));
                }
                acc.sort_by(|a, b| b.1.total_cmp(&a.1));
                acc.truncate(4);
                let sum: f32 = acc.iter().map(|x| x.1).sum();
                let (mut js, mut ws) = ([0u16; 4], [0f32; 4]);
                for (k, (j, w)) in acc.iter().enumerate() {
                    js[k] = *j;
                    ws[k] = w / sum;
                }
                (js, ws)
            })
            .collect();
        sub.joints = jw.iter().map(|x| x.0).collect();
        sub.weights = jw.iter().map(|x| x.1).collect();
    }
    let ibm = joints.iter().map(|&j| node_rest[j].inverse() * part.world).collect();
    part.skin = Some(Skin { root: rb.id, joints, ibm });
    Ok(())
}

pub fn flat_nodes<'a>(n: &'a ExNode, out: &mut Vec<&'a ExNode>) {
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
        let speed = c.speed.map(Vec3::from_array).unwrap_or(Vec3::ZERO);
        clips.push(Clip { name: c.name.clone(), length: c.length, looping: c.looping, speed, times: c.times.clone(), channels });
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
    /// Rest-pose world matrix of every part, then of every node (see `node_rest`).
    pub fn rest(&self) -> Vec<Mat4> {
        self.parts.iter().map(|p| p.world).chain(self.node_rest.iter().copied()).collect()
    }

    /// Index of node `id` in a pose vector.
    pub fn node_slot(&self, id: usize) -> usize {
        self.parts.len() + id
    }

    /// Joint matrices of a skinned part in a pose (None for rigid parts).
    pub fn skin_mats(&self, pi: usize, worlds: &[Mat4]) -> Option<Vec<Mat4>> {
        let sk = self.parts[pi].skin.as_ref()?;
        Some(
            sk.joints
                .iter()
                .zip(&sk.ibm)
                .map(|(&j, ibm)| worlds.get(self.node_slot(j)).copied().unwrap_or(self.node_rest[j]) * *ibm)
                .collect(),
        )
    }

    /// A sub-mesh in world space for a pose (rigid transform, or linear blend skinning).
    pub fn sub_world(&self, pi: usize, s: &Sub, worlds: &[Mat4]) -> Mesh {
        let mut m = s.mesh.clone();
        match self.skin_mats(pi, worlds) {
            None => m.transform(&worlds[pi]),
            Some(js) => {
                for v in 0..m.pos.len() {
                    let (jj, ww) = (s.joints[v], s.weights[v]);
                    let mut mm = Mat4::ZERO;
                    for k in 0..4 {
                        if ww[k] > 0.0 {
                            mm += js[jj[k] as usize] * ww[k];
                        }
                    }
                    m.pos[v] = mm.transform_point3(m.pos[v]);
                    if v < m.nrm.len() {
                        m.nrm[v] = mm.transform_vector3(m.nrm[v]).normalize_or(m.nrm[v]);
                    }
                }
            }
        }
        m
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
        let base = self.parts.len();
        fn go(n: &ExNode, parent: Mat4, c: &Clip, i: usize, j: usize, f: f32, base: usize, out: &mut Vec<Mat4>) {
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
            out[base + n.id] = w;
            for k in &n.children {
                go(k, w, c, i, j, f, base, out);
            }
        }
        go(&self.root, Mat4::IDENTITY, c, i, j, f, base, &mut out);
        out
    }

    /// World-space copy of every closed surface (cards left out): (mesh, material index, part index).
    pub fn world_surfaces(&self) -> Vec<(Mesh, usize, usize)> {
        let worlds = self.rest();
        let mut out = Vec::new();
        for (pi, p) in self.parts.iter().enumerate() {
            for s in p.subs.iter().filter(|s| !s.card) {
                out.push((self.sub_world(pi, s, &worlds), s.mat, pi));
            }
        }
        out
    }

    pub fn world_meshes_with(&self, worlds: &[Mat4]) -> Vec<(Mesh, usize, usize)> {
        let mut out = Vec::new();
        for (pi, p) in self.parts.iter().enumerate() {
            for s in &p.subs {
                out.push((self.sub_world(pi, s, worlds), s.mat, pi));
            }
        }
        out
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.bounds_with(&self.rest())
    }

    pub fn bounds_with(&self, worlds: &[Mat4]) -> Option<(Vec3, Vec3)> {
        self.bounds_of(worlds, true)
    }

    /// Bounds of the closed surfaces only (no cards): where the body stands on the ground
    pub fn solid_bounds(&self) -> Option<(Vec3, Vec3)> {
        self.bounds_of(&self.rest(), false)
    }

    fn bounds_of(&self, worlds: &[Mat4], cards: bool) -> Option<(Vec3, Vec3)> {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let mut any = false;
        for (pi, p) in self.parts.iter().enumerate() {
            for s in &p.subs {
                if s.card && !cards {
                    continue;
                }
                if p.skin.is_some() {
                    let m = self.sub_world(pi, s, worlds);
                    for &i in &m.idx {
                        lo = lo.min(m.pos[i as usize]);
                        hi = hi.max(m.pos[i as usize]);
                        any = true;
                    }
                    continue;
                }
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

    /// Every vertex of the scene in a pose (world space), for tight framing.
    pub fn points_with(&self, worlds: &[Mat4]) -> Vec<Vec3> {
        let mut out = Vec::new();
        for (pi, p) in self.parts.iter().enumerate() {
            for s in &p.subs {
                if p.skin.is_some() {
                    out.extend(self.sub_world(pi, s, worlds).pos);
                } else {
                    out.extend(s.mesh.pos.iter().map(|v| worlds[pi].transform_point3(*v)));
                }
            }
        }
        out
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
