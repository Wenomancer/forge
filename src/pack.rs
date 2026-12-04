//! The game-ready pack (`forge pack`): the built asset as a folder a game can take as it is.
//!
//! - `<name>_LOD0.glb`: the parts merged by material into one node and one mesh with a primitive per
//!   material, so draw calls = materials (the guide's house: 127 parts, 6 draw calls). An animated asset is
//!   merged per anchor instead: the root and every node an animation moves keep a node, each with the parts
//!   that move with it (the chest: 37 parts, 12 draw calls, its clips intact). A face that a closed part of
//!   the same anchor covers is left out (`faces`): sample points spread over it, pushed `FLUSH` out, all lie
//!   inside the other part (winding number), so no camera can see it (the house: 550 of 1520 triangles).
//! - `<name>_LOD1.glb`, ...: each level aims at a fraction of LOD0's triangles. The asset is made again with
//!   its sculpts, fur and round primitives at that share of their triangles (UVs made fresh, so kept). Then
//!   `plan` decides per part (`Keep`): thin parts lying on thick ones become cards (their outer faces only,
//!   at most `CARD_DEPTH` proud), thinnest first; then the thinnest details are dropped, a whole thickness
//!   class at a time so symmetric facades stay symmetric, and a card goes with what it lies on. What a level
//!   drew as a card or dropped stays so below it. Every level's silhouette is measured against LOD0 (mask
//!   overlap from three views); a level that would fall under `MIN_IOU` gets its last step back. A level
//!   that would keep more than `LOD_STEP` of the level above is not made, nor any after it (a note says
//!   why, and a scene's `lod_levels` constraint reports the shortfall as a soft warning).
//! - `<name>_collision.glb`: convex pieces a player meets. A part thick enough to stop one is its own piece if
//!   convex, else the hull of its extreme points, cut in two along its longest side while it fills too little
//!   of its hull (a tree trunk with its branches). Thin parts lying on those pieces (frames, timber) get none;
//!   other thin parts that touch share one hull (a table, a fence, a railing). Neighbouring pieces then merge
//!   while the hull of the pair holds both and fills only shallow gaps (wall courses: yes; the space under a
//!   balcony: no); a piece inside another one is left out, and `collide = false` parts get none. Nodes are
//!   named for Godot's `-convcolonly` import hint (each becomes a static convex shape); elsewhere they are
//!   plain meshes. Pieces are in the rest pose.
//! - `thumbnail.png`, `preview.png` (every level and the collision side by side), the source (the
//!   normalized IR, or the scene), `asset.json` (metadata), `quality.json` (the full check report) and
//!   `LICENSE.txt`.
//!
//! A skinned asset keeps its hierarchy (bones, weights): LOD0 is the built asset as it is, no lower levels.

use crate::build::{Built, ExNode, Material, Part, Sub, Texture};
use crate::mesh::Mesh;
use crate::query::Solid;
use crate::render::{self, Renderer};
use anyhow::{Context, Result};
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use image::RgbaImage;
use serde_json::{Value, json};
use std::path::Path;

pub struct Opts {
    /// levels of detail, LOD0 included
    pub lods: usize,
    /// triangle targets of LOD1, LOD2, ... as fractions of LOD0's triangles
    pub ratios: Vec<f32>,
    pub collision: bool,
    /// recorded in asset.json and LICENSE.txt
    pub license: Option<String>,
}

pub struct Source<'a> {
    pub path: &'a Path,
    pub text: &'a str,
    /// set when the file is an IR document
    pub ir: Option<&'a crate::ir::Ir>,
    /// knob values from the command line (scenes only)
    pub params: &'a serde_json::Map<String, Value>,
}

/// Thinnest part (m) that gets a collision piece: frames, timber and railing members are thinner.
const COLLIDE_MIN: f32 = 0.25;
/// A part's own mesh is its collision piece when it is convex and has at most this many triangles
/// (Unity's convex mesh colliders take up to 255); otherwise its hull or convex pieces are.
const HULL_MAX_TRIS: usize = 250;
/// A non-convex part is cut into convex pieces while it fills less than this share of a piece ...
const MIN_FILL: f32 = 0.6;
/// ... at most this many cuts deep (8 pieces)
const CUT_DEPTH: u32 = 3;
/// grid points per side for the fill measure
const FILL_GRID: usize = 6;
/// Directions whose extreme points make a hull (at most 2 * 64 - 4 = 124 triangles).
const HULL_DIRS: usize = 64;
/// A piece this close to being inside another one (m) is left out.
const INSIDE_TOL: f32 = 0.05;
/// A thin part whose every point is this close to a thick part's piece is covered by it (frames, timber).
const COVER_TOL: f32 = 0.1;
/// Thin parts whose boxes are this close touch: they share one hull.
const TOUCH: f32 = 0.003;
/// Neighbouring pieces (boxes this close) merge when the hull of the pair only fills gaps shallower than
/// MERGE_DEPTH: grooves between the stones of a wall, a plinth's ledge; never the space under a balcony or
/// beside a chimney, where a player could stand.
const MERGE_GAP: f32 = 0.05;
const MERGE_DEPTH: f32 = 0.15;
/// The hull of a merged pair must hold both pieces to this much, about a character controller's skin width (past
/// 64 corners it is made of extreme points along fixed directions, which can cut a corner, or miss a small part
/// sticking out of a big one: a bracket off a wall).
const MERGE_COVER: f32 = 0.05;
/// The grid that measures how deep those gaps are: at most MERGE_DEPTH apart, 6..32 points a side.
const MERGE_GRID: (usize, usize) = (6, 32);
/// A lower level keeps at least this much of LOD0's silhouette (intersection over union of the masks).
const MIN_IOU: f32 = 0.9;
/// A level is made only while it keeps at most this share of the level above's triangles (else it is a near copy).
const LOD_STEP: f32 = 0.75;
/// A face is covered when the space this far in front of it lies inside another part (2 mm).
const FLUSH: f32 = 0.002;
/// Spacing of the points a face is tested at.
const FLUSH_STEP: f32 = 0.15;
/// A part lying on others is drawn as a card at a distance when it stands at most this far out of them.
const CARD_DEPTH: f32 = 0.1;
/// A face rests on a part when this share of the points in front of it lie inside that part (a beam whose ends
/// reach past a wall's corners still lies on the wall).
const REST: f32 = 0.6;
/// Details thicker than this (m, and than 6 % of the asset's largest size) are never dropped.
const DROP_MAX: f32 = 0.5;
const MASK: u32 = 160;
const TILE: u32 = 420;
const VIEWS: [&str; 3] = ["front", "side", "iso"];

/// A part's thickness: the middle one of its three extents in its own frame (a window bar, a baluster,
/// a beam: thin; a wall, a roof slab, a pane of glass: not).
fn thickness(p: &Part) -> f32 {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for s in &p.subs {
        if let Some((a, b)) = s.mesh.bounds() {
            lo = lo.min(a);
            hi = hi.max(b);
        }
    }
    if lo.x > hi.x {
        return 0.0;
    }
    let m = Mat3::from_mat4(p.world);
    let e = hi - lo;
    let mut d = [e.x * m.x_axis.length(), e.y * m.y_axis.length(), e.z * m.z_axis.length()];
    d.sort_by(|a, b| a.total_cmp(b));
    d[1]
}

fn part_tris(p: &Part) -> usize {
    p.subs.iter().map(|s| s.mesh.tri_count()).sum()
}

fn textures(b: &Built) -> Vec<Texture> {
    b.textures.iter().map(|t| Texture { name: t.name.clone(), w: t.w, h: t.h, rgba: t.rgba.clone(), cut: t.cut }).collect()
}

/// One mesh from several, attributes kept where any of them has them (missing ones padded neutral).
fn concat(ms: &[Mesh]) -> Mesh {
    let uv = ms.iter().any(|m| m.has_uv());
    let col = ms.iter().any(|m| m.has_col());
    let mut out = Mesh::default();
    for m in ms {
        let base = out.pos.len() as u32;
        let n = m.pos.len();
        out.pos.extend_from_slice(&m.pos);
        if m.nrm.len() == n {
            out.nrm.extend_from_slice(&m.nrm);
        } else {
            out.nrm.extend(std::iter::repeat_n(Vec3::Y, n));
        }
        if uv {
            if m.has_uv() {
                out.uv.extend_from_slice(&m.uv);
            } else {
                out.uv.extend(std::iter::repeat_n(Vec2::ZERO, n));
            }
        }
        if col {
            if m.has_col() {
                out.col.extend_from_slice(&m.col);
            } else {
                out.col.extend(std::iter::repeat_n(Vec3::ONE, n));
            }
        }
        out.idx.extend(m.idx.iter().map(|i| i + base));
    }
    out
}

/// A one-node asset: the kept parts in world space, one primitive per material (cards apart).
fn merged(b: &Built, f: &Faces, keep: &[Keep], name: &str) -> Built {
    let worlds = b.rest();
    let mut keys: Vec<(usize, bool)> = Vec::new();
    let mut groups: Vec<Vec<Mesh>> = Vec::new();
    for (pi, p) in b.parts.iter().enumerate() {
        if keep[pi] == Keep::Drop {
            continue;
        }
        for (si, s) in p.subs.iter().enumerate().filter(|(_, s)| !s.mesh.idx.is_empty()) {
            let m = f.cut(pi, si, keep, b.sub_world(pi, s, &worlds));
            if m.idx.is_empty() {
                continue;
            }
            let k = (s.mat, s.card);
            let i = match keys.iter().position(|x| *x == k) {
                Some(i) => i,
                None => {
                    keys.push(k);
                    groups.push(Vec::new());
                    keys.len() - 1
                }
            };
            groups[i].push(m);
        }
    }
    let subs: Vec<Sub> = keys
        .iter()
        .zip(&groups)
        .map(|(&(mat, card), ms)| {
            let mut s = Sub::new(concat(ms), mat);
            s.card = card;
            s
        })
        .collect();
    // the node keeps the asset's name in every level (engines match levels by node name); the file says which level
    single(b, name, vec![Part { name: b.name.clone(), path: b.name.clone(), kind: "merged", world: Mat4::IDENTITY, subs, skin: None, collide: true }], false)
}

