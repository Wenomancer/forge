//! Invalid and hostile scene inputs: each must fail fast with the right error code, never exhaust memory.
//! Every forge run here is watched: if it grows past its memory cap or runs too long it is killed and the
//! test fails, so a regression in the limits cannot freeze the machine (2026-12-04: `seg = 100000` did).

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

struct Run {
    ok: bool,
    stdout: String,
    stderr: String,
    peak_mb: u64,
    secs: f64,
}

fn scene_file(name: &str, src: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("forge-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(format!("{name}.luau"));
    std::fs::write(&p, src).unwrap();
    p
}

fn rss_mb(pid: u32) -> u64 {
    let out = Command::new("ps").args(["-o", "rss=", "-p", &pid.to_string()]).output();
    out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// `forge <cmd> <scene>` with a memory cap (MB) and a time cap; panics if the run hits either.
fn forge(cmd: &str, scene: &PathBuf, cap_mb: u64, cap: Duration, env: &[(&str, &str)]) -> Run {
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_forge"))
        .args([cmd, scene.to_str().unwrap()])
        .envs(env.iter().copied())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut peak = 0;
    let status = loop {
        if let Some(st) = child.try_wait().unwrap() {
            break st;
        }
        peak = peak.max(rss_mb(child.id()));
        if peak > cap_mb || start.elapsed() > cap {
            child.kill().ok();
            child.wait().ok();
            panic!("guard: killed forge {cmd} {} at {peak} MB after {:.1} s", scene.display(), start.elapsed().as_secs_f64());
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let (mut stdout, mut stderr) = (String::new(), String::new());
    child.stdout.take().unwrap().read_to_string(&mut stdout).unwrap();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    Run { ok: status.success(), stdout, stderr, peak_mb: peak, secs: start.elapsed().as_secs_f64() }
}

fn check(name: &str, src: &str) -> Run {
    forge("check", &scene_file(name, src), 300, Duration::from_secs(10), &[])
}

/// The run failed with `code`, and the message contains every piece of `has`.
fn fails_with(r: &Run, code: &str, has: &[&str]) {
    assert!(!r.ok, "expected {code}, but it succeeded: {}", r.stdout);
    let first = r.stderr.lines().find(|l| l.starts_with("error[")).unwrap_or("");
    assert!(first.starts_with(&format!("error[{code}]: ")), "expected {code}, got: {}", r.stderr);
    for h in has {
        assert!(r.stderr.contains(h), "'{h}' missing from: {}", r.stderr);
    }
}

#[test]
fn huge_segment_count_fails_fast_without_allocating() {
    let r = check("huge", "return sphere{ r = 1, seg = 100000 }");
    fails_with(&r, "E_BUDGET", &["huge.luau:1", "sphere", "'seg' = 100000", "limit of 512"]);
    assert!(r.peak_mb < 100, "peak {} MB", r.peak_mb);
    assert!(r.secs < 2.0, "took {:.2} s", r.secs);
}

#[test]
fn scene_budget_names_the_heaviest_nodes() {
    // each sphere is fine on its own; forty of them are not
    let r = check(
        "many",
        "local t = {} for i = 1, 40 do t[i] = sphere{ name = 'ball' .. i, seg = 512, at = { i, 0, 0 } } end return group(t)",
    );
    fails_with(&r, "E_BUDGET", &["triangles", "limit of 2000000", "heaviest", "ball"]);
    assert!(r.peak_mb < 100, "peak {} MB", r.peak_mb);
}

#[test]
fn copies_and_nodes_are_limited() {
    let r = check("copies", "return group{ array(box{ size = 0.1 }, { count = 1000000 }) }");
    fails_with(&r, "E_BUDGET", &["copies.luau:1", "'count' = 1000000", "limit of 10000"]);
    // nested copies under the per-call limit still stop at the node limit, while they are being made
    let r = check(
        "nested",
        "local row = group{ array(box{ size = 0.1 }, { count = 1000, step = { 0.2, 0, 0 } }) }\n\
         return group{ array(row, { count = 1000, step = { 0, 0, 0.2 } }) }",
    );
    fails_with(&r, "E_BUDGET", &["more than 100000 nodes"]);
    assert!(r.peak_mb < 250, "peak {} MB", r.peak_mb);
}

#[test]
fn fur_and_frames_are_limited() {
    let r = check(
        "fur",
        "local f = mat{ color = '#c08040', tex = { kind = 'hair' } }\n\
         return sculpt{ fur = { mat = f, count = 1000000 }, S.sphere{ r = 0.5 } }",
    );
    fails_with(&r, "E_BUDGET", &["fur.count", "limit of 200000"]);
    let r = check(
        "frames",
        "clip{ name = 'spin', length = 1000, fps = 60, { node = 'b', rot = { { 0, { 0, 0, 0 } }, { 1000, { 0, 90, 0 } } } } }\n\
         return box{ name = 'b' }",
    );
    fails_with(&r, "E_BUDGET", &["clip 'spin'", "60000 frames"]);
}

#[test]
fn bad_numbers_are_parameter_errors() {
    fails_with(&check("inf", "return box{ size = math.huge }"), "E_PARAM", &["inf.luau:1", "finite"]);
    fails_with(&check("nan", "return box{ size = 0/0 }"), "E_PARAM", &["nan.luau:1"]);
    fails_with(&check("neg", "return box{ size = { 1, -1, 1 } }"), "E_PARAM", &["neg.luau:1", "must not be negative"]);
    fails_with(&check("negseg", "return cyl{ r = 1, h = 1, seg = -5 }"), "E_PARAM", &["'seg' must be >= 3"]);
    fails_with(
        &check("unknown", "return box{ sz = 1 }"),
        "E_PARAM",
        &["unknown.luau:1", "unknown parameter 'sz'", "allowed: bevel, bseg, size"],
    );
    fails_with(&check("color", "return box{ mat = 'woood' }"), "E_PARAM", &["unknown color 'woood'"]);
    fails_with(&check("notable", "return box(5)"), "E_PARAM", &["box: expected a table"]);
}

#[test]
fn broken_outlines_are_geometry_errors() {
    // a bow tie: edge 1-2 crosses edge 3-4
    let r = check("bowtie", "return extrude{ pts = { {0,0}, {1,1}, {1,0}, {0,1} }, depth = 0.1 }");
    fails_with(&r, "E_GEOMETRY", &["bowtie.luau:1", "crosses itself", "edge 1-2 crosses edge 3-4"]);
    let r = check("flat", "return extrude{ pts = { {0,0}, {1,0}, {2,0} }, depth = 0.1 }");
    fails_with(&r, "E_GEOMETRY", &["flat.luau:1", "no area"]);
    // simple outlines (shape helpers, a concave L) still build
    let r = check(
        "fine",
        "return group{ extrude{ pts = shape.star(5, 0.5, 0.2) }, extrude{ pts = shape.rrect(1, 0.5, 0.1), at = {2,0,0} },\n\
         extrude{ pts = { {0,0}, {1,0}, {1,0.3}, {0.3,0.3}, {0.3,1}, {0,1} }, at = {4,0,0} } }",
    );
    assert!(r.ok, "{}", r.stderr);
}

#[test]
fn script_failures_have_their_own_codes() {
    fails_with(&check("syntax", "return box{"), "E_SYNTAX", &["syntax.luau"]);
    fails_with(&check("runtime", "local x = nil\nreturn box{ size = x.y }"), "E_SCRIPT", &["runtime.luau:2"]);
    let p = scene_file("loop", "while true do end return box{}");
    let r = forge("check", &p, 300, Duration::from_secs(10), &[("FORGE_SCRIPT_TIMEOUT", "1")]);
    fails_with(&r, "E_TIMEOUT", &["timed out (1 s)"]);
    let p = scene_file("memory", "local t = {} for i = 1, 1e8 do t[i] = { i } end return box{}");
    let r = forge("check", &p, 300, Duration::from_secs(20), &[("FORGE_SCRIPT_MEMORY_MB", "64")]);
    fails_with(&r, "E_MEMORY", &["64 MB"]);
    let r = forge("check", &PathBuf::from("/nonexistent/forge-test.luau"), 300, Duration::from_secs(10), &[]);
    fails_with(&r, "E_IO", &["cannot read"]);
}

#[test]
fn valid_scenes_still_pass_and_grounded_parts_are_not_floating() {
    let r = check("ok", "return box{}");
    assert!(r.ok, "{}", r.stderr);
    assert!(r.stdout.contains("\"tris\": 12"), "{}", r.stdout);
    // the base stands on the ground; only the box in the air is floating
    let r = check("float", "return group{ box{ name = 'base', size = 1, pivot = 'bottom' }, box{ name = 'up', size = 0.3, at = {0, 3, 0} } }");
    assert!(r.ok, "{}", r.stderr);
    assert!(r.stdout.contains("'float/up' is floating"), "{}", r.stdout);
    assert!(!r.stdout.contains("'float/base' is floating"), "{}", r.stdout);
}
