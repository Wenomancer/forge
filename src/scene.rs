//! Scene description produced by the Luau script (plain data, deserialized with serde).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize, Debug, Clone)]
pub struct SceneDesc {
    pub root: Node,
    #[serde(default)]
    pub materials: Vec<MatDesc>,
    #[serde(default)]
    pub clips: Vec<ClipDesc>,
    /// Knobs the scene declared with `params{}`: range, default and the value used for this build.
    #[serde(default, deserialize_with = "params_map")]
    pub params: BTreeMap<String, ParamDecl>,
    /// Relations between parts, checked on the built geometry (`rel.contact`, `rel.supports`, `rel.connects`)
    #[serde(default)]
    pub relations: Vec<RelDesc>,
    /// Requirements on the result (`constraints{}` or an IR's `constraints`), checked by `ir::constraints`
    #[serde(default)]
    pub constraints: Option<serde_json::Value>,
}

/// A relation the scene declares between parts. `part` and `to` name parts or groups (a name, a path, or
/// the end of a path); a group stands for all the parts in it.
#[derive(Deserialize, Debug, Clone)]
pub struct RelDesc {
    /// contact | supports | connects
    pub kind: String,
    pub part: String,
    #[serde(default)]
    pub to: Vec<String>,
    /// hard (default): `forge build` refuses to export when it fails; soft: a warning only
    #[serde(default = "yes")]
    pub hard: bool,
    /// where it was declared (script line), for messages
    #[serde(default)]
    pub at: Option<String>,
}

fn yes() -> bool {
    true
}

/// One declared knob: a number in [min, max]. `value` is what this build used.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct ParamDecl {
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub describe: Option<String>,
}

/// An empty Lua table arrives as an empty sequence; accept it as an empty map.
fn params_map<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<String, ParamDecl>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    #[allow(dead_code)]
    enum M {
        Map(BTreeMap<String, ParamDecl>),
        Empty(Vec<serde::de::IgnoredAny>),
    }
    Ok(match M::deserialize(d)? {
        M::Map(m) => m,
        M::Empty(_) => BTreeMap::new(),
    })
}

/// Animation clip, already sampled at a fixed rate by the prelude.
#[derive(Deserialize, Debug, Clone)]
pub struct ClipDesc {
    pub name: String,
    pub length: f32,
    #[serde(rename = "loop", default)]
    pub looping: bool,
    /// Ground speed (m/s) of an in-place locomotion clip: the game moves the character this fast,
    /// so planted feet must stand still relative to a ground that moves the other way.
    #[serde(default)]
    pub speed: Option<[f32; 3]>,
    pub times: Vec<f32>,
    pub channels: Vec<ChanDesc>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct ChanDesc {
    pub node: String,
    /// "pos" | "rot" (euler degrees) | "scale"
    pub path: String,
    pub values: Vec<[f32; 3]>,
}

fn d_rough() -> f32 {
    0.6
}
fn d_one() -> f32 {
    1.0
}
fn d_add() -> String {
    "add".into()
}

#[derive(Deserialize, Debug, Clone)]
pub struct MatDesc {
    pub id: f32,
    pub name: String,
    /// sRGB 0..1
    pub color: [f32; 3],
    #[serde(default)]
    pub metal: f32,
    #[serde(default = "d_rough")]
    pub rough: f32,
    /// sRGB 0..1
    #[serde(default)]
    pub emit: [f32; 3],
    #[serde(default = "d_one")]
    pub glow: f32,
    /// A procedural texture multiplied into the base colour (its alpha cuts the surface with `alpha`)
    #[serde(default)]
    pub tex: Option<TexDesc>,
    /// Alpha cutoff: texels below it are holes (glTF alphaMode MASK)
    #[serde(default)]
    pub alpha: Option<f32>,
    /// Both sides of each triangle are seen (cards, leaves)
    #[serde(default)]
    pub double: bool,
}

/// A procedural texture. `hair`: strands from the top edge (v = 0, root) down to their tips, on transparency.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct TexDesc {
    pub kind: String,
    #[serde(default)]
    pub seed: f32,
    /// strands across the card
    #[serde(default = "d_strands")]
    pub strands: f32,
    /// strand width at the root, as a fraction of the card width
    #[serde(default = "d_strand_w")]
    pub width: f32,
    /// sideways waviness, as a fraction of the card width
    #[serde(default)]
    pub wave: f32,
    /// shortest strand, as a fraction of the card length (the longest reaches the tip)
    #[serde(default = "d_short")]
    pub short: f32,
    /// strands draw together towards the tip: 0 straight, 1 meet in the middle
    #[serde(default)]
    pub clump: f32,
    /// brightness spread between strands, 0..1
    #[serde(default = "d_vary")]
    pub vary: f32,
}