/// An animated (rigid) asset with its parts merged per anchor and material. The anchors are the root and
/// every node an animation moves; a part joins its nearest anchor (itself or above) in that anchor's own
/// frame. The nodes between the root and the moving ones stay, with their transforms; every other node goes.
fn anchored(b: &Built, f: &Faces, keep: &[Keep], name: &str) -> Built {
    use crate::build::{Channel, Clip};
    use std::collections::{BTreeMap, HashMap, HashSet};
    let moving: HashSet<usize> = b.clips.iter().flat_map(|c| c.channels.iter().map(|ch| ch.node)).collect();
    // a node stays when it moves or something below it does
    fn stays(n: &ExNode, moving: &HashSet<usize>, out: &mut [bool]) -> bool {
        let mut s = moving.contains(&n.id);
        for c in &n.children {
            s |= stays(c, moving, out);
        }
        out[n.id] = s;
        s
    }
    let mut stay = vec![false; b.node_rest.len()];
    stays(&b.root, &moving, &mut stay);
    stay[b.root.id] = true;
    // each part's anchor
    fn assign(n: &ExNode, anchor: usize, moving: &HashSet<usize>, out: &mut Vec<(usize, usize)>) {
        let a = if moving.contains(&n.id) { n.id } else { anchor };
        if let Some(p) = n.part {
            out.push((a, p));
        }
        for c in &n.children {
            assign(c, a, moving, out);
        }
    }
    let mut owned = Vec::new();
    assign(&b.root, b.root.id, &moving, &mut owned);
    let worlds = b.rest();
    let mut groups: BTreeMap<usize, Vec<((usize, bool), Vec<Mesh>)>> = BTreeMap::new();
    for (a, pi) in owned {
        if keep[pi] == Keep::Drop {
            continue;
        }
        let to_anchor = b.node_rest[a].inverse();
        let g = groups.entry(a).or_default();
        for (si, s) in b.parts[pi].subs.iter().enumerate().filter(|(_, s)| !s.mesh.idx.is_empty()) {
            let mut m = f.cut(pi, si, keep, b.sub_world(pi, s, &worlds));
            if m.idx.is_empty() {
                continue;
            }
            m.transform(&to_anchor);
            let k = (s.mat, s.card);
            match g.iter_mut().find(|(x, _)| *x == k) {
                Some((_, v)) => v.push(m),
                None => g.push((k, vec![m])),
            }
        }
    }
    struct Out<'a> {
        b: &'a Built,
        stay: Vec<bool>,
        groups: BTreeMap<usize, Vec<((usize, bool), Vec<Mesh>)>>,
        parts: Vec<Part>,
        rest: Vec<Mat4>,
        ids: HashMap<usize, usize>,
    }
    fn copy(n: &ExNode, o: &mut Out) -> ExNode {
        let id = o.rest.len();
        o.rest.push(o.b.node_rest[n.id]);
        o.ids.insert(n.id, id);
        let part = o.groups.remove(&n.id).map(|g| {
            let subs = g
                .into_iter()
                .map(|((mat, card), ms)| {
                    let mut s = Sub::new(concat(&ms), mat);
                    s.card = card;
                    s
                })
                .collect();
            o.parts.push(Part { name: n.name.clone(), path: n.path.clone(), kind: "merged", world: o.b.node_rest[n.id], subs, skin: None, collide: true });
            o.parts.len() - 1
        });
        let kids: Vec<&ExNode> = n.children.iter().filter(|c| o.stay[c.id]).collect();
        let children = kids.into_iter().map(|c| copy(c, o)).collect();
        ExNode { id, name: n.name.clone(), path: n.path.clone(), align: n.align, t: n.t, r: n.r, s: n.s, part, bone: false, contact: n.contact, children }
    }
    let mut o = Out { b, stay, groups, parts: Vec::new(), rest: Vec::new(), ids: HashMap::new() };
    let root = copy(&b.root, &mut o);
    let clips = b
        .clips
        .iter()
        .map(|c| Clip {
            name: c.name.clone(),
            length: c.length,
            looping: c.looping,
            speed: c.speed,
            times: c.times.clone(),
            channels: c
                .channels
                .iter()
                .map(|ch| Channel { node: o.ids[&ch.node], node_name: ch.node_name.clone(), path: ch.path, vecs: ch.vecs.clone(), quats: ch.quats.clone() })
                .collect(),
        })
        .collect();
    Built {
        name: name.to_string(),
        parts: o.parts,
        relations: Vec::new(),
        constraints: None,
        root,
        mats: b.mats.clone(),
        textures: textures(b),
        notes: Vec::new(),
        clips,
        node_rest: o.rest,
    }
}

/// A level of the pack: static assets as one node, animated ones per anchor.
fn level(b: &Built, f: &Faces, keep: &[Keep], name: &str) -> Built {
    if b.clips.is_empty() { merged(b, f, keep, name) } else { anchored(b, f, keep, name) }
}

/// A built asset named `name` from ready parts: one node per part under a root group named `name`, or the one
/// part itself as the root (with its own name) unless `group`.
fn single(b: &Built, name: &str, parts: Vec<Part>, group: bool) -> Built {
    let node = |id: usize, name: &str, part: Option<usize>| ExNode {
        id,
        name: name.to_string(),
        path: name.to_string(),
        align: Quat::IDENTITY,
        t: Vec3::ZERO,
        r: Quat::IDENTITY,
        s: Vec3::ONE,
        part,
        bone: false,
        contact: false,
        children: Vec::new(),
    };
    let root = if parts.len() == 1 && !group {
        node(0, &parts[0].name, Some(0))
    } else {
        let mut r = node(0, name, None);
        r.children = parts.iter().enumerate().map(|(i, p)| node(i + 1, &p.name, Some(i))).collect();
        r
    };
    let nodes = if parts.len() == 1 && !group { 1 } else { parts.len() + 1 };
    Built {
        name: name.to_string(),
        parts,
        relations: Vec::new(),
        constraints: None,
        root,
        mats: b.mats.clone(),
        textures: textures(b),
        notes: Vec::new(),
        clips: Vec::new(),
        node_rest: vec![Mat4::IDENTITY; nodes],
    }
}

/// The asset from the three views on a transparent background, framed on `frame` (LOD0's bounds).
fn views(rd: &Renderer, b: &Built, frame: (Vec3, Vec3)) -> Result<Vec<RgbaImage>> {
    let sc = rd.upload_with(b, &b.rest(), Some(frame));
    let o = render::Opts { mode: 0, wire: false, grid: false, exposure: 1.0, transparent: Some(0.0), light: None };
    VIEWS
        .iter()
        .map(|v| {
            let cam = render::named_view(v, frame.0, frame.1, 1.0)?.cam;
            rd.render(&sc, &cam, MASK, MASK, &o)
        })
        .collect()
}

/// Silhouette: intersection over union of the covered pixels, the smallest over the views.
fn iou(a: &[RgbaImage], b: &[RgbaImage]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| {
            let (mut i, mut u) = (0usize, 0usize);
            for (p, q) in x.pixels().zip(y.pixels()) {
                let (p, q) = (p[3] > 127, q[3] > 127);
                i += (p && q) as usize;
                u += (p || q) as usize;
            }
            if u == 0 { 1.0 } else { i as f32 / u as f32 }
        })
        .fold(1.0, f32::min)
}

/// Picture difference: mean colour difference (0..1) over the pixels either image covers, the largest over the views.
fn look_diff(a: &[RgbaImage], b: &[RgbaImage]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| {
            let (mut sum, mut n) = (0.0f64, 0usize);
            for (p, q) in x.pixels().zip(y.pixels()) {
                if p[3] > 127 || q[3] > 127 {
                    let c = |k: usize, px: &image::Rgba<u8>| px[k] as f64 * px[3] as f64 / 255.0;
                    sum += (0..3).map(|k| (c(k, p) - c(k, q)).abs()).sum::<f64>() / (3.0 * 255.0);
                    n += 1;
                }
            }
            if n == 0 { 0.0 } else { (sum / n as f64) as f32 }
        })
        .fold(0.0, f32::max)
}

/// A preview tile: the 3/4 view on the studio background, framed on `frame`.
fn tile(rd: &Renderer, b: &Built, frame: (Vec3, Vec3), mode: u32) -> Result<RgbaImage> {
    let sc = rd.upload_with(b, &b.rest(), Some(frame));
    let cam = render::named_view("iso", frame.0, frame.1, 1.0)?.cam;
    let big = rd.render(&sc, &cam, 2 * TILE, 2 * TILE, &render::Opts { mode, wire: false, grid: true, exposure: 1.0, transparent: None, light: None })?;
    Ok(image::imageops::resize(&big, TILE, TILE, image::imageops::FilterType::Triangle))
}

/// f32 as JSON in its shortest form (0.16, not 0.1599999964237213), rounded to `places`.
fn num(x: f32, places: i32) -> Value {
    let p = 10f64.powi(places);
    json!(((x as f64) * p).round() / p)
}

/// A card goes with what it lies on (it would float): returns the cards that went.
fn unsupported(f: &Faces, keep: &mut [Keep]) -> Vec<usize> {
    let mut gone = Vec::new();
    loop {
        let before = gone.len();
        for p in 0..keep.len() {
            if keep[p] == Keep::Card && f.card[p].as_ref().is_some_and(|c| c.on.iter().any(|&o| keep[o] == Keep::Drop)) {
                keep[p] = Keep::Drop;
                gone.push(p);
            }
        }
        if gone.len() == before {
            return gone;
        }
    }
}

