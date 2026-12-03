//! Relations on a real asset: the hand-written baseline house (bench/baseline-2026-12-04/house.luau).
//! Its balcony brackets are knee braces from the ground-floor wall up to the deck. Declared with
//! `rel.connects`, the check measures each end on the real surfaces: the original stops 16.7 mm short of
//! the wall (invisible in renders, missed by bounding boxes), a bracket turned the wrong way (+40° instead
//! of -40°) leaves its outer end over half a metre under the deck, and a fitted one passes.
//! `forge build` exports nothing while a hard relation fails.

mod common;
use common::{fails_with, forge, forge_args, scene_file};
use std::time::Duration;

const RELS: &str = "rel.connects(\"bracket_L\", \"ground_walls\", \"deck\")\nrel.connects(\"bracket_R\", \"ground_walls\", \"deck\")\n";
const BRACKET: &str = "UD / 2 + 0.3 }, rot = { -40, 0, 0 } }";

fn house(variant: &str) -> String {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/bench/baseline-2026-12-04/house.luau")).unwrap();
    assert_eq!(src.matches(BRACKET).count(), 2, "the baseline house changed");
    let i = src.find("return group{ name = \"medieval_house\"").unwrap();
    let src = format!("{}{RELS}{}", &src[..i], &src[i..]);
    let to = match variant {
        "orig" => BRACKET.to_string(),
        "inverted" => BRACKET.replace("-40", "40"),
        "fitted" => BRACKET.replace("0.3 }", "0.2835 }"),
        _ => unreachable!(),
    };
    src.replace(BRACKET, &to)
}

/// (ok, gap to each target in mm) of every relation in a `forge check` report
fn relations(stdout: &str) -> Vec<(bool, Vec<f64>)> {
    let v: serde_json::Value = serde_json::from_str(stdout).unwrap();
    v["relations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["ok"].as_bool().unwrap(), r["gap_mm"].as_array().unwrap().iter().map(|g| g.as_f64().unwrap()).collect()))
        .collect()
}

fn check(variant: &str) -> Vec<(bool, Vec<f64>)> {
    let r = forge("check", &scene_file(&format!("house_{variant}"), &house(variant)), 600, Duration::from_secs(30), &[]);
    assert!(r.ok, "{}", r.stderr);
    let rel = relations(&r.stdout);
    assert_eq!(rel.len(), 2, "{}", r.stdout);
    rel
}

#[test]
fn bracket_ends_are_measured_on_the_baseline_house() {
    // original: the deck end sits on the deck, the wall end is 16.7 mm off the wall
    for (ok, gap) in check("orig") {
        assert!(!ok && (gap[0] - 16.7).abs() < 0.5 && gap[1] < 0.5, "{gap:?}");
    }
    // turned the wrong way: the outer end hangs far under the deck
    for (ok, gap) in check("inverted") {
        assert!(!ok && gap[1] > 500.0, "{gap:?}");
    }
    // moved 16.5 mm towards the wall: both ends touch
    for (ok, gap) in check("fitted") {
        assert!(ok && gap[0] < 3.0 && gap[1] < 3.0, "{gap:?}");
    }
}

#[test]
fn build_exports_nothing_while_a_hard_relation_fails() {
    let p = scene_file("house_inverted", &house("inverted"));
    let out = p.parent().unwrap().join("out_inverted");
    let r = forge_args(&["build", p.to_str().unwrap(), "--out", out.to_str().unwrap()], 600, Duration::from_secs(30), &[]);
    fails_with(&r, "E_CONSTRAINT", &["2 hard relation(s) failed, nothing exported", "house_inverted.luau:", "mm from"]);
    assert!(!out.join("house_inverted.glb").exists());
    // the same failures as soft relations only warn, and the model is exported
    let soft = house("inverted").replace("\"deck\")\n", "\"deck\", { hard = false })\n");
    let p = scene_file("house_soft", &soft);
    let out = p.parent().unwrap().join("out_soft");
    let r = forge_args(&["build", p.to_str().unwrap(), "--out", out.to_str().unwrap()], 600, Duration::from_secs(30), &[]);
    assert!(r.ok, "{}", r.stderr);
    assert!(out.join("house_soft.glb").exists());
    assert!(r.stdout.contains("relation connects 'medieval_house/balcony/bracket_L'"), "{}", r.stdout);
}
