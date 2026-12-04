//! The game-ready pack (`forge pack`, src/pack.rs) end to end through the forge binary: the guide's house
//! packs into LOD0 with one draw call per material and no covered faces, a far level that meets its triangle
//! target without losing the silhouette and keeps the timber frame as cards, convex collision pieces Godot turns
//! into static shapes, a thumbnail, a preview, the normalized IR, metadata, the quality report and a license;
//! the same source gives the same files; an animated asset keeps its clip on a merged moving node and the faces
//! between parts that move apart; a level that would be a near copy of the one above is not made; covered faces
//! go and timber on a wall becomes cards; sculpts and round primitives are made again coarser for the lower
//! levels; collision follows what a player meets (thin parts that touch share a hull, courses of a wall merge, an
//! L keeps its corner, `collide = false` gets nothing); and the options are checked.

mod common;
use common::{fails_with, forge_args, scene_file, Run};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

const GUIDE: &str = include_str!("../examples/medieval_house.json");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("forge-tests-{}", std::process::id())).join(name);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn pack(src: &Path, out: &Path, extra: &[&str]) -> Run {
    let mut args = vec!["pack", src.to_str().unwrap(), "--out", out.to_str().unwrap()];
    args.extend_from_slice(extra);
    forge_args(&args, 1500, Duration::from_secs(120), &[])
}

fn asset(r: &Run) -> Value {
    assert!(r.ok, "{}", r.stderr);
    serde_json::from_str::<Value>(&r.stdout).unwrap()["asset"].clone()
}

/// The JSON chunk of a .glb file.
fn glb_json(p: &Path) -> Value {
    let b = std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    assert_eq!(&b[0..4], b"glTF", "{}", p.display());
    let len = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
    assert_eq!(&b[16..20], b"JSON");
    serde_json::from_slice(&b[20..20 + len]).unwrap()
}

fn png_size(p: &Path) -> (u32, u32) {
    let b = std::fs::read(p).unwrap();
    assert_eq!(&b[1..4], b"PNG", "{}", p.display());
    (u32::from_be_bytes(b[16..20].try_into().unwrap()), u32::from_be_bytes(b[20..24].try_into().unwrap()))
}

fn lods(a: &Value) -> Vec<Value> {
    a["lods"].as_array().unwrap().clone()
}