/// Parts grouped by thickness (within 1 mm), thinnest first.
fn classes(b: &Built, mut ps: Vec<usize>) -> Vec<Vec<usize>> {
    let th: Vec<f32> = ps.iter().map(|&p| thickness(&b.parts[p])).collect();
    let mut order: Vec<usize> = (0..ps.len()).collect();
    order.sort_by(|&x, &y| th[x].total_cmp(&th[y]).then(ps[x].cmp(&ps[y])));
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut t0 = f32::MIN;
    for i in order {
        if out.is_empty() || th[i] - t0 > 0.001 {
            out.push(Vec::new());
            t0 = th[i];
        }
        out.last_mut().unwrap().push(ps[i]);
    }
    ps.clear();
    out
}

/// What a level draws of each part to land under `target` triangles: the thinnest parts lying flat on others
/// become cards first, a thickness class at a time (symmetric facades stay symmetric); then the thinnest classes
/// go, those with whole parts before those of cards only, while thinner than `max_drop`, never the last parts
/// standing. `was`: the level above's
/// choice (what it drew as a card or left out is not drawn whole again). Returns the choice and the dropped
/// classes in order, each part with what it was before (to give back).
fn plan(b: &Built, f: &Faces, target: usize, max_drop: f32, was: Option<&[Keep]>) -> (Vec<Keep>, Vec<Vec<(usize, Keep)>>) {
    let n = b.parts.len();
    let mut keep = vec![Keep::Whole; n];
    if let Some(w) = was {
        for p in 0..n {
            keep[p] = match w[p] {
                Keep::Whole => Keep::Whole,
                Keep::Card if f.card[p].is_some() => Keep::Card,
                _ => Keep::Drop,
            };
        }
        unsupported(f, &mut keep);
    }
    for class in classes(b, (0..n).filter(|&p| keep[p] == Keep::Whole && f.card[p].is_some()).collect()) {
        if f.tris(b, &keep) <= target {
            break;
        }
        for p in class {
            if f.card[p].as_ref().is_some_and(|c| c.on.iter().all(|&o| keep[o] != Keep::Drop)) {
                keep[p] = Keep::Card;
            }
        }
    }
    // whole details go before cards (a card shows a part's whole face for two triangles); a thickness class goes
    // as one, its cards with it
    let mut dropped = Vec::new();
    let (wholes, cards): (Vec<Vec<usize>>, Vec<Vec<usize>>) = classes(b, (0..n).filter(|&p| keep[p] != Keep::Drop && part_tris(&b.parts[p]) > 0).collect())
        .into_iter()
        .partition(|c| c.iter().any(|&p| keep[p] == Keep::Whole));
    for list in [wholes, cards] {
        for class in list {
            if f.tris(b, &keep) <= target || thickness(&b.parts[class[0]]) > max_drop {
                break;
            }
            if class.len() == keep.iter().filter(|k| **k != Keep::Drop).count() {
                break;
            }
            let mut gave: Vec<(usize, Keep)> = class.iter().map(|&p| (p, keep[p])).collect();
            for &p in &class {
                keep[p] = Keep::Drop;
            }
            gave.extend(unsupported(f, &mut keep).into_iter().map(|p| (p, Keep::Card)));
            dropped.push(gave);
        }
    }
    (keep, dropped)
}

fn is_convex(m: &Mesh) -> bool {
    let (lo, hi) = match m.bounds() {
        Some(x) => x,
        None => return false,
    };
    let eps = 1e-4 * (hi - lo).length() + 1e-6;
    m.idx.chunks_exact(3).all(|t| {
        let (a, b, c) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
        let n = (b - a).cross(c - a);
        if n.length_squared() < 1e-20 {
            return true;
        }
        let n = n.normalize();
        m.pos.iter().all(|p| n.dot(*p - a) <= eps)
    })
}

/// The box of a part in its own frame, placed in the world: 8 corners, 12 outward triangles.
fn oriented_box(p: &Part) -> Mesh {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for s in p.subs.iter().filter(|s| !s.card) {
        if let Some((a, b)) = s.mesh.bounds() {
            lo = lo.min(a);
            hi = hi.max(b);
        }
    }
    let mut m = Mesh::default();
    for k in 0..8 {
        let c = Vec3::new(if k & 1 == 0 { lo.x } else { hi.x }, if k & 2 == 0 { lo.y } else { hi.y }, if k & 4 == 0 { lo.z } else { hi.z });
        m.pos.push(p.world.transform_point3(c));
        m.nrm.push(Vec3::Y);
    }
    // faces as corner quads (bit 0 = x, 1 = y, 2 = z), counter-clockwise seen from outside
    for q in [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]] {
        m.quad(q[0], q[1], q[2], q[3]);
    }
    if Mat3::from_mat4(p.world).determinant() < 0.0 {
        m.flip_winding();
    }
    m
}

/// Directions for the hull's extreme points: a Fibonacci sphere.
fn directions(n: usize) -> Vec<Vec3> {
    let ga = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..n)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let a = ga * i as f32;
            Vec3::new(r * a.cos(), y, r * a.sin())
        })
        .collect()
}

/// The convex hull of the points farthest along `HULL_DIRS` directions (every one of them is on the true
/// hull, so the piece sits just inside the shape): a closed mesh, faces wound outward, at most
/// 2 * HULL_DIRS - 4 triangles. None when the points are flat or too few.
fn hull(points: &[Vec3]) -> Option<Mesh> {
    let mut pts: Vec<glam::DVec3> = Vec::new();
    for d in directions(HULL_DIRS) {
        let p = points.iter().copied().max_by(|a, b| d.dot(*a).total_cmp(&d.dot(*b)))?.as_dvec3();
        if !pts.iter().any(|q| q.distance_squared(p) < 1e-12) {
            pts.push(p);
        }
    }
    hull_of(pts)
}

/// The exact convex hull when the points have at most HULL_DIRS distinct positions (boxes, wedges, low-poly
/// parts: it holds every point), else `hull`.
fn hull_all(points: &[Vec3]) -> Option<Mesh> {
    let mut pts: Vec<glam::DVec3> = Vec::new();
    for p in points {
        let p = p.as_dvec3();
        if !pts.iter().any(|q| q.distance_squared(p) < 1e-12) {
            if pts.len() == HULL_DIRS {
                return hull(points);
            }
            pts.push(p);
        }
    }
    hull_of(pts)
}

/// The convex hull of a few distinct points (every supporting plane through three of them).
fn hull_of(pts: Vec<glam::DVec3>) -> Option<Mesh> {
    use glam::DVec3;
    let (lo, hi) = pts.iter().fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(l, h), p| (l.min(*p), h.max(*p)));
    let size = (hi - lo).length();
    if pts.len() < 4 || size < 1e-6 {
        return None;
    }
    // on a plane: closer than this (points made equal by the primitives are equal to ~1e-16)
    let eps = 1e-9 * size;
    // every supporting plane through three of the points, once per set of points on it
    let mut faces: Vec<(DVec3, Vec<usize>)> = Vec::new();
    let n = pts.len();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let c = (pts[j] - pts[i]).cross(pts[k] - pts[i]);
                if c.length() < 1e-9 * size * size {
                    continue;
                }
                let nrm = c.normalize();
                let d = nrm.dot(pts[i]);
                let (mut above, mut below) = (false, false);
                let mut on = Vec::new();
                for (qi, q) in pts.iter().enumerate() {
                    let s = nrm.dot(*q) - d;
                    above |= s > eps;
                    below |= s < -eps;
                    if above && below {
                        break;
                    }
                    if s.abs() <= eps {
                        on.push(qi);
                    }
                }
                if above && below {
                    continue;
                }
                if !faces.iter().any(|(_, o)| *o == on) {
                    faces.push((if above { -nrm } else { nrm }, on));
                }
            }
        }
    }
    if faces.len() < 4 {
        return None;
    }
    // each face: the corners of its points (counter-clockwise seen from outside), as a fan
    let mut m = Mesh::default();
    for (nn, on) in &faces {
        let u = nn.any_orthonormal_vector();
        let v = nn.cross(u);
        let ring = corners(on.iter().map(|&q| (glam::DVec2::new(pts[q].dot(u), pts[q].dot(v)), pts[q])).collect(), 1e-12 * size * size);
        if ring.len() < 3 {
            continue;
        }
        let base = m.pos.len() as u32;
        for q in &ring {
            m.pos.push(q.as_vec3());
            m.nrm.push(nn.as_vec3());
        }
        for t in 1..ring.len() - 1 {
            m.idx.extend_from_slice(&[base, base + t as u32, base + t as u32 + 1]);
        }
    }
    Some(m)
}

/// How much of a convex piece the shape fills: the share of a grid of points inside the piece that are
/// inside the shape.
fn fill(piece: &Mesh, shape: &Solid) -> f32 {
    let Some((lo, hi)) = piece.bounds() else { return 1.0 };
    let planes: Vec<(Vec3, f32)> = piece
        .idx
        .chunks_exact(3)
        .filter_map(|t| {
            let (a, b, c) = (piece.pos[t[0] as usize], piece.pos[t[1] as usize], piece.pos[t[2] as usize]);
            let n = (b - a).cross(c - a);
            (n.length_squared() > 1e-20).then(|| (n.normalize(), n.normalize().dot(a)))
        })
        .collect();
    let g = FILL_GRID;
    let (mut inside, mut solid) = (0usize, 0usize);
    for i in 0..g {
        for j in 0..g {
            for k in 0..g {
                let f = |n: usize| (n as f32 + 0.5) / g as f32;
                let p = lo + (hi - lo) * Vec3::new(f(i), f(j), f(k));
                if planes.iter().all(|(n, d)| n.dot(p) <= *d) {
                    inside += 1;
                    solid += shape.contains(p) as usize;
                }
            }
        }
    }
    if inside < 8 { 1.0 } else { solid as f32 / inside as f32 }
}

