//! Shared by the integration tests: run the forge binary on a scene with a memory and time cap.
#![allow(dead_code)]

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct Run {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
    pub peak_mb: u64,
    pub secs: f64,
}

pub fn scene_file(name: &str, src: &str) -> PathBuf {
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
pub fn forge(cmd: &str, scene: &PathBuf, cap_mb: u64, cap: Duration, env: &[(&str, &str)]) -> Run {
    forge_args(&[cmd, scene.to_str().unwrap()], cap_mb, cap, env)
}

/// `forge <args>` with a memory cap (MB) and a time cap; panics if the run hits either.
pub fn forge_args(args: &[&str], cap_mb: u64, cap: Duration, env: &[(&str, &str)]) -> Run {
    let what = args.join(" ");
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_forge"))
        .args(args)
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
            panic!("guard: killed forge {what} at {peak} MB after {:.1} s", start.elapsed().as_secs_f64());
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let (mut stdout, mut stderr) = (String::new(), String::new());
    child.stdout.take().unwrap().read_to_string(&mut stdout).unwrap();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    Run { ok: status.success(), stdout, stderr, peak_mb: peak, secs: start.elapsed().as_secs_f64() }
}

/// The run failed with `code`, and the message contains every piece of `has`.
pub fn fails_with(r: &Run, code: &str, has: &[&str]) {
    assert!(!r.ok, "expected {code}, but it succeeded: {}", r.stdout);
    let first = r.stderr.lines().find(|l| l.starts_with("error[")).unwrap_or("");
    assert!(first.starts_with(&format!("error[{code}]: ")), "expected {code}, got: {}", r.stderr);
    for h in has {
        assert!(r.stderr.contains(h), "'{h}' missing from: {}", r.stderr);
    }
}