fn d_strands() -> f32 {
    90.0
}
fn d_strand_w() -> f32 {
    0.02
}
fn d_short() -> f32 {
    0.55
}
fn d_vary() -> f32 {
    0.35
}

/// A card: a ribbon along a polyline, facing `face`, textured by its material (hair, leaves).
#[derive(Deserialize, Debug, Clone)]
pub struct CardDesc {
    pub pts: Vec<[f32; 3]>,
    /// width at the root and at the tip
    pub w: [f32; 2],
    /// the direction the card's front faces (it turns about its own length to face it as well as it can)
    pub face: [f32; 3],
    #[serde(default)]
    pub mat: Option<f32>,
    /// colour at the root relative to the tip (darker roots read as depth), 0..1
    #[serde(default = "d_one")]
    pub shade: f32,
    /// colour multiplier of this card (linear), on top of its material's colour
    #[serde(default)]
    pub tint: Option<[f32; 3]>,
    /// shading normal (fur shades like the skin under it); default: the card's own facing
    #[serde(default)]
    pub nrm: Option<[f32; 3]>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Xform {
    pub pos: [f32; 3],
    /// Degrees, applied X then Y then Z (world axes).
    pub rot: [f32; 3],
    pub scale: [f32; 3],
    /// Optional: local +Y axis is aligned to this direction (applied before `rot`).
    #[serde(default)]
    pub align: Option<[f32; 3]>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Node {
    #[serde(default)]
    pub name: Option<String>,
    pub t: Xform,
    pub geo: Geo,
    #[serde(default)]
    pub children: Vec<Node>,
    #[serde(default)]
    pub mat: Option<f32>,
    #[serde(default)]
    pub pivot: Option<String>,
    #[serde(default)]
    pub flat: bool,
    /// false: this node and everything under it gets no collision piece in `forge pack`
    #[serde(default)]
    pub collide: Option<bool>,
    /// "auto" (default) | "box" | "cyl" | "sphere" | "none"
    #[serde(default)]
    pub uv: Option<String>,
    /// metres per texture repeat (default 1)
    #[serde(default)]
    pub uvscale: Option<f32>,
    /// A skeleton joint (glTF skin joint)
    #[serde(default)]
    pub bone: bool,
    /// A foot contact marker (checked for sliding / sinking / floating in clips)
    #[serde(default)]
    pub contact: bool,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Geo {
    Group,
    Box {
        size: [f32; 3],
        bevel: f32,
        bseg: f32,
        /// one flat 45° cut on every edge, this wide along each face (0 = none)
        #[serde(default)]
        chamfer: f32,
    },
    Cyl {
        r1: f32,
        r2: f32,
        h: f32,
        seg: f32,
        bevel: f32,
        bseg: f32,
    },
    Sphere {
        r: f32,
        seg: f32,
    },
    Capsule {
        r: f32,
        h: f32,
        seg: f32,
    },
    Torus {
        major: f32,
        minor: f32,
        seg: f32,
        rseg: f32,
    },
    Lathe {
        pts: Vec<[f32; 2]>,
        seg: f32,
        smooth: f32,
        closed: bool,
    },
    Extrude {
        pts: Vec<[f32; 2]>,
        depth: f32,
        bevel: f32,
        bseg: f32,
        smooth: f32,
    },
    Tube {
        path: Vec<[f32; 3]>,
        radii: Vec<f32>,
        seg: f32,
        caps: bool,
        smooth: f32,
    },
    Plane {
        size: [f32; 2],
        div: f32,
    },
    Sculpt {
        voxel: f32,
        parts: Vec<SdfDesc>,
        #[serde(default)]
        refine: f32,
        #[serde(default)]
        tris: f32,
        #[serde(default)]
        noise: Option<NoiseDesc>,
        /// Ambient occlusion baked into vertex colours: strength 0..1 and reach in metres
        #[serde(default)]
        ao: Option<AoDesc>,
        /// Name of the root bone of the skeleton that deforms this sculpt
        #[serde(default)]
        skin: Option<String>,
        /// Bone for parts without their own `bone`
        #[serde(default)]
        bone: Option<String>,
        /// Cards (hair, fur tufts) carried by the sculpt: skinned like the surface under their roots
        #[serde(default)]
        cards: Vec<CardDesc>,
        /// Short fur cards grown over the surface
        #[serde(default)]
        fur: Option<FurDesc>,
    },
}

impl Geo {
    pub fn kind(&self) -> &'static str {
        match self {
            Geo::Group => "group",
            Geo::Box { .. } => "box",
            Geo::Cyl { .. } => "cyl",
            Geo::Sphere { .. } => "sphere",
            Geo::Capsule { .. } => "capsule",
            Geo::Torus { .. } => "torus",
            Geo::Lathe { .. } => "lathe",
            Geo::Extrude { .. } => "extrude",
            Geo::Tube { .. } => "tube",
            Geo::Plane { .. } => "plane",
            Geo::Sculpt { .. } => "sculpt",
        }
    }
}

#[derive(Deserialize, Debug, Clone)]
pub struct SdfDesc {
    pub shape: String,
    #[serde(default)]
    pub pos: [f32; 3],
    #[serde(default)]
    pub rot: [f32; 3],
    #[serde(default)]
    pub r: f32,
    #[serde(default)]
    pub r2: f32,
    /// box: full size; ellipsoid: radii
    #[serde(default)]
    pub size: [f32; 3],
    #[serde(default)]
    pub a: [f32; 3],
    #[serde(default)]
    pub b: [f32; 3],
    #[serde(default)]
    pub round: f32,
    #[serde(default = "d_add")]
    pub op: String,
    #[serde(default)]
    pub blend: f32,
    #[serde(default)]
    pub mat: Option<f32>,
    #[serde(default)]
    pub mirror: Option<String>,
    /// Skeleton bone that moves this part (skinned sculpts); mirrored parts swap _L/_R
    #[serde(default)]
    pub bone: Option<String>,
    #[serde(default)]
    pub noise: Option<NoiseDesc>,
}

/// Fur grown over a sculpt's surface (see fur.rs)
#[derive(Deserialize, Debug, Clone)]
pub struct FurDesc {
    /// the cards' material (textured, e.g. mat{ tex = { kind = "hair" } })
    pub mat: f32,
    /// number of cards (a draft grows a sixth)
    pub count: f32,
    /// card length range (m)
    pub len: [f32; 2],
    /// width at the root and at the tip (m)
    pub w: [f32; 2],
    /// the direction the fur is combed towards (laid into the surface)
    pub comb: [f32; 3],
    /// 0 lies on the surface, 1 stands straight out
    pub lift: f32,
    /// random turn of each card about its length (radians) away from standing across the surface
    pub twist: f32,
    /// surface materials that grow fur (empty: all)
    #[serde(default)]
    pub on: Vec<f32>,
    #[serde(default)]
    pub seed: f32,
    /// root colour relative to the tip
    pub shade: f32,
}

#[derive(Deserialize, Debug, Clone, Copy)]
pub struct AoDesc {
    pub strength: f32,
    pub reach: f32,
}

/// Surface displacement for sculpt parts (or a whole sculpt).
#[derive(Deserialize, Debug, Clone)]
pub struct NoiseDesc {
    /// displacement amplitude (m)
    pub amp: f32,
    /// feature size (m)
    pub size: f32,
    /// "bumps" | "ridged" | "strands"
    pub kind: String,
    pub octaves: f32,
    pub seed: f32,
}