/// Convex pieces that follow a shape (an approximate convex decomposition): the hull of `pts`, or, when
/// the shape fills too little of it, the pieces of its two halves along the longest side (cut at the
/// middle point, the halves overlapping a little so no gap opens), at most `depth` cuts deep.
fn pieces(pts: &[Vec3], shape: &Solid, depth: u32) -> Vec<Mesh> {
    let Some(h) = hull(pts) else { return Vec::new() };
    if depth == 0 || pts.len() < 32 || fill(&h, shape) >= MIN_FILL {
        return vec![h];
    }
    let (lo, hi) = pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(l, h), p| (l.min(*p), h.max(*p)));
    let e = hi - lo;
    let ax = if e.x >= e.y && e.x >= e.z { 0 } else if e.y >= e.z { 1 } else { 2 };
    let mut c: Vec<f32> = pts.iter().map(|p| p[ax]).collect();
    c.sort_by(|a, b| a.total_cmp(b));
    let mid = c[c.len() / 2];
    let lap = 0.02 * e[ax];
    let a: Vec<Vec3> = pts.iter().copied().filter(|p| p[ax] <= mid + lap).collect();
    let b: Vec<Vec3> = pts.iter().copied().filter(|p| p[ax] >= mid - lap).collect();
    if a.len() == pts.len() || b.len() == pts.len() {
        return vec![h];
    }
    let mut out = pieces(&a, shape, depth - 1);
    out.extend(pieces(&b, shape, depth - 1));
    out
}

/// The corners of a set of points in a plane (2D convex hull, Andrew's monotone chain), counter-clockwise;
/// points inside or along an edge are left out.
fn corners(mut p: Vec<(glam::DVec2, glam::DVec3)>, eps: f64) -> Vec<glam::DVec3> {
    p.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y)));
    p.dedup_by(|a, b| a.0.distance_squared(b.0) < eps);
    if p.len() < 3 {
        return p.into_iter().map(|x| x.1).collect();
    }
    let turn = |o: glam::DVec2, a: glam::DVec2, b: glam::DVec2| (a - o).perp_dot(b - o);
    let chain = |it: &mut dyn Iterator<Item = &(glam::DVec2, glam::DVec3)>| {
        let mut h: Vec<(glam::DVec2, glam::DVec3)> = Vec::new();
        for x in it {
            while h.len() >= 2 && turn(h[h.len() - 2].0, h[h.len() - 1].0, x.0) <= eps {
                h.pop();
            }
            h.push(*x);
        }
        h.pop();
        h
    };
    let mut ring = chain(&mut p.iter());
    ring.extend(chain(&mut p.iter().rev()));
    ring.into_iter().map(|x| x.1).collect()
}

/// Planes of a convex piece's faces: (unit outward normal, a point on the face).
fn planes(m: &Mesh) -> Vec<(Vec3, Vec3)> {
    m.idx
        .chunks_exact(3)
        .filter_map(|t| {
            let (p, q, r) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
            let n = (q - p).cross(r - p);
            (n.length_squared() > 1e-20).then(|| (n.normalize(), p))
        })
        .collect()
}

fn in_convex(planes: &[(Vec3, Vec3)], v: Vec3, tol: f32) -> bool {
    !planes.is_empty() && planes.iter().all(|(n, p)| n.dot(v - *p) <= tol)
}

/// Is every point of `a` inside convex piece `b` (within `tol`)?
fn inside(a: &Mesh, b: &Mesh, tol: f32) -> bool {
    let pl = planes(b);
    !pl.is_empty() && a.pos.iter().all(|v| in_convex(&pl, *v, tol))
}

/// The box around points, as a closed mesh (at least 1 cm thick): for a flat group of thin parts.
fn box_around(pts: &[Vec3]) -> Mesh {
    let mut lo = pts.iter().fold(Vec3::splat(f32::MAX), |a, p| a.min(*p));
    let mut hi = pts.iter().fold(Vec3::splat(f32::MIN), |a, p| a.max(*p));
    let grow = (Vec3::splat(0.01) - (hi - lo)).max(Vec3::ZERO) * 0.5;
    lo -= grow;
    hi += grow;
    let mut m = Mesh::default();
    for k in 0..8 {
        let c = Vec3::new(if k & 1 == 0 { lo.x } else { hi.x }, if k & 2 == 0 { lo.y } else { hi.y }, if k & 4 == 0 { lo.z } else { hi.z });
        m.pos.push(c);
        m.nrm.push(Vec3::Y);
    }
    for q in [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]] {
        m.quad(q[0], q[1], q[2], q[3]);
    }
    m
}

/// Points along every edge of a mesh, at most `step` apart (its corners included): a beam's middle as well
/// as its ends.
fn edge_points(m: &Mesh, step: f32) -> Vec<Vec3> {
    let mut out = m.pos.clone();
    for t in m.idx.chunks_exact(3) {
        for k in 0..3 {
            let (a, b) = (m.pos[t[k] as usize], m.pos[t[(k + 1) % 3] as usize]);
            let n = (a.distance(b) / step).ceil() as usize;
            for i in 1..n {
                out.push(a.lerp(b, i as f32 / n as f32));
            }
        }
    }
    out
}

/// Each part's anchor: the nearest node at or above it that a clip moves (the root when none does).
fn part_anchors(b: &Built) -> Vec<usize> {
    use std::collections::HashSet;
    let moving: HashSet<usize> = b.clips.iter().flat_map(|c| c.channels.iter().map(|ch| ch.node)).collect();
    fn walk(n: &ExNode, anchor: usize, moving: &HashSet<usize>, out: &mut [usize]) {
        let a = if moving.contains(&n.id) { n.id } else { anchor };
        if let Some(p) = n.part {
            out[p] = a;
        }
        for c in &n.children {
            walk(c, a, moving, out);
        }
    }
    let mut out = vec![b.root.id; b.parts.len()];
    walk(&b.root, b.root.id, &moving, &mut out);
    out
}

/// What a level draws of a part.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Keep {
    Whole,
    /// only its card: the faces looking away from what it lies on
    Card,
    Drop,
}

/// A part lying flat on others (timber on a wall): the faces that look away from them, for distant levels.
struct Card {
    /// per sub, the triangles drawn
    tris: Vec<Vec<u32>>,
    count: usize,
    /// what it lies on: a card goes when they go
    on: Vec<usize>,
}

/// The faces of a built asset nobody can see, and each part's card. A face is covered when the space just in
/// front of it lies inside another closed part of the same rigid piece (the back of a beam on a wall, the faces
/// between stacked stones, the end of a rail inside a post); a level leaves it out while that part is drawn
/// whole. Parts that move apart in a clip never cover each other. A part's card: its faces looking away from the
/// side it rests on (covered, or mostly: `REST`), when it stands out of that side at most `CARD_DEPTH`.
struct Faces {
    /// per part, per sub: (triangle, the parts filling the space in front of it)
    hid: Vec<Vec<Vec<(u32, Vec<usize>)>>>,
    card: Vec<Option<Card>>,
}

impl Faces {
    fn covered(cov: &[usize], keep: &[Keep]) -> bool {
        cov.iter().any(|&c| keep[c] == Keep::Whole)
    }

    /// Triangles a level drawing `keep` writes.
    fn tris(&self, b: &Built, keep: &[Keep]) -> usize {
        (0..b.parts.len())
            .map(|p| match keep[p] {
                Keep::Drop => 0,
                Keep::Card => self.card[p].as_ref().map_or(0, |c| c.count),
                Keep::Whole => part_tris(&b.parts[p]) - self.hid[p].iter().flatten().filter(|(_, c)| Faces::covered(c, keep)).count(),
            })
            .sum()
    }

    /// Covered triangles a level drawing `keep` leaves out.
    fn left_out(&self, keep: &[Keep]) -> usize {
        (0..keep.len()).filter(|&p| keep[p] == Keep::Whole).map(|p| self.hid[p].iter().flatten().filter(|(_, c)| Faces::covered(c, keep)).count()).sum()
    }

    /// Sub `si` of part `p` as a level drawing `keep` shows it (`m`: that sub, in any space).
    fn cut(&self, p: usize, si: usize, keep: &[Keep], m: Mesh) -> Mesh {
        let mut show = vec![true; m.tri_count()];
        match keep[p] {
            Keep::Drop => show.fill(false),
            Keep::Card => {
                show.fill(false);
                if let Some(c) = &self.card[p] {
                    for &t in &c.tris[si] {
                        show[t as usize] = true;
                    }
                }
            }
            Keep::Whole => {
                for (t, cov) in &self.hid[p][si] {
                    if Faces::covered(cov, keep) {
                        show[*t as usize] = false;
                    }
                }
            }
        }
        if show.iter().all(|s| *s) { m } else { only(&m, &show) }
    }
}

/// The triangles of `m` marked in `show`, with only the vertices they use.
fn only(m: &Mesh, show: &[bool]) -> Mesh {
    let mut out = Mesh::default();
    let mut map = vec![u32::MAX; m.pos.len()];
    for (t, tri) in m.idx.chunks_exact(3).enumerate() {
        if !show[t] {
            continue;
        }
        for &i in tri {
            let i = i as usize;
            if map[i] == u32::MAX {
                map[i] = out.pos.len() as u32;
                out.pos.push(m.pos[i]);
                if i < m.nrm.len() {
                    out.nrm.push(m.nrm[i]);
                }
                if m.has_uv() {
                    out.uv.push(m.uv[i]);
                }
                if m.has_col() {
                    out.col.push(m.col[i]);
                }
            }
            out.idx.push(map[i]);
        }
    }
    out
}

/// Closed and consistently wound: every edge used once in each direction (vertices welded at 0.1 mm).
fn closed(ms: &[&Mesh]) -> bool {
    use std::collections::HashMap;
    let key = |p: Vec3| ((p.x * 1e4).round() as i64, (p.y * 1e4).round() as i64, (p.z * 1e4).round() as i64);
    let mut edges: HashMap<((i64, i64, i64), (i64, i64, i64)), u32> = HashMap::new();
    for m in ms {
        for t in m.idx.chunks_exact(3) {
            let k = [key(m.pos[t[0] as usize]), key(m.pos[t[1] as usize]), key(m.pos[t[2] as usize])];
            for (x, y) in [(k[0], k[1]), (k[1], k[2]), (k[2], k[0])] {
                if x != y {
                    *edges.entry((x, y)).or_insert(0) += 1;
                }
            }
        }
    }
    !edges.is_empty() && edges.iter().all(|(&(x, y), &n)| n == 1 && edges.get(&(y, x)) == Some(&1))
}