#[test]
fn the_guide_house_packs_into_a_game_ready_folder() {
    let dir = tmp("pack_house");
    let src = dir.join("house.json");
    std::fs::write(&src, GUIDE).unwrap();
    let a = asset(&pack(&src, &dir.join("out"), &["--license", "CC0-1.0"]));
    let p = dir.join("out/house");
    for f in [
        "house_LOD0.glb",
        "house_LOD1.glb",
        "house_collision.glb",
        "thumbnail.png",
        "preview.png",
        "house.ir.json",
        "asset.json",
        "quality.json",
        "LICENSE.txt",
    ] {
        assert!(p.join(f).is_file(), "{f} missing");
    }
    // LOD0: one node, one mesh, a primitive per material; the faces nobody sees left out (the backs of the timber
    // sunk into the walls, the faces where parts meet): over a third of the 1520 built triangles
    let mats = a["materials"].as_array().unwrap().len();
    let ls = lods(&a);
    assert_eq!(ls[0]["draw_calls"].as_u64().unwrap() as usize, mats);
    assert!(ls[0]["covered_faces_left_out"].as_u64().unwrap() >= 500, "{}", ls[0]);
    assert_eq!(ls[0]["tris"].as_u64().unwrap() + ls[0]["covered_faces_left_out"].as_u64().unwrap(), 1520);
    let g = glb_json(&p.join("house_LOD0.glb"));
    assert_eq!(g["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(g["meshes"].as_array().unwrap().len(), 1);
    assert_eq!(g["meshes"][0]["primitives"].as_array().unwrap().len(), mats);
    assert!(g["meshes"][0]["primitives"].as_array().unwrap().iter().all(|pr| pr["attributes"]["TEXCOORD_0"].is_number()));
    // the far level: under its target with the silhouette kept, the timber frame still on the walls as cards;
    // a third level would keep over 75 % of it, so it is not made, and the notes say so
    assert_eq!(ls.len(), 2, "{ls:?}");
    assert!(!p.join("house_LOD2.glb").exists());
    let l1 = &ls[1];
    assert!(l1["tris"].as_u64().unwrap() * 2 < ls[0]["tris"].as_u64().unwrap(), "{l1}");
    assert_eq!(l1["met"], true, "{l1}");
    assert!(l1["silhouette"].as_f64().unwrap() >= 0.9, "{l1}");
    assert!(l1["tris"].as_u64() <= l1["target"].as_u64(), "{l1}");
    assert!(l1["parts_as_cards"].as_u64().unwrap() >= 40, "{l1}");
    assert!(a["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().starts_with("LOD2 not made: it would keep")), "{}", a["notes"]);
    // collision: a few convex pieces, each a node Godot makes a static shape of
    let col = &a["collision"];
    let g = glb_json(&p.join("house_collision.glb"));
    let names: Vec<&str> = g["nodes"].as_array().unwrap().iter().filter_map(|n| n["mesh"].as_u64().map(|_| n["name"].as_str().unwrap())).collect();
    assert_eq!(names.len() as u64, col["pieces"].as_u64().unwrap());
    assert!((3..=12).contains(&names.len()) && names.iter().all(|n| n.ends_with("-convcolonly")), "{names:?}");
    // frames, timber and sills lie on the walls: the walls' piece covers them
    assert!(col["counts"]["thin_parts_covered"].as_u64().unwrap() >= 50, "{col}");
    // what a player meets: the railing stops a fall from the balcony, while the space under the balcony, in
    // front of the door, stays open (the pieces are boxes or hulls near their boxes here)
    let boxes: Vec<([f64; 3], [f64; 3])> = g["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["mesh"].as_u64())
        .map(|m| {
            let acc = &g["accessors"][g["meshes"][m as usize]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
            let v = |k: &str| -> [f64; 3] { std::array::from_fn(|i| acc[k][i].as_f64().unwrap()) };
            (v("min"), v("max"))
        })
        .collect();
    let solid = |p: [f64; 3]| boxes.iter().any(|(lo, hi)| (0..3).all(|k| lo[k] <= p[k] && p[k] <= hi[k]));
    assert!(solid([0.0, 3.6, 4.8]), "balcony railing: {boxes:?}");
    assert!(!solid([0.0, 1.2, 4.6]), "in front of the door: {boxes:?}");
    // the requirements the IR states are met by the pack but its 3 levels: two are made, and the one warning says why
    let q = &a["quality"];
    let cs = q["constraints"].as_array().unwrap();
    assert!(cs.iter().all(|c| c["ok"] == true || c["name"] == "lod_levels"), "{q}");
    let lod = cs.iter().find(|c| c["name"] == "lod_levels").unwrap();
    assert_eq!(lod["ok"], false);
    let why = lod["detail"].as_str().unwrap();
    assert!(why.starts_with("3 levels asked, 2 made") && why.contains("LOD2 not made"), "{why}");
    assert_eq!(q["warnings"], 1);
    assert_eq!(q["relations"], "23/23 hold");
    let quality: Value = serde_json::from_str(&std::fs::read_to_string(p.join("quality.json")).unwrap()).unwrap();
    let warned = quality["warnings"].as_array().unwrap();
    assert!(warned.len() == 1 && warned[0].as_str().unwrap().starts_with("constraint lod_levels (soft)"), "{warned:?}");
    // metadata a game needs, numbers in their short form
    assert_eq!(a["units"], "meters");
    assert_eq!(a["up"], "+Y");
    assert_eq!(a["source"]["generator"], "building");
    assert_eq!(a["source"]["seed"], 42);
    assert_eq!(a["size_m"], serde_json::json!([7.257, 9.251, 9.6]));
    assert_eq!(a["license"], "CC0-1.0");
    assert!(std::fs::read_to_string(p.join("LICENSE.txt")).unwrap().starts_with("CC0-1.0\n"));
    assert_eq!(png_size(&p.join("thumbnail.png")), (512, 512));
    // the IR in the pack is the source, normalized: it validates and packs to the same model
    let again = asset(&pack(&p.join("house.ir.json"), &dir.join("again"), &[]));
    assert_eq!(lods(&again)[0]["tris"], ls[0]["tris"]);
}

#[test]
fn the_same_source_gives_the_same_pack() {
    let mut files = Vec::new();
    for d in ["same_a", "same_b"] {
        let dir = tmp(d);
        let src = dir.join("house.json");
        std::fs::write(&src, GUIDE).unwrap();
        asset(&pack(&src, &dir.join("out"), &[]));
        files.push(dir.join("out/house"));
    }
    for f in ["house_LOD0.glb", "house_LOD1.glb", "house_collision.glb", "house.ir.json", "asset.json", "quality.json", "LICENSE.txt"] {
        assert!(std::fs::read(files[0].join(f)).unwrap() == std::fs::read(files[1].join(f)).unwrap(), "{f} differs");
    }
}

const CRATE: &str = r##"
local wood = mat{ name = "wood", color = "#8a5a32" }
local iron = mat{ name = "iron", color = "#4a4d52", metal = 0.9 }
clip{ name = "open", length = 1.0,
	{ node = "lid", rot = { { 0, { 0, 0, 0 } }, { 1.0, { -90, 0, 0 } } } },
}
return group{ name = "crate",
	box{ name = "body", size = { 0.8, 0.5, 0.5 }, at = { 0, 0.25, 0 }, mat = wood },
	box{ name = "band_l", size = { 0.04, 0.52, 0.52 }, at = { -0.3, 0.26, 0 }, mat = iron },
	box{ name = "band_r", size = { 0.04, 0.52, 0.52 }, at = { 0.3, 0.26, 0 }, mat = iron },
	group{ name = "lid", at = { 0, 0.5, -0.25 },
		box{ name = "top", size = { 0.8, 0.06, 0.5 }, at = { 0, 0.03, 0.25 }, mat = wood },
		box{ name = "strap", size = { 0.04, 0.07, 0.52 }, at = { 0, 0.035, 0.25 }, mat = iron },
	},
}
"##;

#[test]
fn an_animated_asset_keeps_its_clip_on_a_merged_moving_node() {
    let dir = tmp("pack_crate");
    let a = asset(&pack(&scene_file("crate", CRATE), &dir, &["--lods", "1"]));
    // the root holds what stays still, the lid what moves with it: two materials each
    assert_eq!(lods(&a)[0]["draw_calls"], 4);
    // the lid lies on the body, but it opens: the faces where they meet stay
    assert_eq!(lods(&a)[0]["covered_faces_left_out"], 0);
    let g = glb_json(&dir.join("crate/crate_LOD0.glb"));
    let nodes = g["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 2, "{nodes:?}");
    assert_eq!(nodes[1]["name"], "lid");
    assert!(nodes.iter().all(|n| n["mesh"].is_number()));
    assert_eq!(g["meshes"][nodes[1]["mesh"].as_u64().unwrap() as usize]["primitives"].as_array().unwrap().len(), 2);
    let anim = &g["animations"][0];
    assert_eq!(anim["name"], "open");
    assert!(anim["channels"].as_array().unwrap().iter().all(|c| c["target"]["node"] == 1), "{anim}");
    // the collision pieces are the rest pose: the body and the lid; the bands lie within the body's piece
    let froms: Vec<&str> = a["collision"]["list"].as_array().unwrap().iter().map(|p| p["from"].as_str().unwrap()).collect();
    assert_eq!(froms, ["crate/body", "crate/lid/top"]);
}

#[test]
fn a_level_that_would_be_a_near_copy_is_not_made() {
    // boxes only, nothing thin enough to drop or card: LOD1 would be LOD0 again, so it is not made, and says why
    let dir = tmp("pack_boxes");
    let a = asset(&pack(&scene_file("crate2", CRATE), &dir, &["--lods", "2"]));
    assert_eq!(lods(&a).len(), 1);
    assert_eq!(a["levels_asked"], 2);
    assert!(!dir.join("crate/crate_LOD1.glb").exists());
    assert!(
        a["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().starts_with("LOD1 not made: it would keep 60 of LOD0's 60 triangles")),
        "{}",
        a["notes"]
    );
}

const PLANKS: &str = r##"
local wood = mat{ name = "wood", color = "#8a5a32" }
local plaster = mat{ name = "plaster", color = "#e8dcc0" }
return group{ name = "planks",
	box{ name = "wall", size = { 4, 2.5, 0.3 }, at = { 0, 1.25, 0 }, mat = plaster },
	group{ name = "timber", mat = wood,
		box{ name = "post_1", size = { 0.18, 2.0, 0.08 }, at = { -1.5, 1.25, 0.18 } },
		box{ name = "post_2", size = { 0.18, 2.0, 0.08 }, at = { -0.5, 1.25, 0.18 } },
		box{ name = "post_3", size = { 0.18, 2.0, 0.08 }, at = { 0.5, 1.25, 0.18 } },
		box{ name = "post_4", size = { 0.18, 2.0, 0.08 }, at = { 1.5, 1.25, 0.18 } },
	},
	box{ name = "crate_low", size = { 0.6, 0.6, 0.6 }, at = { 3, 0.3, 0 }, mat = wood },
	box{ name = "crate_high", size = { 0.6, 0.6, 0.6 }, at = { 3, 0.9, 0 }, mat = wood },
}
"##;

#[test]
fn covered_faces_go_and_timber_on_a_wall_becomes_cards() {
    // LOD0 leaves out what nobody can see: the backs of the posts, sunk 1 cm into the wall, and the faces where the
    // crates meet (4 x 2 + 2 x 2 of the 84 built triangles)
    let dir = tmp("pack_planks");
    let a = asset(&pack(&scene_file("planks", PLANKS), &dir, &["--lods", "2", "--ratios", "0.6"]));
    let ls = lods(&a);
    assert_eq!(ls[0]["covered_faces_left_out"], 12, "{}", ls[0]);
    assert_eq!(ls[0]["tris"], 72);
    // LOD1 aims at 43: each post becomes its front face, two triangles, and nothing is dropped
    assert_eq!(ls[1]["parts_as_cards"], 4, "{}", ls[1]);
    assert_eq!(ls[1]["parts_dropped"], 0);
    assert_eq!(ls[1]["tris"], 40);
    assert_eq!(ls[1]["met"], true);
    // at 29 cards are not enough: the posts go, the crates are too thick to, and the level says it is over
    let b = asset(&pack(&scene_file("planks2", PLANKS), &tmp("pack_planks2"), &["--lods", "2", "--ratios", "0.4"]));
    let l1 = &lods(&b)[1];
    assert_eq!(l1["parts_dropped"], 4, "{l1}");
    assert_eq!(l1["met"], false);
    assert!(b["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().starts_with("LOD1: 32 triangles, over its target 29")), "{}", b["notes"]);
}

const ROUND: &str = r##"
local stone = mat{ name = "stone", color = "#66625b" }
local metal = mat{ name = "metal", color = "#888c90", metal = 0.8 }
return group{ name = "round",
	sculpt{ name = "blob", voxel = 0.02, tris = 3000, mat = stone,
		S.ellipsoid{ at = { 0, 0.3, 0 }, r = { 0.5, 0.3, 0.4 } },
		S.ellipsoid{ at = { 0.3, 0.25, 0.1 }, r = { 0.3, 0.25, 0.25 }, blend = 0.15 },
	},
	sphere{ name = "ball", r = 0.4, seg = 48, at = { 1.4, 0.4, 0 }, mat = metal },
	cyl{ name = "post", r = 0.2, h = 1.5, seg = 64, at = { -1.4, 0.75, 0 }, mat = metal },
}
"##;

#[test]
fn sculpts_and_round_primitives_are_made_again_coarser() {
    let dir = tmp("pack_round");
    let a = asset(&pack(&scene_file("round", ROUND), &dir, &[]));
    let ls = lods(&a);
    for l in &ls[1..] {
        assert_eq!(l["met"], true, "{l}");
        assert_eq!(l["parts_dropped"], 0, "{l}");
        assert!(l["silhouette"].as_f64().unwrap() >= 0.9, "{l}");
    }
    assert!(ls[2]["tris"].as_u64().unwrap() * 3 < ls[0]["tris"].as_u64().unwrap(), "{ls:?}");
    // UVs survive: the lower levels are made, not decimated
    let g = glb_json(&dir.join("round/round_LOD2.glb"));
    assert!(g["meshes"][0]["primitives"].as_array().unwrap().iter().all(|pr| pr["attributes"]["TEXCOORD_0"].is_number()));
    // the blob is no box: its piece is its hull; the ball and the post are their own meshes or hulls
    let shapes: Vec<&str> = a["collision"]["list"].as_array().unwrap().iter().map(|p| p["shape"].as_str().unwrap()).collect();
    assert_eq!(shapes.len(), 3, "{shapes:?}");
    assert!(shapes.iter().all(|s| *s != "oriented box"), "{shapes:?}");
    assert!(a["collision"]["list"].as_array().unwrap().iter().all(|p| p["tris"].as_u64().unwrap() <= 250));
}

const YARD: &str = r##"
local wood = mat{ name = "wood", color = "#8a5a32" }
local stone = mat{ name = "stone", color = "#8c877c" }
local leaf = mat{ name = "leaf", color = "#3c6a3a" }
local legs = {}
for i, p in ipairs({ { -0.5, -0.1 }, { 0.5, -0.1 }, { -0.5, 0.1 }, { 0.5, 0.1 } }) do
	legs[i] = box{ name = "leg_" .. i, size = { 0.06, 0.45, 0.06 }, at = { p[1], 0.225, p[2] }, mat = wood }
end
return group{ name = "yard",
	-- a bench of thin parts that touch: one hull
	group{ name = "bench", at = { -2.5, 0, 0 },
		box{ name = "plank_a", size = { 1.2, 0.04, 0.14 }, at = { 0, 0.47, -0.07 }, mat = wood },
		box{ name = "plank_b", size = { 1.2, 0.04, 0.14 }, at = { 0, 0.47, 0.07 }, mat = wood },
		unpack(legs),
	},
	-- three courses of a wall: their hull is a box, so they merge
	group{ name = "wall", at = { 1, 0, 0 },
		box{ name = "low", size = { 2, 0.5, 0.4 }, at = { 0, 0.25, 0 }, mat = stone },
		box{ name = "mid", size = { 2, 0.5, 0.4 }, at = { 0, 0.75, 0 }, mat = stone },
		box{ name = "top", size = { 2, 0.5, 0.4 }, at = { 0, 1.25, 0 }, mat = stone },
	},
	-- an L: the hull of the two blocks would fill the corner a player stands in, so they stay apart
	group{ name = "ell", at = { 0, 0, 3 },
		box{ name = "foot", size = { 2, 0.4, 0.4 }, at = { 0, 0.2, 0 }, mat = stone },
		box{ name = "post", size = { 0.4, 2, 0.4 }, at = { -0.8, 1.4, 0 }, mat = stone },
	},
	-- leaves stop no one
	group{ name = "bush", at = { 3, 0, 3 }, collide = false,
		sphere{ name = "ball", r = 0.5, at = { 0, 0.5, 0 }, mat = leaf },
	},
}
"##;

#[test]
fn collision_pieces_follow_what_a_player_meets() {
    let dir = tmp("pack_yard");
    let a = asset(&pack(&scene_file("yard", YARD), &dir, &["--lods", "1"]));
    let col = &a["collision"];
    let list = col["list"].as_array().unwrap();
    let of = |prefix: &str| -> Vec<&Value> { list.iter().filter(|p| p["from"].as_str().unwrap().starts_with(prefix)).collect() };
    // the bench: its six thin parts share one hull
    let bench = of("yard/bench/");
    assert_eq!(bench.len(), 1, "{col}");
    assert_eq!(bench[0]["shape"], "hull of touching thin parts");
    assert_eq!(bench[0]["parts"], 6);
    // the wall: one block made of three courses
    let wall = of("yard/wall/");
    assert_eq!(wall.len(), 1, "{col}");
    assert_eq!(wall[0]["shape"], "merged hull");
    assert_eq!(wall[0]["parts"], 3);
    assert_eq!(wall[0]["tris"], 12);
    // the L keeps its corner open
    assert_eq!(of("yard/ell/").len(), 2, "{col}");
    // the bush gets nothing
    assert!(of("yard/bush").is_empty(), "{col}");
    assert_eq!(col["counts"]["parts_set_not_to_collide"], 1);
    assert_eq!(col["pieces"], 4);
    assert!(list.iter().all(|p| p["tris"].as_u64().unwrap() <= 250));
    // and the collision file holds just those pieces
    let g = glb_json(&dir.join("yard/yard_collision.glb"));
    let meshes = g["nodes"].as_array().unwrap().iter().filter(|n| n["mesh"].is_number()).count();
    assert_eq!(meshes, 4);
}

#[test]
fn collide_must_be_true_or_false() {
    let r = forge_args(
        &["build", scene_file("bad_collide", "return box{ size = 1, collide = \"no\" }").to_str().unwrap(), "--out", tmp("bad_collide").to_str().unwrap()],
        1500,
        Duration::from_secs(60),
        &[],
    );
    fails_with(&r, "E_PARAM", &["'collide' must be true or false"]);
}

#[test]
fn pack_options_are_checked() {
    let dir = tmp("pack_opts");
    let src = scene_file("opts", CRATE);
    fails_with(&pack(&src, &dir, &["--lods", "5"]), "E_PARAM", &["--lods 5", "1 to 4"]);
    fails_with(&pack(&src, &dir, &["--ratios", "0.5,0.7"]), "E_PARAM", &["smaller than the one before"]);
    fails_with(&pack(&src, &dir, &["--lods", "3", "--ratios", "0.5"]), "E_PARAM", &["3 levels need 2 ratios"]);
    fails_with(&pack(&src, &dir, &["--draft"]), "E_PARAM", &["leave out --draft"]);
    // no collision asked for: no file; the IR's requirement then says so
    let ir = tmp("pack_nocol").join("house.json");
    std::fs::write(&ir, GUIDE).unwrap();
    let a = asset(&pack(&ir, &tmp("pack_nocol").join("out"), &["--collision", "false"]));
    assert!(a["collision"].is_null());
    assert!(!tmp("pack_nocol").join("out/house/house_collision.glb").exists());
    let c = a["quality"]["constraints"].as_array().unwrap().iter().find(|c| c["name"] == "generate_collision").unwrap().clone();
    assert_eq!(c["ok"], false);
    // that, and the IR's 3 levels (two made)
    assert_eq!(a["quality"]["warnings"], 2);
}
