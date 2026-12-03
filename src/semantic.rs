//! Semantic checks on the built asset, from exact surface distances (not bounding boxes):
//! - support: which parts touch, and whether every part reaches the ground (the lowest point of the
//!   asset) through parts it touches; a group that does not is floating.
//! - relations the scene declares: contact, supports, connects (a member whose two ends touch two parts).
//! Cards (hair, fur, leaves) are left out: they are carried by the surface under them.

use crate::build::{Built, RelKind};
use crate::mesh::Mesh;
use crate::query::{Solid, box_gap, solid_dist};
use glam::Vec3;
use rayon::prelude::*;
use serde::Serialize;

/// Closer than this counts as touching (m).
pub const TOUCH: f32 = 0.003;
/// Gaps are measured up to this far (m); farther reads as "over 1000 mm".
const REACH: f32 = 1.0;
/// Floating parts or groups named one by one in the warnings; the rest are counted.
const MAX_LISTED: usize = 20;

#[derive(Serialize, Debug)]
pub struct RelResult {
    pub kind: &'static str,
    pub part: String,
    pub to: Vec<String>,
    pub hard: bool,
    pub ok: bool,
    /// the gap to each target in mm (connects: from the end that should touch it)
    pub gap_mm: Vec<f32>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub problem: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

pub struct Semantic {
    pub relations: Vec<RelResult>,
    /// "all N parts reach the ground" or what does not
    pub support: String,
    pub warnings: Vec<String>,
}

fn mm(d: f32) -> f32 {
    (d * 10000.0).round() / 10.0
}

fn gap_text(d: f32) -> String {
    if d >= REACH { "over 1000 mm".to_string() } else { format!("{} mm", mm(d)) }
}

/// One solid per part from `Built::world_surfaces` (closed surfaces in world space; empty for card-only parts).
pub fn part_solids(b: &Built, world: &[(Mesh, usize, usize)]) -> Vec<Solid> {
    let mut by_part: Vec<Vec<usize>> = vec![Vec::new(); b.parts.len()];
    for (k, (_, _, p)) in world.iter().enumerate() {
        by_part[*p].push(k);
    }
    by_part
        .into_par_iter()
        .map(|ks| Solid::new(ks.iter().map(|&k| (world[k].0.pos.as_slice(), world[k].0.idx.as_slice()))))
        .collect()
}

fn union(solids: &[Solid], ids: &[usize]) -> Solid {
    let pos: Vec<Vec<glam::Vec3>> = ids.iter().map(|&i| solids[i].tris.iter().flatten().copied().collect()).collect();
    let idx: Vec<Vec<u32>> = pos.iter().map(|p| (0..p.len() as u32).collect()).collect();
    Solid::new(pos.iter().zip(&idx).map(|(p, i)| (p.as_slice(), i.as_slice())))
}

/// `world`: `b.world_surfaces()` (the caller usually has it already).
pub fn analyze(b: &Built, world: &[(Mesh, usize, usize)]) -> Semantic {
    let solids = part_solids(b, world);
    let mut warnings = Vec::new();
    let support = support(b, &solids, &mut warnings);
    let relations: Vec<RelResult> = b.relations.iter().map(|r| relation(b, &solids, r)).collect();
    for r in relations.iter().filter(|r| !r.ok) {
        let at = r.at.as_ref().map(|a| format!(" ({a})")).unwrap_or_default();
        warnings.push(format!("relation {} '{}' -> {}{}: {}", r.kind, r.part, r.to.join(", "), at, r.problem));
    }
    Semantic { relations, support, warnings }
}

/// Touch graph + ground: parts not linked to the lowest part through touching parts are floating.
fn support(b: &Built, solids: &[Solid], warnings: &mut Vec<String>) -> String {
    let live: Vec<usize> = (0..solids.len()).filter(|&i| !solids[i].is_empty()).collect();
    if live.len() < 2 {
        return format!("all {} parts reach the ground", live.len());
    }
    let ground = live.iter().map(|&i| solids[i].lo.y).fold(f32::MAX, f32::min);
    // candidate pairs: boxes closer than TOUCH, found by sweeping along x (not all n² pairs)
    let mut order = live.clone();
    order.sort_by(|&a, &c| solids[a].lo.x.total_cmp(&solids[c].lo.x).then(a.cmp(&c)));
    let mut pairs = Vec::new();
    for (k, &i) in order.iter().enumerate() {
        let reach = solids[i].hi.x + TOUCH;
        for &j in &order[k + 1..] {
            if solids[j].lo.x > reach {
                break;
            }
            if box_gap(solids[i].lo, solids[i].hi, solids[j].lo, solids[j].hi) < TOUCH {
                pairs.push((i.min(j), i.max(j)));
            }
        }
    }
    let links: Vec<(usize, usize)> =
        pairs.into_par_iter().filter(|&(i, j)| solid_dist(&solids[i], &solids[j], TOUCH) < TOUCH).collect();
    let mut parent: Vec<usize> = (0..solids.len()).collect();
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    for (i, j) in links {
        let (a, c) = (find(&mut parent, i), find(&mut parent, j));
        if a != c {
            parent[a] = c;
        }
    }
    let grounded: std::collections::HashSet<usize> =
        live.iter().filter(|&&i| solids[i].lo.y <= ground + TOUCH).map(|&i| find(&mut parent, i)).collect();
    let mut by_root: std::collections::HashMap<usize, Vec<usize>> = Default::default();
    for &i in &live {
        let r = find(&mut parent, i);
        if !grounded.contains(&r) {
            by_root.entry(r).or_default().push(i);
        }
    }
    let mut groups: Vec<Vec<usize>> = by_root.into_values().collect();
    groups.sort();
    if groups.is_empty() {
        return format!("all {} parts reach the ground", live.len());
    }
    let floating: usize = groups.iter().map(|g| g.len()).sum();
    if groups.len() > MAX_LISTED {
        warnings.push(format!(
            "{} parts float in {} separate groups; the first {MAX_LISTED} follow",
            floating,
            groups.len()
        ));
    }
    for g in groups.iter().take(MAX_LISTED) {
        let low = g.iter().map(|&i| solids[i].lo.y).fold(f32::MAX, f32::min);
        if g.len() == 1 {
            warnings.push(format!("'{}' is floating: it touches neither another part nor the ground", b.parts[g[0]].path));
        } else {
            warnings.push(format!(
                "'{}' and {} more parts touching it are floating: none of them reaches the ground (lowest at {:.3} m)",
                b.parts[g[0]].path,
                g.len() - 1,
                low - ground
            ));
        }
    }
    format!("{floating} of {} parts do not reach the ground", live.len())
}

fn relation(b: &Built, solids: &[Solid], r: &crate::build::Relation) -> RelResult {
    let name = |ids: &[usize], fallback: &str| {
        if ids.len() == 1 { b.parts[ids[0]].path.clone() } else { format!("{fallback} ({} parts)", ids.len()) }
    };
    let part = name(&r.part, &r.part_ref);
    let to: Vec<String> = r.to.iter().zip(&r.to_ref).map(|(ids, rf)| name(ids, rf)).collect();
    let m = if r.part.len() == 1 { None } else { Some(union(solids, &r.part)) };
    let ms = m.as_ref().unwrap_or(&solids[r.part[0]]);
    let targets: Vec<Solid> = r.to.iter().map(|ids| union(solids, ids)).collect();
    let mut res = RelResult {
        kind: r.kind.as_str(),
        part,
        to: to.clone(),
        hard: r.hard,
        ok: true,
        gap_mm: Vec::new(),
        problem: String::new(),
        at: r.at.clone(),
    };
    match r.kind {
        RelKind::Contact | RelKind::Supports => {
            let d = solid_dist(ms, &targets[0], REACH);
            res.gap_mm.push(mm(d));
            if d > TOUCH {
                res.ok = false;
                res.problem = format!("they do not touch: {} apart", gap_text(d));
            } else if r.kind == RelKind::Supports && ms.lo.y >= targets[0].lo.y - TOUCH {
                res.ok = false;
                res.problem = format!(
                    "'{}' does not reach below '{}' (lowest points {:.3} and {:.3} m), so it cannot hold it up",
                    res.part, to[0], ms.lo.y, targets[0].lo.y
                );
            }
        }
        RelKind::Connects => {
            let (ax, lo, hi, c) = ms.long_axis();
            let band = (0.03 * (hi - lo)).max(0.002);
            let cap = |near_lo: bool| {
                let inside = |p: &Vec3| {
                    let t = (*p - c).dot(ax);
                    if near_lo { t <= lo + band } else { t >= hi - band }
                };
                // the end's whole triangles; a pointed end (a cone tip) has none: its points then
                let tris: Vec<Vec3> = ms.tris.iter().filter(|t| t.iter().all(inside)).flatten().copied().collect();
                if tris.is_empty() {
                    (ms.verts.iter().filter(|p| inside(p)).copied().collect::<Vec<Vec3>>(), Vec::new())
                } else {
                    let idx: Vec<u32> = (0..tris.len() as u32).collect();
                    (tris, idx)
                }
            };
            let ends = [cap(true), cap(false)];
            let gap = |e: &(Vec<Vec3>, Vec<u32>), t: &Solid| -> f32 {
                if e.1.is_empty() {
                    // a pointed end: its points against the solid
                    e.0.iter().map(|p| t.point_dist_solid(*p, REACH)).fold(REACH, f32::min)
                } else {
                    let s = Solid::new([(e.0.as_slice(), e.1.as_slice())]);
                    let d = solid_dist(&s, t, REACH);
                    if d > 0.0 && e.0.iter().any(|p| t.contains(*p)) { 0.0 } else { d }
                }
            };
            let g = [[gap(&ends[0], &targets[0]), gap(&ends[1], &targets[1])], [gap(&ends[0], &targets[1]), gap(&ends[1], &targets[0])]];
            // pick the better way round: end 0 on the first target and end 1 on the second, or swapped
            let swap = g[1][0].max(g[1][1]) < g[0][0].max(g[0][1]);
            let (d_first, d_second, e_first, e_second) =
                if swap { (g[1][1], g[1][0], c + ax * hi, c + ax * lo) } else { (g[0][0], g[0][1], c + ax * lo, c + ax * hi) };
            res.gap_mm = vec![mm(d_first), mm(d_second)];
            let mut bad = Vec::new();
            for (d, e, t) in [(d_first, e_first, &to[0]), (d_second, e_second, &to[1])] {
                if d > TOUCH {
                    bad.push(format!("its end at ({:.2}, {:.2}, {:.2}) is {} from '{t}'", e.x, e.y, e.z, gap_text(d)));
                }
            }
            if !bad.is_empty() {
                res.ok = false;
                res.problem = bad.join("; ");
            }
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use crate::{build, script};

    fn analyze(src: &str) -> super::Semantic {
        let mut d = script::run_source(src, "t.luau").unwrap();
        d.root.name.get_or_insert_with(|| "t".to_string()); // as `forge` names the root after the file
        let b = build::build(&d, "t").unwrap();
        super::analyze(&b, &b.world_surfaces())
    }

    #[test]
    fn a_leg_short_of_the_floor_is_caught_and_a_fitted_one_passes() {
        // floor top at y = 0, deck underside at y = 1; the leg runs from y = gap up to the deck
        let scene = |gap: f32| {
            format!(
                "local floor = box{{ name = 'floor', size = {{ 2, 0.1, 2 }}, at = {{ 0, -0.05, 0 }} }}\n\
                 local deck = box{{ name = 'deck', size = {{ 1, 0.05, 1 }}, at = {{ 0, 1.025, 0 }} }}\n\
                 local leg = cyl{{ name = 'leg', r = 0.03, a = {{ 0.3, {gap}, 0.3 }}, b = {{ 0.3, 1.0, 0.3 }}, seg = 8 }}\n\
                 rel.connects('leg', 'floor', 'deck')\n\
                 rel.supports('leg', 'deck', {{ hard = false }})\n\
                 return group{{ floor, deck, leg }}"
            )
        };
        let ok = analyze(&scene(0.0));
        assert!(ok.relations[0].ok, "{:?}", ok.relations[0]);
        assert!(ok.relations[1].ok && !ok.relations[1].hard, "{:?}", ok.relations[1]);
        let bad = analyze(&scene(0.016));
        let r = &bad.relations[0];
        assert!(!r.ok, "{r:?}");
        assert!((r.gap_mm[0] - 16.0).abs() < 0.2 && r.gap_mm[1] < 0.1, "{:?}", r.gap_mm);
        assert!(r.problem.contains("16 mm from") && r.problem.contains("floor'"), "{}", r.problem);
        assert_eq!(r.at.as_deref(), Some("t.luau:4"));
        // the same leg turned upside down in the list of targets still matches its ends
        let swapped = analyze(&scene(0.0).replace("'leg', 'floor', 'deck'", "'leg', 'deck', 'floor'"));
        assert!(swapped.relations[0].ok, "{:?}", swapped.relations[0]);
    }

    #[test]
    fn a_pointed_member_is_measured_from_its_tip() {
        // a cone from the floor up to (just under) the deck: its top end is a point, not a face
        let scene = |gap: f32| {
            format!(
                "rel.connects('prop', 'floor', 'deck')\n\
                 return group{{ box{{ name = 'floor', size = {{ 2, 0.1, 2 }}, at = {{ 0, -0.05, 0 }} }},\n\
                 box{{ name = 'deck', size = {{ 1, 0.05, 1 }}, at = {{ 0, 1.025, 0 }} }},\n\
                 cone{{ name = 'prop', r = 0.05, a = {{ 0, 0, 0 }}, b = {{ 0, {}, 0 }}, seg = 12 }} }}",
                1.0 - gap
            )
        };
        let ok = analyze(&scene(0.0));
        assert!(ok.relations[0].ok, "{:?}", ok.relations[0]);
        let bad = analyze(&scene(0.01));
        assert!(!bad.relations[0].ok && (bad.relations[0].gap_mm[1] - 10.0).abs() < 0.2, "{:?}", bad.relations[0]);
    }

    #[test]
    fn floating_groups_and_hanging_supports() {
        let s = analyze(
            "rel.supports('top', 'base')\n\
             return group{ box{ name = 'base', size = 1, pivot = 'bottom' }, box{ name = 'top', size = 0.5, at = { 0, 1.25, 0 } },\n\
             box{ name = 'a', size = 0.2, at = { 3, 2, 0 } }, box{ name = 'b', size = 0.2, at = { 3, 2.2, 0 } } }",
        );
        assert!(s.support.starts_with("2 of 4 parts"), "{}", s.support);
        assert!(s.warnings.iter().any(|w| w.contains("'t/a' and 1 more parts touching it are floating")), "{:?}", s.warnings);
        // 'top' rests on 'base': it does not reach below it, so it does not support it
        assert!(!s.relations[0].ok && s.relations[0].problem.contains("does not reach below"), "{:?}", s.relations[0]);
    }

    #[test]
    fn bad_relation_names_are_errors() {
        let d = script::run_source("rel.contact('a', 'nope') return group{ box{ name = 'a' } }", "t.luau").unwrap();
        let e = build::build(&d, "t").err().unwrap().to_string();
        assert!(e.contains("no part or group 'nope'") && e.contains("t.luau:1"), "{e}");
        let e = script::run_source("rel.connects('a', 'b') return box{}", "t.luau").unwrap_err().to_string();
        assert!(e.contains("rel.connects") && e.contains("target 2"), "{e}");
    }
}