/// Points spread over a triangle (pulled 2 % towards its middle, so its edges do not decide) moved by `push`.
fn samples(a: Vec3, b: Vec3, c: Vec3, push: Vec3) -> Vec<Vec3> {
    let long = (b - a).length().max((c - b).length()).max((a - c).length());
    let k = ((long / FLUSH_STEP).ceil() as usize).clamp(1, 6);
    let g = (a + b + c) / 3.0;
    let mut out = vec![g + push];
    for i in 0..=k {
        for j in 0..=k - i {
            let (u, v) = (i as f32 / k as f32, j as f32 / k as f32);
            let p = a + (b - a) * u + (c - a) * v;
            out.push(g + (p - g) * 0.98 + push);
        }
    }
    out
}

fn faces(b: &Built) -> Faces {
    let n = b.parts.len();
    let worlds = b.rest();
    let anchors = part_anchors(b);
    let world: Vec<Vec<Mesh>> = b.parts.iter().enumerate().map(|(pi, p)| p.subs.iter().map(|s| b.sub_world(pi, s, &worlds)).collect()).collect();
    let rigid = |p: usize| b.parts[p].skin.is_none();
    let solid: Vec<Option<Solid>> = (0..n)
        .map(|p| {
            let ms: Vec<&Mesh> = b.parts[p].subs.iter().zip(&world[p]).filter(|(s, m)| !s.card && !m.idx.is_empty()).map(|(_, m)| m).collect();
            (rigid(p) && !ms.is_empty() && closed(&ms)).then(|| Solid::new(ms.iter().map(|m| (&m.pos[..], &m.idx[..]))))
        })
        .collect();
    let tri = |m: &Mesh, t: usize| (m.pos[m.idx[3 * t] as usize], m.pos[m.idx[3 * t + 1] as usize], m.pos[m.idx[3 * t + 2] as usize]);
    let mut hid: Vec<Vec<Vec<(u32, Vec<usize>)>>> = b.parts.iter().map(|p| vec![Vec::new(); p.subs.len()]).collect();
    // faces resting on parts without being covered by them
    let mut rest: Vec<Vec<Vec<(u32, Vec<usize>)>>> = hid.clone();
    for a in (0..n).filter(|&a| rigid(a)) {
        for (si, _) in b.parts[a].subs.iter().enumerate().filter(|(_, s)| !s.card) {
            let m = &world[a][si];
            for t in 0..m.tri_count() {
                let (p0, p1, p2) = tri(m, t);
                let nn = (p1 - p0).cross(p2 - p0);
                if nn.length_squared() < 1e-12 {
                    continue;
                }
                let pts = samples(p0, p1, p2, nn.normalize() * FLUSH);
                let (lo, hi) = pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(l, h), p| (l.min(*p), h.max(*p)));
                let (mut cov, mut on) = (Vec::new(), Vec::new());
                // the most points that may lie outside a part this face rests on
                let spare = ((1.0 - REST) * pts.len() as f32).floor() as usize;
                for c in (0..n).filter(|&c| c != a && anchors[c] == anchors[a]) {
                    let Some(sd) = &solid[c] else { continue };
                    if lo.cmpgt(sd.hi).any() || hi.cmplt(sd.lo).any() {
                        continue;
                    }
                    let mut out = 0;
                    for q in &pts {
                        if !sd.contains(*q) {
                            out += 1;
                            if out > spare {
                                break;
                            }
                        }
                    }
                    if out == 0 {
                        cov.push(c);
                    } else if out <= spare {
                        on.push(c);
                    }
                }
                if !cov.is_empty() {
                    hid[a][si].push((t as u32, cov));
                } else if !on.is_empty() {
                    rest[a][si].push((t as u32, on));
                }
            }
        }
    }
    // cards: a part whose largest covered side lies on thick parts (walls, roofs, decks: not other details),
    // standing at most CARD_DEPTH out of them
    let thick: Vec<bool> = b.parts.iter().map(|p| thickness(p) >= COLLIDE_MIN).collect();
    let mut card: Vec<Option<Card>> = (0..n).map(|_| None).collect();
    for a in (0..n).filter(|&a| solid[a].is_some()) {
        // covered faces grouped by the way they face: (normal, area, the parts covering them)
        let mut sides: Vec<(Vec3, f32, Vec<usize>)> = Vec::new();
        for (si, h) in hid[a].iter().zip(&rest[a]).map(|(x, y)| x.iter().chain(y)).enumerate() {
            for (t, cov) in h {
                let cov: Vec<usize> = cov.iter().copied().filter(|&c| thick[c]).collect();
                if cov.is_empty() {
                    continue;
                }
                let (p0, p1, p2) = tri(&world[a][si], *t as usize);
                let nn = (p1 - p0).cross(p2 - p0);
                let (dir, area) = (nn.normalize(), nn.length() * 0.5);
                let i = match sides.iter().position(|s| s.0.dot(dir) >= 0.95) {
                    Some(i) => i,
                    None => {
                        sides.push((dir, 0.0, Vec::new()));
                        sides.len() - 1
                    }
                };
                sides[i].1 += area;
                for c in cov {
                    if !sides[i].2.contains(&c) {
                        sides[i].2.push(c);
                    }
                }
            }
        }
        let Some((back, area, on)) = sides.into_iter().max_by(|x, y| x.1.total_cmp(&y.1)) else { continue };
        let out = -back;
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for m in b.parts[a].subs.iter().zip(&world[a]).filter(|(s, _)| !s.card).map(|(_, m)| m) {
            for &i in &m.idx {
                let d = m.pos[i as usize].dot(out);
                lo = lo.min(d);
                hi = hi.max(d);
            }
        }
        if hi - lo > CARD_DEPTH {
            continue;
        }
        let mut tris = vec![Vec::new(); b.parts[a].subs.len()];
        let (mut count, mut front, mut buried) = (0, 0.0, false);
        for (si, (s, m)) in b.parts[a].subs.iter().zip(&world[a]).enumerate() {
            if s.card {
                continue;
            }
            // faces lying in what the part rests on
            let inside: std::collections::HashSet<u32> =
                hid[a][si].iter().chain(&rest[a][si]).filter(|(_, c)| c.iter().any(|x| on.contains(x))).map(|(t, _)| *t).collect();
            for t in 0..m.tri_count() {
                let (p0, p1, p2) = tri(m, t);
                let nn = (p1 - p0).cross(p2 - p0);
                let l = nn.length();
                if l > 1e-12 && nn.dot(out) >= 0.95 * l && p0.dot(out).min(p1.dot(out)).min(p2.dot(out)) >= hi - 0.003 {
                    // a front lying in what the part rests on (a band sunk into a chest on both sides) is no card
                    buried |= inside.contains(&(t as u32));
                    tris[si].push(t as u32);
                    count += 1;
                    front += l * 0.5;
                }
            }
        }
        if !buried && front >= 0.5 * area && count < part_tris(&b.parts[a]) {
            card[a] = Some(Card { tris, count, on });
        }
    }
    Faces { hid, card }
}

struct Piece {
    mesh: Mesh,
    /// the parts it stands for
    from: Vec<usize>,
    how: &'static str,
    /// pieces of parts that move differently are never merged
    anchor: usize,
}

/// How far a point outside a convex piece is from it (the largest plane distance: exact off a face, a little
/// short off an edge or corner).
fn convex_dist(planes: &[(Vec3, Vec3)], v: Vec3) -> f32 {
    planes.iter().map(|(n, p)| n.dot(v - *p)).fold(f32::MIN, f32::max).max(0.0)
}

/// The deepest gap that hull `h` fills around pieces `a` and `b`: the largest distance from a point of the
/// hull to the nearer piece, on a grid of points inside it; it stops once a gap is deeper than `limit`.
fn gap_depth(h: &Mesh, a: &[(Vec3, Vec3)], b: &[(Vec3, Vec3)], limit: f32) -> f32 {
    let hp = planes(h);
    let Some((lo, hi)) = h.bounds() else { return f32::MAX };
    let n = ((hi - lo) / MERGE_DEPTH).ceil().as_uvec3().max(glam::UVec3::splat(MERGE_GRID.0 as u32)).min(glam::UVec3::splat(MERGE_GRID.1 as u32));
    let mut deepest = 0.0f32;
    for i in 0..n.x {
        for j in 0..n.y {
            for k in 0..n.z {
                let f = (Vec3::new(i as f32, j as f32, k as f32) + 0.5) / n.as_vec3();
                let p = lo + (hi - lo) * f;
                if in_convex(&hp, p, 0.0) {
                    deepest = deepest.max(convex_dist(a, p).min(convex_dist(b, p)));
                    if deepest > limit {
                        return deepest;
                    }
                }
            }
        }
    }
    deepest
}

