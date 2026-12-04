//! IR v1 files and the building generator (src/ir.rs, src/gen_building.luau), end to end through the forge
//! binary. The guide's house builds within its budget with every relation the generator declares holding;
//! the same IR gives the same bytes; a wrong IR file fails with the JSON path of the mistake; requests that
//! contradict each other fail with E_CONSTRAINT; and across a sweep of shapes every member still joins what
//! it holds: braces and balcony brackets are struts between anchor points, so the 16.7 mm gap of the
//! hand-made house (tests/relations.rs) cannot appear.

mod common;
use common::{fails_with, forge, forge_args, Run};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

const GUIDE: &str = include_str!("../examples/medieval_house.json");

fn ir_file(name: &str, src: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("forge-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(format!("{name}.json"));
    std::fs::write(&p, src).unwrap();
    p
}

/// The guide's IR with some fields replaced: `set(&["structure", "floors"], json!(3))`.
fn guide_with(changes: &[(&[&str], Value)]) -> String {
    let mut v: Value = serde_json::from_str(GUIDE).unwrap();
    for (path, x) in changes {
        let (last, up) = path.split_last().unwrap();
        let mut at = &mut v;
        for k in up {
            at = at.get_mut(*k).unwrap();
        }
        at.as_object_mut().unwrap().insert(last.to_string(), x.clone());
    }
    serde_json::to_string_pretty(&v).unwrap()
}

fn run(cmd: &str, name: &str, src: &str) -> Run {
    forge(cmd, &ir_file(name, src), 800, Duration::from_secs(60), &[])
}

fn report(r: &Run) -> Value {
    assert!(r.ok, "{}", r.stderr);
    serde_json::from_str(&r.stdout).unwrap()
}

/// Everything a generated building must satisfy whatever its shape.
fn assert_sound(name: &str, r: &Value) {
    let rels = r["relations"].as_array().unwrap();
    assert!(rels.len() >= 5, "{name}: only {} relations", rels.len());
    for x in rels {
        assert!(x["ok"].as_bool().unwrap(), "{name}: {x}");
    }
    let parts = r["parts"].as_u64().unwrap();
    assert_eq!(r["support"], json!(format!("all {parts} parts reach the ground")), "{name}");
    assert_eq!(r["ground"], json!("on ground (min y = 0)"), "{name}");
    assert_eq!(r["uv"], json!("all parts"), "{name}");
    let warnings: Vec<&str> = r["warnings"].as_array().unwrap().iter().map(|w| w.as_str().unwrap()).collect();
    assert!(warnings.iter().all(|w| w.starts_with("constraint ")), "{name}: {warnings:?}");
}

#[test]
fn the_guide_house_builds_within_its_constraints() {
    let r = report(&run("check", "guide", GUIDE));
    assert_sound("guide", &r);
    assert!(r["tris"].as_u64().unwrap() <= 5000, "{}", r["tris"]);
    let c: Vec<(String, bool, bool)> = r["constraints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["name"].as_str().unwrap().to_string(), c["hard"].as_bool().unwrap(), c["ok"].as_bool().unwrap()))
        .collect();
    assert!(c.contains(&("max_triangles".into(), true, true)) && c.contains(&("generate_uv".into(), true, true)), "{c:?}");
    // what forge cannot make yet is reported, never silently ignored
    assert!(c.contains(&("generate_collision".into(), false, false)) && c.contains(&("lod_levels".into(), false, false)), "{c:?}");
    // the brackets are declared and measured: both ends flush
    let brackets: Vec<&Value> = r["relations"].as_array().unwrap().iter().filter(|x| x["kind"] == "connects").collect();
    assert_eq!(brackets.len(), 2);
    for b in brackets {
        for g in b["gap_mm"].as_array().unwrap() {
            assert!(g.as_f64().unwrap() < 0.5, "{b}");
        }
    }
    // `forge ir` shows the expansion: the normalized IR, the node tree and the relations
    let g = report(&run("ir", "guide", GUIDE));
    assert_eq!(g["ir"]["structure"]["floor_height"], json!(2.8));
    assert_eq!(g["ir"]["materials"]["walls"]["color"], json!("#e6d8b8"));
    let lines: Vec<&str> = g["graph"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
    assert_eq!(lines[0], "medieval_house");
    assert_eq!(lines.iter().filter(|l| l.trim_start().starts_with("window_")).count(), 6);
    assert!(lines.contains(&"    bracket_L: box, dark_wood"), "{lines:?}");
    assert_eq!(g["relations"].as_array().unwrap().len(), r["relations"].as_array().unwrap().len());
}

#[test]
fn the_same_ir_gives_the_same_bytes() {
    // the same file name in separate folders (the file name names the glb's scene)
    let glb = |dir: &str, src: &str| -> Vec<u8> {
        let d = std::env::temp_dir().join(format!("forge-tests-{}", std::process::id())).join(dir);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("house.json");
        std::fs::write(&p, src).unwrap();
        let out = d.join("out");
        let r = forge_args(&["build", p.to_str().unwrap(), "--out", out.to_str().unwrap()], 800, Duration::from_secs(60), &[]);
        assert!(r.ok, "{}", r.stderr);
        std::fs::read(out.join("house.glb")).unwrap()
    };
    let a = glb("same_a", GUIDE);
    let b = glb("same_b", GUIDE);
    assert!(a == b, "two builds of one IR differ");
    // another seed moves the chimney or turns the braces, nothing else
    let c = glb("same_c", &guide_with(&[(&["seed"], json!(7))]));
    assert!(a != c);
    assert!((a.len() as i64 - c.len() as i64).abs() < 64, "{} vs {}", a.len(), c.len());
}

#[test]
fn a_wrong_ir_file_names_the_json_path() {
    let r = run("check", "typo", &guide_with(&[(&["structure", "flors"], json!(2))]));
    fails_with(&r, "E_SCHEMA", &["typo.json", "$.structure.flors: unknown field (did you mean 'floors'?)"]);
    let r = run("check", "range", &guide_with(&[(&["structure", "floors"], json!(9))]));
    fails_with(&r, "E_SCHEMA", &["$.structure.floors: must be 1..4, got 9"]);
    let r = run("check", "preset", &guide_with(&[(&["materials", "roof"], json!("red_tile"))]));
    fails_with(&r, "E_SCHEMA", &["$.materials.roof: unknown material 'red_tile' (did you mean 'red_tiles'?)"]);
    let r = run("check", "broken", "{ \"schema_version\": 1,\n  \"asset\": \"x\",,\n}");
    fails_with(&r, "E_SYNTAX", &["broken.json", "line 2"]);
    let r = run("ir", "nogen", &GUIDE.replace("\"generator\": \"building\",", ""));
    fails_with(&r, "E_SCHEMA", &["$.generator: missing"]);
    // knobs belong to .luau scenes: an IR file states its values itself
    let p = ir_file("knob", GUIDE);
    let r = forge_args(&["check", p.to_str().unwrap(), "--param", "floors=3"], 300, Duration::from_secs(10), &[]);
    fails_with(&r, "E_PARAM", &["IR file"]);
    let jobs = p.with_extension("jobs");
    std::fs::write(&jobs, "{\"id\": \"a\", \"params\": {}}\n").unwrap();
    let r = forge_args(&["batch", p.to_str().unwrap(), "--jobs", jobs.to_str().unwrap()], 300, Duration::from_secs(10), &[]);
    fails_with(&r, "E_PARAM", &["IR file"]);
}

#[test]
fn requests_that_contradict_each_other_are_refused() {
    let r = run("check", "lone", &guide_with(&[(&["structure", "floors"], json!(1)), (&["parts", "timber_frame"], json!(false))]));
    fails_with(&r, "E_CONSTRAINT", &["lone.json: building: parts.balcony needs structure.floors >= 2"]);
    let r = run("check", "glassy", &guide_with(&[(&["parts", "windows"], json!(40))]));
    fails_with(&r, "E_CONSTRAINT", &["parts.windows = 40 does not fit", "free bays"]);
    let r = run(
        "check",
        "stone",
        &guide_with(&[(&["structure", "floors"], json!(1)), (&["parts", "balcony"], json!(false))]),
    );
    fails_with(&r, "E_CONSTRAINT", &["parts.timber_frame needs a plaster floor"]);
    // a budget the model breaks: `check` warns, `build` exports nothing
    let tight = guide_with(&[(&["constraints", "max_triangles"], json!(500))]);
    let r = report(&run("check", "tight", &tight));
    assert!(r["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().starts_with("constraint max_triangles:")), "{r}");
    let p = ir_file("tight", &tight);
    let out = p.parent().unwrap().join("out_tight");
    let b = forge_args(&["build", p.to_str().unwrap(), "--out", out.to_str().unwrap()], 800, Duration::from_secs(60), &[]);
    fails_with(&b, "E_CONSTRAINT", &["1 constraint(s) failed, nothing exported", "over the limit of 500"]);
    assert!(!out.join("tight.glb").exists());
}

#[test]
fn members_join_across_shapes() {
    // corners of the parameter space; each must come out whole, grounded and with every relation holding
    let shapes: &[(&str, Value, Value)] = &[
        ("cottage", json!({ "floors": 1, "width": 3, "depth": 3, "roof": "flat" }), json!({ "windows": 2, "balcony": false, "timber_frame": false })),
        ("narrow", json!({ "floors": 2, "width": 3, "depth": 20, "jetty": 0.6, "roof_pitch": 60, "overhang": 0 }), json!({ "windows": 6 })),
        ("wide", json!({ "floors": 2, "width": 20, "depth": 20, "jetty": 0.6, "roof_pitch": 15, "overhang": 1 }), json!({ "windows": 20 })),
        ("tall", json!({ "floors": 3, "width": 7, "depth": 9, "floor_height": 4, "jetty": 0.3, "roof_pitch": 60 }), json!({ "windows": 12 })),
        (
            "tower",
            json!({ "floors": 4, "width": 5, "depth": 12, "floor_height": 2.4, "jetty": 0.15, "roof": "flat" }),
            json!({ "windows": 16, "stone_base": false }),
        ),
        ("flush", json!({ "floors": 2, "width": 4, "depth": 5, "jetty": 0 }), json!({ "windows": 4 })),
        ("hall", json!({ "floors": 1, "width": 12, "depth": 6 }), json!({ "windows": 4, "balcony": false, "stone_base": false })),
        ("bare", json!({ "floors": 2 }), json!({ "windows": 0, "door": false, "chimney": false, "timber_frame": false })),
    ];
    for (i, (name, structure, parts)) in shapes.iter().enumerate() {
        let mut p: Value = serde_json::from_str(GUIDE).unwrap();
        p["parts"].as_object_mut().unwrap().extend(parts.as_object().unwrap().clone());
        let src = guide_with(&[
            (&["structure"], structure.clone()),
            (&["parts"], p["parts"].clone()),
            (&["seed"], json!(i * 7919)),
            (&["constraints"], json!({})),
        ]);
        let r = report(&run("check", name, &src));
        assert_sound(name, &r);
        let want = parts["windows"].as_u64().unwrap();
        let g = report(&run("ir", name, &src));
        let got = g["graph"].as_array().unwrap().iter().filter(|l| l.as_str().unwrap().trim_start().starts_with("window_")).count();
        assert_eq!(got as u64, want, "{name}: windows");
    }
}

#[test]
fn a_scene_can_place_buildings_too() {
    // building{} in a Luau scene: same sections, same checks; its relations name parts as the scene wrote them
    let src = "local a = building{ name = 'inn', seed = 3, structure = { floors = 3, width = 8 }, parts = { timber_frame = true, windows = 10 } }\n\
               local b = building{ name = 'shed', at = { 12, 0, 0 }, rot = { 0, 90, 0 }, structure = { floors = 1, roof = 'flat' }, parts = { windows = 1 } }\n\
               return group{ a, b }\n";
    let r = report(&forge("check", &common::scene_file("street", src), 800, Duration::from_secs(60), &[]));
    assert_sound("street", &r);
    let r = forge("check", &common::scene_file("street_typo", "return building{ structure = { flors = 2 } }"), 300, Duration::from_secs(10), &[]);
    fails_with(&r, "E_PARAM", &["street_typo.luau:1", "building: structure.flors: unknown field (did you mean 'floors'?)"]);
    let r = forge("check", &common::scene_file("street_lone", "return building{ structure = { floors = 1 }, parts = { balcony = true } }"), 300, Duration::from_secs(10), &[]);
    fails_with(&r, "E_CONSTRAINT", &["street_lone.luau:1", "parts.balcony needs structure.floors >= 2"]);
}
