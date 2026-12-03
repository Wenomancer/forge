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