/// Merge neighbouring pieces while the hull of a pair only fills shallow gaps (the stones of a wall become one
/// block), the tightest pair first. Returns how many merges were made.
fn merge_pieces(pieces: &mut Vec<Piece>) -> usize {
    use std::collections::HashMap;
    let mut alive = vec![true; pieces.len()];
    let mut pl: Vec<Vec<(Vec3, Vec3)>> = pieces.iter().map(|p| planes(&p.mesh)).collect();
    let mut bx: Vec<(Vec3, Vec3)> = pieces.iter().map(|p| p.mesh.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO))).collect();
    let mut cache: HashMap<(usize, usize), Option<(f32, Mesh)>> = HashMap::new();
    let mut merges = 0;
    loop {
        let n = pieces.len();
        let mut best: Option<(f32, usize, usize)> = None;
        for i in 0..n {
            for j in i + 1..n {
                if !alive[i] || !alive[j] || pieces[i].anchor != pieces[j].anchor || crate::query::box_gap(bx[i].0, bx[i].1, bx[j].0, bx[j].1) > MERGE_GAP {
                    continue;
                }
                let got = cache.entry((i, j)).or_insert_with(|| {
                    let pts: Vec<Vec3> = pieces[i].mesh.pos.iter().chain(&pieces[j].mesh.pos).copied().collect();
                    let h = hull_all(&pts)?;
                    if !inside(&pieces[i].mesh, &h, MERGE_COVER) || !inside(&pieces[j].mesh, &h, MERGE_COVER) {
                        return None;
                    }
                    let d = gap_depth(&h, &pl[i], &pl[j], MERGE_DEPTH);
                    (d <= MERGE_DEPTH).then_some((d, h))
                });
                if let Some((d, _)) = got {
                    if best.is_none_or(|b| *d < b.0) {
                        best = Some((*d, i, j));
                    }
                }
            }
        }
        let Some((_, i, j)) = best else { break };
        let Some((_, h)) = cache.remove(&(i, j)).flatten() else { break };
        // the bigger piece's parts first: "from" names what the merged piece mostly is
        let size = |k: usize| (bx[k].1 - bx[k].0).x * (bx[k].1 - bx[k].0).y * (bx[k].1 - bx[k].0).z;
        let (first, second) = if size(j) > size(i) { (j, i) } else { (i, j) };
        let mut from = pieces[first].from.clone();
        from.extend(pieces[second].from.iter().copied());
        alive[i] = false;
        alive[j] = false;
        pl.push(planes(&h));
        bx.push(h.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO)));
        let anchor = pieces[i].anchor;
        pieces.push(Piece { mesh: h, from, how: "merged hull", anchor });
        alive.push(true);
        merges += 1;
    }
    let mut k = 0;
    pieces.retain(|_| {
        k += 1;
        alive[k - 1]
    });
    merges
}

/// Leave out pieces that lie inside a bigger one (they add nothing); returns how many.
fn drop_inner(pieces: &mut Vec<Piece>) -> usize {
    let boxes: Vec<(Vec3, Vec3)> = pieces.iter().map(|p| p.mesh.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO))).collect();
    let vol: Vec<f32> = boxes.iter().map(|(lo, hi)| (*hi - *lo).x * (*hi - *lo).y * (*hi - *lo).z).collect();
    let within = |a: usize, b: usize| (boxes[a].0 - boxes[b].0).min_element() >= -INSIDE_TOL && (boxes[b].1 - boxes[a].1).min_element() >= -INSIDE_TOL;
    let mut gone = vec![false; pieces.len()];
    for i in 0..pieces.len() {
        for j in 0..pieces.len() {
            if i != j && !gone[j] && vol[j] >= vol[i] && within(i, j) && inside(&pieces[i].mesh, &pieces[j].mesh, INSIDE_TOL) {
                gone[i] = true;
                break;
            }
        }
    }
    let mut k = 0;
    pieces.retain(|_| {
        k += 1;
        !gone[k - 1]
    });
    gone.iter().filter(|g| **g).count()
}

/// Convex collision pieces (world space, rest pose), a description of each, and what happened to the parts:
/// thick parts get their own pieces; thin ones lying on them (frames, timber) are covered; other thin parts
/// that touch share one hull (a table, a fence, a railing); neighbours whose union is nearly convex merge.
fn collision(b: &Built, name: &str) -> (Built, Vec<Value>, Value) {
    let worlds = b.rest();
    let anchor = part_anchors(b);
    let mut found: Vec<Piece> = Vec::new();
    let mut thin: Vec<(usize, Mesh)> = Vec::new();
    let mut off = 0;
    for (pi, p) in b.parts.iter().enumerate() {
        if part_tris(p) == 0 {
            continue;
        }
        if !p.collide {
            off += 1;
            continue;
        }
        let ms: Vec<Mesh> = p.subs.iter().filter(|s| !s.card && !s.mesh.idx.is_empty()).map(|s| b.sub_world(pi, s, &worlds)).collect();
        let mut m = concat(&ms);
        m.uv.clear();
        m.col.clear();
        m.weld(1e-4);
        if m.idx.is_empty() {
            continue;
        }
        if thickness(p) < COLLIDE_MIN {
            thin.push((pi, m));
            continue;
        }
        let got: Vec<(Mesh, &'static str)> = if m.tri_count() <= HULL_MAX_TRIS && is_convex(&m) {
            vec![(m, "own mesh")]
        } else {
            let shape = Solid::new([(m.pos.as_slice(), m.idx.as_slice())]);
            let hs = pieces(&m.pos, &shape, CUT_DEPTH);
            match hs.len() {
                0 => vec![(oriented_box(p), "oriented box")],
                1 => hs.into_iter().map(|h| (h, "convex hull")).collect(),
                _ => hs.into_iter().map(|h| (h, "convex piece")).collect(),
            }
        };
        for (mesh, how) in got {
            found.push(Piece { mesh, from: vec![pi], how, anchor: anchor[pi] });
        }
    }
    // thin parts lying on or in the thick parts' pieces are covered by them (all along: a bracket from a wall
    // to a deck has both ends covered but not its middle)
    let pl: Vec<Vec<(Vec3, Vec3)>> = found.iter().map(|p| planes(&p.mesh)).collect();
    let mut loose: Vec<(usize, Mesh)> = Vec::new();
    let mut covered = 0;
    for (pi, m) in thin {
        let on = edge_points(&m, COVER_TOL).iter().all(|v| found.iter().zip(&pl).any(|(pc, pl)| pc.anchor == anchor[pi] && in_convex(pl, *v, COVER_TOL)));
        if on {
            covered += 1;
        } else {
            loose.push((pi, m));
        }
    }
    // the other thin parts, in groups that touch: one hull per group
    let bx: Vec<(Vec3, Vec3)> = loose.iter().map(|(_, m)| m.bounds().unwrap_or((Vec3::ZERO, Vec3::ZERO))).collect();
    let mut up: Vec<usize> = (0..loose.len()).collect();
    fn root(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    for i in 0..loose.len() {
        for j in i + 1..loose.len() {
            if anchor[loose[i].0] == anchor[loose[j].0] && crate::query::box_gap(bx[i].0, bx[i].1, bx[j].0, bx[j].1) <= TOUCH {
                let (a, c) = (root(&mut up, i), root(&mut up, j));
                if a != c {
                    up[a.max(c)] = a.min(c);
                }
            }
        }
    }
    let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
    for i in 0..loose.len() {
        let r = root(&mut up, i);
        groups.entry(r).or_default().push(i);
    }
    let thin_groups = groups.len();
    for g in groups.into_values() {
        let pts: Vec<Vec3> = g.iter().flat_map(|&i| loose[i].1.pos.iter().copied()).collect();
        let mesh = hull_all(&pts).unwrap_or_else(|| box_around(&pts));
        let how = if g.len() == 1 { "hull of a thin part" } else { "hull of touching thin parts" };
        found.push(Piece { mesh, from: g.iter().map(|&i| loose[i].0).collect(), how, anchor: anchor[loose[g[0]].0] });
    }
    let mut inner = drop_inner(&mut found);
    let merges = merge_pieces(&mut found);
    inner += drop_inner(&mut found);
    let mut mats = b.mats.clone();
    mats.push(Material {
        name: "collision".into(),
        color: Vec3::new(0.2, 0.6, 0.9),
        metal: 0.0,
        rough: 1.0,
        emit: Vec3::ZERO,
        glow: 1.0,
        tex: None,
        cut: None,
        double: false,
    });
    let cm = mats.len() - 1;
    // a piece of a moving part names the node that carries it in the clips (the same name in every level)
    fn name_all(n: &ExNode, out: &mut [String]) {
        out[n.id] = n.name.clone();
        for c in &n.children {
            name_all(c, out);
        }
    }
    let mut node_names = vec![String::new(); b.node_rest.len()];
    name_all(&b.root, &mut node_names);
    let mut parts = Vec::new();
    let mut info = Vec::new();
    for (k, pc) in found.into_iter().enumerate() {
        let mut m = pc.mesh;
        let tris = m.tri_count();
        m.flatten();
        let node = format!("{name}_col_{k:02}-convcolonly");
        let mut e = json!({ "node": node, "from": b.parts[pc.from[0]].path, "shape": pc.how, "tris": tris });
        if pc.from.len() > 1 {
            e["parts"] = json!(pc.from.len());
        }
        if pc.anchor != b.root.id {
            e["moves_with"] = json!(node_names[pc.anchor]);
        }
        info.push(e);
        parts.push(Part { name: node.clone(), path: node, kind: "collision", world: Mat4::IDENTITY, subs: vec![Sub::new(m, cm)], skin: None, collide: true });
    }
    // a group even for one piece: the import hint is in the piece's node name
    let mut out = single(b, &format!("{name}_collision"), parts, true);
    out.mats = mats;
    let stats = json!({
        "thin_parts_covered": covered, "thin_part_groups": thin_groups, "pieces_merged": merges,
        "pieces_inside_others": inner, "parts_set_not_to_collide": off,
    });
    (out, info, stats)
}

/// The scene's collision and LOD requirements, judged on what this pack made (`check` alone can only say
/// that a plain export lacks them).
fn settle(report: &mut crate::check::Report, b: &Built, lods: &[Value], pieces: Option<usize>, stopped: Option<&str>) {
    let Some(c) = &b.constraints else { return };
    let made = lods.len();
    let tris: Vec<String> = lods.iter().map(|l| l["tris"].to_string()).collect();
    for r in report.constraints.iter_mut() {
        match r.name {
            "generate_collision" => {
                r.ok = pieces.is_some_and(|n| n > 0);
                r.detail = match pieces {
                    Some(0) => "no part of the asset collides".into(),
                    Some(n) => format!("{n} convex piece(s) in {}_collision.glb", b.name),
                    None => "not made (--collision false)".into(),
                };
            }
            "lod_levels" => {
                r.ok = made == c.lod_levels as usize;
                r.detail = format!("{} levels asked, {made} made ({} triangles)", c.lod_levels, tris.join(" / "));
                if made == 1 && c.lod_levels > 1 && b.parts.iter().any(|p| p.skin.is_some()) {
                    r.detail.push_str(": a skinned asset keeps its hierarchy at LOD0 only");
                } else if let Some(why) = stopped.filter(|_| made < c.lod_levels as usize) {
                    r.detail.push_str(&format!(": {why}"));
                }
            }
            _ => {}
        }
    }
    report.warnings.retain(|w| !w.starts_with("constraint generate_collision") && !w.starts_with("constraint lod_levels"));
    for r in report.constraints.iter().filter(|r| !r.ok && matches!(r.name, "generate_collision" | "lod_levels")) {
        report.warnings.push(format!("constraint {} (soft): {}", r.name, r.detail));
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &x in bytes {
        h ^= x as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn glb_tris(b: &Built) -> usize {
    b.parts.iter().map(part_tris).sum()
}

/// The asset made again with its tessellation scaled so that it lands near `target` triangles: first at
/// `ratio`, then up to three corrections that model the triangles as a fixed part plus a part that scales
/// (aiming 2 % under the target: segment counts are whole numbers).
fn rebuild_to(rebuild: &dyn Fn(f32) -> Result<Built>, count: &dyn Fn(&Built) -> usize, full: usize, ratio: f32, target: usize) -> Result<Built> {
    let mut r = ratio;
    let mut best = rebuild(r)?;
    for _ in 0..3 {
        let t = count(&best);
        if t <= target || t >= full {
            break;
        }
        let scales = (full - t) as f32 / (1.0 - r);
        let fixed = full as f32 - scales;
        // never below half the asked share of detail
        let (lo, hi) = (ratio * 0.5, r * 0.98);
        if hi <= lo {
            break;
        }
        let r2 = ((0.98 * target as f32 - fixed) / scales).clamp(lo, hi);
        if r2 >= r {
            break;
        }
        let next = rebuild(r2)?;
        if count(&next) >= t {
            break;
        }
        r = r2;
        best = next;
    }
    Ok(best)
}

/// Primitives in the exported file (one draw call each).
fn draw_calls(b: &Built) -> usize {
    b.parts.iter().map(|p| p.subs.iter().filter(|s| !s.mesh.idx.is_empty()).count()).sum()
}

/// Write the pack into `dir` (created, our own earlier files in it replaced). `rebuild(f)` builds the
/// asset again with sculpts and fur at fraction `f` of their detail.
pub fn pack(
    b: &Built,
    report: &mut crate::check::Report,
    src: &Source,
    dir: &Path,
    o: &Opts,
    rebuild: &dyn Fn(f32) -> Result<Built>,
) -> Result<Value> {
    let name = b.name.clone();
    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    for e in std::fs::read_dir(dir)?.flatten() {
        let f = e.file_name().to_string_lossy().to_string();
        if f.starts_with(&format!("{name}_LOD")) && f.ends_with(".glb") || f == format!("{name}_collision.glb") {
            std::fs::remove_file(e.path()).ok();
        }
    }
    let rd = Renderer::new()?;
    let skinned = b.parts.iter().any(|p| p.skin.is_some());
    let mut lods = Vec::new();
    let mut notes = Vec::new();
    let mut tiles: Vec<(RgbaImage, String)> = Vec::new();
    let lod0 = if skinned {
        notes.push("skinned: LOD0 keeps the built hierarchy (bones, skin weights); no merge, no lower levels".to_string());
        None
    } else {
        let whole = vec![Keep::Whole; b.parts.len()];
        Some(level(b, &faces(b), &whole, &format!("{name}_LOD0")))
    };
    let first = lod0.as_ref().unwrap_or(b);
    crate::gltf::write_glb(first, &dir.join(format!("{name}_LOD0.glb")))?;
    let tris0 = glb_tris(first);
    let frame = {
        let s = rd.upload(first);
        (s.bmin, s.bmax)
    };
    tiles.push((tile(&rd, first, frame, 0)?, format!("LOD0 {tris0} tris {} draws", draw_calls(first))));
    let mut l0 = json!({ "file": format!("{name}_LOD0.glb"), "tris": tris0, "draw_calls": draw_calls(first) });
    if lod0.is_some() {
        l0["covered_faces_left_out"] = json!(glb_tris(b) - tris0);
    }
    lods.push(l0);
    // why fewer levels were made than asked
    let mut stopped: Option<String> = None;
    if let Some(l0) = &lod0 {
        let v0 = views(&rd, l0, frame)?;
        let size = frame.1 - frame.0;
        let max_drop = DROP_MAX.min(0.06 * size.max_element());
        // until a rebuild shows that nothing in this asset is tessellated finer at full detail
        let mut scalable = true;
        let mut above = tris0;
        // the level above's choice per part, with the parts' paths (a rebuild keeps them in order)
        let mut was: Option<(Vec<String>, Vec<Keep>)> = None;
        for k in 1..o.lods {
            let ratio = o.ratios.get(k - 1).copied().unwrap_or_else(|| 0.5f32.powi(k as i32));
            let target = ((tris0 as f32) * ratio).round() as usize;
            // sculpts, fur and round primitives are made again with fewer triangles; then thin details go
            let mut owned = None;
            if scalable {
                // counted as a level writes them: covered faces left out
                let shown = |x: &Built| faces(x).tris(x, &vec![Keep::Whole; x.parts.len()]);
                let r = rebuild_to(rebuild, &shown, tris0, ratio, target)?;
                if shown(&r) < tris0 {
                    owned = Some(r);
                } else {
                    scalable = false;
                }
            }
            let bk: &Built = owned.as_ref().unwrap_or(b);
            let fk = faces(bk);
            let same = |(paths, ks): &(Vec<String>, Vec<Keep>)| ks.len() == bk.parts.len() && paths.iter().zip(&bk.parts).all(|(x, p)| *x == p.path);
            let w = was.as_ref().filter(|x| same(x)).map(|(_, ks)| ks.as_slice());
            let (mut keep, mut classes) = plan(bk, &fk, target, max_drop, w);
            let lname = format!("{name}_LOD{k}");
            let mut lb = level(bk, &fk, &keep, &lname);
            let mut lv = views(&rd, &lb, frame)?;
            let mut sil = iou(&v0, &lv);
            // give details back while the silhouette suffers
            while sil < MIN_IOU {
                let Some(c) = classes.pop() else { break };
                for (p, k) in c {
                    keep[p] = k;
                }
                lb = level(bk, &fk, &keep, &lname);
                lv = views(&rd, &lb, frame)?;
                sil = iou(&v0, &lv);
            }
            let tris = glb_tris(&lb);
            // a near copy of the level above costs memory and gains nothing on screen
            if tris as f32 > LOD_STEP * above as f32 {
                let why = format!(
                    "LOD{k} not made: it would keep {tris} of LOD{}'s {above} triangles ({:.0} %; a level keeps at most {:.0} % of the one above)",
                    k - 1,
                    100.0 * tris as f32 / above as f32,
                    100.0 * LOD_STEP
                );
                notes.push(why.clone());
                stopped = Some(why);
                break;
            }
            let file = format!("{lname}.glb");
            crate::gltf::write_glb(&lb, &dir.join(&file))?;
            let dropped = keep.iter().filter(|k| **k == Keep::Drop).count();
            let mut l = json!({
                "file": file, "tris": tris, "target": target, "met": tris <= target, "draw_calls": draw_calls(&lb),
                "silhouette": num(sil, 3), "picture_diff": num(look_diff(&v0, &lv), 3), "parts_dropped": dropped,
                "parts_as_cards": keep.iter().filter(|k| **k == Keep::Card).count(), "covered_faces_left_out": fk.left_out(&keep),
            });
            if dropped > 0 {
                let thinnest_kept = bk.parts.iter().zip(&keep).filter(|(p, k)| **k != Keep::Drop && part_tris(p) > 0).map(|(p, _)| thickness(p)).fold(f32::MAX, f32::min);
                l["details_dropped_below_m"] = num(thinnest_kept, 3);
            }
            above = tris;
            was = Some((bk.parts.iter().map(|p| p.path.clone()).collect(), keep.clone()));
            if tris > target {
                let made_again = if owned.is_some() { "made again at the least detail it allows (round parts keep 6 sides or more) and " } else { "" };
                notes.push(format!(
                    "LOD{k}: {tris} triangles, over its target {target}: {made_again}nothing thinner than {max_drop:.2} m left to drop without losing the silhouette"
                ));
            }
            tiles.push((tile(&rd, &lb, frame, 0)?, format!("LOD{k} {tris} tris {} draws", draw_calls(&lb))));
            lods.push(l);
        }
    }
    // collision proxy
    let col = if o.collision {
        let (cb, pieces, stats) = collision(b, &name);
        let file = if pieces.is_empty() {
            notes.push("no collision file: no part of the asset collides".to_string());
            Value::Null
        } else {
            let file = format!("{name}_collision.glb");
            crate::gltf::write_glb(&cb, &dir.join(&file))?;
            tiles.push((tile(&rd, &cb, frame, 0)?, format!("collision {} convex piece{}", pieces.len(), if pieces.len() == 1 { "" } else { "s" })));
            json!(file)
        };
        Some(json!({
            "file": file, "pieces": pieces.len(), "tris": pieces.iter().map(|p| p["tris"].as_u64().unwrap_or(0)).sum::<u64>(),
            "naming": "Godot: '-convcolonly' makes each node a static convex shape on import; other engines: add a convex mesh collider per node",
            "counts": stats,
            "rule": format!(
                "a part {COLLIDE_MIN} m thick or more gets its own pieces; a thinner one lying on those (frames, timber) gets none, \
                 other thin parts that touch share one hull (a table, a fence, a railing); neighbouring pieces merge when the \
                 hull of the two holds both (to {MERGE_COVER} m) and only fills gaps shallower than {MERGE_DEPTH} m (stones of a \
                 wall: yes; the space under a balcony: no); a piece inside another is left out; collide = false parts get none"
            ),
            "list": pieces,
        }))
    } else {
        None
    };
    // thumbnail: the 3/4 view, transparent, soft shadow
    let sc = rd.upload(first);
    let cam = render::named_view("iso", sc.bmin, sc.bmax, 1.0)?.cam;
    let big = rd.render(&sc, &cam, 1024, 1024, &render::Opts { mode: 0, wire: false, grid: false, exposure: 1.0, transparent: Some(0.35), light: None })?;
    image::imageops::resize(&big, 512, 512, image::imageops::FilterType::Triangle).save(dir.join("thumbnail.png"))?;
    // every level and the collision proxy side by side, for a person to look at
    let footer = vec![format!("{name}: {} level{} of detail{}", lods.len(), if lods.len() == 1 { "" } else { "s" }, if o.collision { " + collision proxy" } else { "" })];
    crate::sheet::compose(&tiles, tiles.len() as u32, &footer).save(dir.join("preview.png"))?;
    settle(report, b, &lods, col.as_ref().map(|c| c["pieces"].as_u64().unwrap_or(0) as usize), stopped.as_deref());
    // the source, the quality report, the license
    let (src_file, src_kind) = match src.ir {
        Some(ir) => {
            std::fs::write(dir.join(format!("{name}.ir.json")), serde_json::to_string_pretty(ir)? + "\n")?;
            (format!("{name}.ir.json"), "ir")
        }
        None => {
            std::fs::write(dir.join(format!("{name}.luau")), src.text)?;
            (format!("{name}.luau"), "luau")
        }
    };
    std::fs::write(dir.join("quality.json"), serde_json::to_string_pretty(report)? + "\n")?;
    // the report as serde writes it: f32 in its shortest form
    let rv: Value = serde_json::from_str(&serde_json::to_string(report)?)?;
    let license = o.license.clone().unwrap_or_else(|| "No license chosen: all rights reserved by the asset's owner.".into());
    let origin = src.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    std::fs::write(
        dir.join("LICENSE.txt"),
        format!(
            "{license}\n\nAsset: {name}\nMade with forge {} from {origin} (procedural: no third-party models, textures or scans).\n",
            env!("CARGO_PKG_VERSION")
        ),
    )?;
    let rels = &report.relations;
    let mut meta = json!({
        "pack": "forge-pack/1",
        "asset": name,
        "made_with": format!("forge {}", env!("CARGO_PKG_VERSION")),
        "source": {
            "file": src_file, "kind": src_kind, "from": origin, "fnv1a64": format!("{:016x}", fnv1a64(src.text.as_bytes())),
        },
        "units": "meters", "up": "+Y", "front": "+Z", "origin": "as authored (ground at y = 0)",
        "size_m": rv["size_m"], "min": rv["min"], "max": rv["max"],
        "materials": report.materials,
        "textures_embedded": b.textures.len(),
        "lods": lods,
        "levels_asked": o.lods,
        "clips": b.clips.iter().map(|c| json!({ "name": c.name, "seconds": c.length, "loop": c.looping })).collect::<Vec<_>>(),
        "thumbnail": "thumbnail.png",
        "preview": "preview.png",
        "quality": {
            "file": "quality.json",
            "support": report.support,
            "relations": format!("{}/{} hold", rels.iter().filter(|r| r.ok).count(), rels.len()),
            "constraints": report.constraints.iter().map(|c| json!({ "name": c.name, "ok": c.ok, "detail": c.detail })).collect::<Vec<_>>(),
            "warnings": report.warnings.len(),
            "uv": report.uv,
        },
        "license": license,
    });
    if let Some(ir) = src.ir {
        meta["source"]["generator"] = json!(ir.generator);
        meta["source"]["seed"] = json!(ir.seed);
        meta["source"]["schema_version"] = json!(ir.schema_version);
    }
    if !src.params.is_empty() {
        meta["source"]["params"] = json!(src.params);
    }
    if let Some(c) = col {
        meta["collision"] = c;
    }
    if !notes.is_empty() {
        meta["notes"] = json!(notes);
    }
    std::fs::write(dir.join("asset.json"), serde_json::to_string_pretty(&meta)? + "\n")?;
    Ok(meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every edge used once in each direction (closed, consistently wound) and the enclosed volume.
    fn closed_volume(m: &Mesh) -> (bool, f32) {
        let mut edges = std::collections::HashMap::new();
        let key = |p: Vec3| ((p.x * 1e4).round() as i64, (p.y * 1e4).round() as i64, (p.z * 1e4).round() as i64);
        let mut vol = 0.0;
        for t in m.idx.chunks_exact(3) {
            let (a, b, c) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
            vol += a.dot(b.cross(c)) / 6.0;
            for (x, y) in [(a, b), (b, c), (c, a)] {
                *edges.entry((key(x), key(y))).or_insert(0) += 1;
            }
        }
        let closed = edges.iter().all(|(&(x, y), &n)| n == 1 && edges.get(&(y, x)) == Some(&1));
        (closed, vol)
    }

    #[test]
    fn a_hull_is_closed_wound_outward_and_hugs_the_shape() {
        // a box: its 8 corners, 12 triangles, its own volume
        let cube = crate::prims::rbox(Vec3::new(2.0, 1.0, 0.5), 0.0, 1);
        let h = hull(&cube.pos).unwrap();
        assert_eq!(h.tri_count(), 12);
        let (closed, vol) = closed_volume(&h);
        assert!(closed);
        assert!((vol - 1.0).abs() < 1e-4, "{vol}");
        // a fine sphere: a closed piece within Unity's 255-triangle limit, inside the sphere, most of its volume
        let s = crate::prims::sphere(1.0, 48);
        let h = hull(&s.pos).unwrap();
        assert!(h.tri_count() <= 2 * HULL_DIRS - 4, "{}", h.tri_count());
        let (closed, vol) = closed_volume(&h);
        assert!(closed);
        let full = 4.0 / 3.0 * std::f32::consts::PI;
        assert!(vol > 0.85 * full && vol <= full, "{vol} of {full}");
        assert!(h.pos.iter().all(|p| p.length() <= 1.0 + 1e-4));
        // a flat set has no hull
        assert!(hull(&[Vec3::ZERO, Vec3::X, Vec3::Z, Vec3::new(1.0, 0.0, 1.0)]).is_none());
    }

    fn piece(mesh: Mesh, part: usize) -> Piece {
        Piece { mesh, from: vec![part], how: "own mesh", anchor: 0 }
    }

    fn moved(mut m: Mesh, by: Vec3) -> Mesh {
        m.pos.iter_mut().for_each(|p| *p += by);
        m
    }

    #[test]
    fn few_points_get_their_exact_hull() {
        // two boxes side by side (16 corners): the hull holds every corner, and is the box around both
        let a = crate::prims::rbox(Vec3::new(1.0, 1.0, 1.0), 0.0, 1);
        let b = moved(a.clone(), Vec3::new(1.0, 0.0, 0.0));
        let pts: Vec<Vec3> = a.pos.iter().chain(&b.pos).copied().collect();
        let h = hull_all(&pts).unwrap();
        assert!(inside(&a, &h, 1e-5) && inside(&b, &h, 1e-5));
        let (closed, vol) = closed_volume(&h);
        assert!(closed && (vol - 2.0).abs() < 1e-4, "{vol}");
    }

    #[test]
    fn merging_fills_grooves_but_not_corners_and_never_loses_a_part() {
        let course = crate::prims::rbox(Vec3::new(2.0, 0.5, 0.4), 0.0, 1);
        // two courses of a wall with a 4 cm groove between them: one block
        let mut ps = vec![piece(course.clone(), 0), piece(moved(course.clone(), Vec3::new(0.0, 0.54, 0.0)), 1)];
        assert_eq!(merge_pieces(&mut ps), 1);
        assert_eq!(ps.len(), 1);
        assert_eq!(ps[0].from, [0, 1]);
        // an L: the hull would fill the corner, 0.5 m deep
        let post = crate::prims::rbox(Vec3::new(0.4, 2.0, 0.4), 0.0, 1);
        let mut ps = vec![piece(course.clone(), 0), piece(moved(post, Vec3::new(-0.8, 1.25, 0.0)), 1)];
        assert_eq!(merge_pieces(&mut ps), 0);
        // a round post (96 corners: past 64, its pair's hull is made of extreme points) and a peg sticking out
        // 0.6 m: whatever the hull, the peg keeps its own piece
        let round = crate::prims::cyl(0.5, 0.5, 2.0, 48, 0.0, 1);
        let peg = crate::prims::rbox(Vec3::new(0.08, 0.08, 0.6), 0.0, 1);
        let mut ps = vec![piece(round, 0), piece(moved(peg, Vec3::new(0.0, 0.3, 0.75)), 1)];
        assert_eq!(merge_pieces(&mut ps), 0);
        assert_eq!(ps.len(), 2);
        // pieces that move differently never merge
        let mut ps = vec![piece(course.clone(), 0), piece(moved(course, Vec3::new(0.0, 0.5, 0.0)), 1)];
        ps[1].anchor = 7;
        assert_eq!(merge_pieces(&mut ps), 0);
    }

    #[test]
    fn face_corners_leave_out_inner_and_edge_points() {
        use glam::{DVec2, DVec3};
        let p = |x: f64, y: f64| (DVec2::new(x, y), DVec3::new(x, y, 0.0));
        let ring = corners(vec![p(0.5, 0.5), p(1.0, 0.0), p(0.0, 0.0), p(0.5, 0.0), p(1.0, 1.0), p(0.0, 1.0)], 1e-12);
        assert_eq!(ring, vec![DVec3::new(0.0, 0.0, 0.0), DVec3::new(1.0, 0.0, 0.0), DVec3::new(1.0, 1.0, 0.0), DVec3::new(0.0, 1.0, 0.0)]);
    }
}
