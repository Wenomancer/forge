//! forge: a small, AI-driven 3D modelling / rendering tool used only from the terminal.

mod build;
mod cards;
mod fur;
mod check;
mod decimate;
mod errors;
mod gltf;
mod ir;
mod limits;
mod mesh;
mod pack;
mod motion;
mod pixel;
mod prims;
mod query;
mod render;
mod scene;
mod semantic;
mod script;
mod sdf;
mod sheet;
mod tex;
mod uv;

use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Parser)]
#[command(name = "forge", version, about = "AI-driven 3D modelling, rendering and export from the terminal. Run `forge api` for the scene language.")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
    /// Set a knob the scene declares with params{}: --param leg=1.1 (repeat for more)
    #[arg(long = "param", global = true, value_name = "NAME=VALUE")]
    param: Vec<String>,
    /// Knob values from a JSON object file ({"leg": 1.1, ...}); --param wins on the same name
    #[arg(long = "params", global = true, value_name = "FILE")]
    params_file: Option<PathBuf>,
    /// Draft quality: sculpt voxels this many times coarser (default 3), no triangle reduction, no
    /// baked occlusion. For fast previews and training data, not for delivery
    #[arg(long, global = true, num_args = 0..=1, default_missing_value = "3", value_name = "FACTOR")]
    draft: Option<f32>,
}

static OVERRIDES: std::sync::OnceLock<script::Overrides> = std::sync::OnceLock::new();

fn overrides() -> &'static script::Overrides {
    OVERRIDES.get_or_init(script::Overrides::new)
}

fn parse_overrides(cli: &Cli) -> Result<script::Overrides> {
    let mut m = script::Overrides::new();
    if let Some(f) = &cli.params_file {
        let txt = std::fs::read_to_string(f).with_context(|| format!("read {}", f.display()))?;
        let v: serde_json::Value = serde_json::from_str(&txt).with_context(|| format!("parse {}", f.display()))?;
        let obj = v.as_object().ok_or_else(|| anyhow!("{}: expected a JSON object of knob values", f.display()))?;
        m.extend(obj.clone());
    }
    for p in &cli.param {
        let (k, v) = p.split_once('=').ok_or_else(|| anyhow!("--param must look like name=value, got '{p}'"))?;
        let n: f64 = v.trim().parse().map_err(|_| anyhow!("--param {k}: '{v}' is not a number"))?;
        m.insert(k.trim().to_string(), json!(n));
    }
    Ok(m)
}

#[derive(Subcommand)]
enum Cmd {
    /// Contact sheet (several views) + check report: the main iteration loop
    Look {
        scene: PathBuf,
        /// Size of each view in pixels
        #[arg(long, default_value_t = 512)]
        size: u32,
        /// Comma-separated: front, back, side, otherside, top, bottom, iso, isoback
        #[arg(long, default_value = "front,side,top,iso")]
        views: String,
        /// lit | clay | normals | uv (checker)
        #[arg(long, default_value = "lit")]
        mode: String,
        /// Overlay triangle edges
        #[arg(long)]
        wire: bool,
        /// Hide the ground grid
        #[arg(long)]
        nogrid: bool,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Build the scene: writes <out>/<name>.glb and prints the check report
    Build {
        scene: PathBuf,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Game-ready pack in <out>/<name>/: LOD0 merged by material, lower levels of detail, a collision
    /// proxy, thumbnail, the source, metadata (asset.json), the quality report and the license
    Pack {
        scene: PathBuf,
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Levels of detail, LOD0 included, 1-4 (default: the scene's constraints{ lod_levels }, else 3)
        #[arg(long)]
        lods: Option<usize>,
        /// Triangle targets of LOD1, LOD2, ... as fractions of LOD0's triangles (default 0.5,0.25,0.125)
        #[arg(long)]
        ratios: Option<String>,
        /// Make the collision proxy: true or false (default: the scene's constraints{ generate_collision }, else true)
        #[arg(long)]
        collision: Option<bool>,
        /// License text for LICENSE.txt and asset.json (default: all rights reserved by the asset's owner)
        #[arg(long)]
        license: Option<String>,
    },
    /// Print the check report only (JSON)
    Check { scene: PathBuf },
    /// Validate an IR file (.json) and print it normalized: every default filled in, presets resolved
    Ir { file: PathBuf },
    /// One presentation render
    Render {
        scene: PathBuf,
        #[arg(long, default_value = "1600x1200")]
        size: String,
        #[arg(long, default_value = "iso")]
        view: String,
        /// Orbit angle around Y in degrees (0 = front, 90 = +X side); overrides --view
        #[arg(long)]
        yaw: Option<f32>,
        #[arg(long, default_value_t = 20.0)]
        pitch: f32,
        #[arg(long, default_value_t = 1.0)]
        zoom: f32,
        #[arg(long, default_value = "lit")]
        mode: String,
        #[arg(long)]
        wire: bool,
        #[arg(long)]
        nogrid: bool,
        /// Supersampling factor
        #[arg(long, default_value_t = 2)]
        ss: u32,
        #[arg(long, default_value_t = 1.0)]
        exposure: f32,
        /// Pose the scene with this animation clip ...
        #[arg(long)]
        clip: Option<String>,
        /// ... at this time in seconds
        #[arg(long, default_value_t = 0.0)]
        time: f32,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Sprite sheet for 2D games: transparent frames, one row per facing direction, one column per
    /// animation frame, plus a JSON atlas (frame size, pivot pixel, fps, facing per row)
    Sprites {
        scene: PathBuf,
        /// Animation clip to sample (default: no animation, one frame per direction)
        #[arg(long)]
        clip: Option<String>,
        /// Frames per direction when a clip is given
        #[arg(long, default_value_t = 8)]
        frames: u32,
        /// Facing directions: 1, 2 (E, W), 4, 8 or 16
        #[arg(long, default_value_t = 8)]
        dirs: u32,
        /// Frame size in pixels (square)
        #[arg(long, default_value_t = 128)]
        size: u32,
        /// Camera elevation in degrees: 0 = side view, 30 = classic 2D isometric, 90 = top-down
        #[arg(long, default_value_t = 30.0)]
        pitch: f32,
        /// Turn every facing by this many degrees (e.g. 45 for diamond isometric)
        #[arg(long, default_value_t = 0.0)]
        start: f32,
        /// Ground shadow opacity, 0 = none
        #[arg(long, default_value_t = 0.35)]
        shadow: f32,
        #[arg(long, default_value = "lit")]
        mode: String,
        /// Pixel art: hard-edged pixels (no anti-aliasing), one shared palette, a one-pixel outline.
        /// Use a small --size (24..96)
        #[arg(long)]
        pixel: bool,
        /// Pixel art: number of colours in the shared palette (2..64)
        #[arg(long, default_value_t = 16)]
        colors: usize,
        /// Pixel art outline: shade (darker shade of the colour it borders), dark, none
        #[arg(long, default_value = "shade")]
        outline: String,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Turntable video (mp4, or gif with --gif) via ffmpeg
    Turntable {
        scene: PathBuf,
        #[arg(long, default_value_t = 72)]
        frames: u32,
        #[arg(long, default_value_t = 640)]
        size: u32,
        #[arg(long, default_value_t = 30)]
        fps: u32,
        #[arg(long, default_value_t = 18.0)]
        pitch: f32,
        #[arg(long, default_value = "lit")]
        mode: String,
        #[arg(long)]
        gif: bool,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Animation film strip (frames of a clip side by side), optional video; checks every frame
    Anim {
        scene: PathBuf,
        /// Clip name (default: the first clip)
        #[arg(long)]
        clip: Option<String>,
        /// Frames in the strip
        #[arg(long, default_value_t = 8)]
        frames: u32,
        /// Size of each frame in pixels
        #[arg(long, default_value_t = 240)]
        size: u32,
        /// One row per view (front, back, side, otherside, top, iso, isoback); flat views get a ground
        /// line, every view gets the contact markers (green = planted, orange = lifted)
        #[arg(long, default_value = "side,iso")]
        views: String,
        /// Orbit angle around Y in degrees; overrides --views with a single view
        #[arg(long)]
        yaw: Option<f32>,
        #[arg(long, default_value_t = 20.0)]
        pitch: f32,
        #[arg(long, default_value = "lit")]
        mode: String,
        /// Also write an mp4 of the clip (every sampled frame, real time)
        #[arg(long)]
        video: bool,
        /// Write the video as a gif instead
        #[arg(long)]
        gif: bool,
        /// Video size in pixels
        #[arg(long, default_value_t = 640)]
        vsize: u32,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Print the knobs the scene declares with params{} (JSON: default, min, max, value, describe)
    Params { scene: PathBuf },
    /// Build and render many knob settings in one process, for data generation and fitting.
    /// Each line of --jobs is {"id": "...", "params": {...}}; writes <out>/<id>.<cam>.png with a
    /// transparent background (alpha = silhouette) and prints one JSON line per job
    Batch {
        scene: PathBuf,
        /// JSON-lines file of jobs ("-" = stdin)
        #[arg(long)]
        jobs: PathBuf,
        /// Cameras as name=yaw:pitch, comma-separated (yaw 0 = front, 90 = +X side)
        #[arg(long, default_value = "side=-90:5,front=0:5,q34=-40:20")]
        cams: String,
        /// Image size in pixels (square)
        #[arg(long, default_value_t = 224)]
        size: u32,
        #[arg(long, default_value = "lit")]
        mode: String,
        /// Scenes built at the same time (each build is also multithreaded)
        #[arg(long, default_value_t = 4)]
        par: usize,
        /// Pose every job with this clip at the job's "phase" (0..1 of the clip)
        #[arg(long)]
        clip: Option<String>,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Print the scene API reference
    Api,
    /// Write a template: a Luau scene, or for a .json name an IR document (generator "building")
    New { file: PathBuf },
}

fn mode_id(m: &str) -> Result<u32> {
    Ok(match m {
        "lit" => 0,
        "clay" => 1,
        "normals" => 2,
        "uv" => 3,
        o => bail!("unknown mode '{o}' (lit, clay, normals, uv)"),
    })
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "scene".into())
}

fn out_dir(scene: &Path, out: &Option<PathBuf>) -> Result<PathBuf> {
    let d = match out {
        Some(o) => o.clone(),
        None => scene.parent().map(|p| p.join("out")).unwrap_or_else(|| PathBuf::from("out")),
    };
    std::fs::create_dir_all(&d).with_context(|| format!("create {}", d.display()))?;
    Ok(d)
}

struct Loaded {
    built: build::Built,
    ms_script: u128,
    ms_build: u128,
}

fn load(scene: &Path) -> Result<Loaded> {
    let t0 = Instant::now();
    let mut desc = script::run_file(scene, overrides())?;
    let ms_script = t0.elapsed().as_millis();
    if desc.root.name.is_none() {
        desc.root.name = Some(stem(scene));
    }
    let t1 = Instant::now();
    limits::check_scene(&desc)?;
    let built = build::build(&desc, &stem(scene)).map_err(|e| errors::or_code(e, errors::Code::Geometry))?;
    Ok(Loaded { built, ms_script, ms_build: t1.elapsed().as_millis() })
}

fn parse_size(s: &str) -> Result<(u32, u32)> {
    let (a, b) = s.split_once('x').ok_or_else(|| anyhow!("size must look like 1600x1200"))?;
    Ok((a.trim().parse()?, b.trim().parse()?))
}

/// A value as serde writes it directly: f32 in its shortest form (`2.8`), not widened to f64 (`2.799999952`).
fn clean<T: serde::Serialize>(t: &T) -> serde_json::Value {
    serde_json::to_string(t).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null)
}

fn clip_summary(b: &build::Built) -> serde_json::Value {
    json!(b.clips.iter().map(|c| json!({
        "name": c.name, "length": ((c.length as f64) * 1000.0).round() / 1000.0, "loop": c.looping, "frames": c.times.len(),
        "tracks": c.channels.iter().map(|ch| format!("{}.{}", ch.node_name, match ch.path {
            build::ChanPath::Pos => "pos", build::ChanPath::Rot => "rot", build::ChanPath::Scale => "scale" })).collect::<Vec<_>>()
    })).collect::<Vec<_>>())
}

/// Encode numbered PNG frames in `dir` (f%04d.png) to mp4 or gif.
fn encode_video(dir: &Path, fps: u32, gif: bool, video: &Path) -> Result<()> {
    let pattern = dir.join("f%04d.png");
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(["-y", "-loglevel", "error", "-framerate", &fps.to_string(), "-i"]).arg(&pattern);
    if gif {
        cmd.args(["-vf", "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4"]);
    } else {
        cmd.args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20"]);
    }
    let status = cmd.arg(video).status().context("ffmpeg not found (brew install ffmpeg)")?;
    if !status.success() {
        bail!("ffmpeg failed");
    }
    Ok(())
}

fn summary_lines(r: &check::Report, extra: &str) -> Vec<String> {
    let mut v = vec![format!(
        "{}  W {:.3}  H {:.3}  D {:.3} M  TRIS {}  PARTS {}{}",
        r.name.to_uppercase(),
        r.size_m[0],
        r.size_m[1],
        r.size_m[2],
        r.tris,
        r.parts,
        extra
    )];
    if !r.warnings.is_empty() {
        v.push(format!("WARNINGS: {}", r.warnings.len()));
    }
    v
}

/// The lowest vertex of a pose and what it belongs to ('part' or 'part' (bone 'x') for skinned parts).
fn lowest_point(b: &build::Built, pose: &[glam::Mat4]) -> (glam::Vec3, String) {
    let mut nodes = Vec::new();
    build::flat_nodes(&b.root, &mut nodes);
    let mut best = (glam::Vec3::splat(f32::MAX), String::new());
    for (pi, part) in b.parts.iter().enumerate() {
        for s in &part.subs {
            let m = b.sub_world(pi, s, pose);
            for (v, p) in m.pos.iter().enumerate() {
                if p.y < best.0.y {
                    let bone = part.skin.as_ref().and_then(|sk| {
                        let j = sk.joints.get(s.joints.get(v)?[0] as usize)?;
                        nodes.iter().find(|n| n.id == *j).map(|n| n.name.clone())
                    });
                    best = (*p, match bone {
                        Some(bn) => format!("'{}' (bone '{bn}')", part.path),
                        None => format!("'{}'", part.path),
                    });
                }
            }
        }
    }
    best
}

/// One batch job: a knob setting and its id (used in the file names).
#[derive(serde::Deserialize)]
struct Job {
    id: String,
    #[serde(default)]
    params: script::Overrides,
    /// With --clip: where in the clip to pose, 0..1 of its length
    #[serde(default)]
    phase: f32,
    /// Cameras for this job only ("name=yaw:pitch,..."), instead of --cams
    #[serde(default)]
    cams: Option<String>,
    /// A light other than the studio's
    #[serde(default)]
    light: Option<JobLight>,
}

#[derive(serde::Deserialize)]
struct JobLight {
    /// towards the key light
    dir: [f32; 3],
    #[serde(default = "d_power")]
    power: f32,
    #[serde(default = "d_key_color")]
    color: [f32; 3],
    /// fill, rim and environment strength
    #[serde(default = "d_env")]
    env: f32,
}
fn d_power() -> f32 {
    2.8
}
fn d_key_color() -> [f32; 3] {
    [1.0, 0.96, 0.90]
}
fn d_env() -> f32 {
    1.0
}

fn parse_cams(cams: &str) -> Result<Vec<(String, f32, f32)>> {
    let mut cam_list = Vec::new();
    for c in cams.split(',').map(str::trim).filter(|c| !c.is_empty()) {
        let (name, yp) = c.split_once('=').ok_or_else(|| anyhow!("camera '{c}' must look like name=yaw:pitch"))?;
        let (y, p) = yp.split_once(':').ok_or_else(|| anyhow!("camera '{c}' must look like name=yaw:pitch"))?;
        if name.is_empty() || name.contains(['/', '\\', '.']) {
            bail!("camera '{c}': the name must be a plain file-name part");
        }
        cam_list.push((name.to_string(), y.parse::<f32>()?, p.parse::<f32>()?));
    }
    if cam_list.is_empty() {
        bail!("no cameras given");
    }
    Ok(cam_list)
}

#[allow(clippy::too_many_arguments)]
fn batch(scene: &Path, jobs: &Path, cams: &str, size: u32, mode: &str, par: usize, clip: Option<&str>, out: &Option<PathBuf>) -> Result<()> {
    use rayon::prelude::*;
    use std::io::{BufRead, Write};
    let reader: Box<dyn BufRead> = if jobs.as_os_str() == "-" {
        Box::new(std::io::BufReader::new(std::io::stdin()))
    } else {
        Box::new(std::io::BufReader::new(std::fs::File::open(jobs).with_context(|| format!("open {}", jobs.display()))?))
    };
    let mut list = Vec::new();
    for (i, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let j: Job = serde_json::from_str(&line).with_context(|| format!("jobs line {}", i + 1))?;
        if j.id.is_empty() || j.id.contains(['/', '\\']) {
            bail!("jobs line {}: id must be a plain file-name part", i + 1);
        }
        list.push(j);
    }
    if scene.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        return Err(errors::coded(errors::Code::Param, "batch varies the params{} knobs of a .luau scene; an IR file has none (write one IR file per variant)"));
    }
    let cam_list = parse_cams(cams)?;
    let src = std::fs::read_to_string(scene).with_context(|| format!("read {}", scene.display()))?;
    let chunk = scene.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "scene".into());
    let name = stem(scene);
    let dir = out_dir(scene, out)?;
    let rd = render::Renderer::new()?;
    let opts = render::Opts { mode: mode_id(mode)?, wire: false, grid: false, exposure: 1.0, transparent: Some(0.0), light: None };
    let t_all = Instant::now();
    let stdout = std::io::stdout();
    for chunk_jobs in list.chunks(par.max(1)) {
        let built: Vec<(Result<build::Built>, u128)> = chunk_jobs
            .par_iter()
            .map(|j| {
                let t = Instant::now();
                let r = script::run_source_with(&src, &chunk, &j.params).and_then(|mut d| {
                    if d.root.name.is_none() {
                        d.root.name = Some(name.clone());
                    }
                    limits::check_scene(&d)?;
                    build::build(&d, &name)
                });
                (r, t.elapsed().as_millis())
            })
            .collect();
        for (j, (b, ms_build)) in chunk_jobs.iter().zip(built) {
            let t = Instant::now();
            let res = b.and_then(|b| {
                let sc = match clip {
                    Some(c) => {
                        let ci = b.clip_index(Some(c))?;
                        let len = b.clips[ci].length;
                        rd.upload_with(&b, &b.pose(ci, j.phase.clamp(0.0, 1.0) * len), None)
                    }
                    None => rd.upload(&b),
                };
                let own = j.cams.as_deref().map(parse_cams).transpose()?;
                let opts = render::Opts {
                    light: j.light.as_ref().map(|l| render::Light {
                        dir: glam::Vec3::from_array(l.dir),
                        power: l.power.max(0.0),
                        color: glam::Vec3::from_array(l.color).max(glam::Vec3::ZERO),
                        env: l.env.max(0.0),
                    }),
                    ..opts
                };
                for (cn, yaw, pitch) in own.as_ref().unwrap_or(&cam_list) {
                    let cam = render::orbit_cam(sc.bmin, sc.bmax, *yaw, *pitch, 1.0, 1.0);
                    let img = rd.render(&sc, &cam, size, size, &opts)?;
                    img.save(dir.join(format!("{}.{}.png", j.id, cn)))?;
                }
                let (lo, hi) = (sc.bmin, sc.bmax);
                Ok(json!([hi.x - lo.x, hi.y - lo.y, hi.z - lo.z]))
            });
            let line = match res {
                Ok(size_m) => json!({"id": j.id, "ok": true, "ms_build": ms_build, "ms_render": t.elapsed().as_millis(), "size_m": size_m}),
                Err(e) => json!({"id": j.id, "ok": false, "code": errors::code_of(&e).unwrap_or(errors::Code::Other).as_str(), "error": format!("{e:#}")}),
            };
            writeln!(stdout.lock(), "{line}")?;
        }
    }
    eprintln!("batch: {} jobs in {:.1} s", list.len(), t_all.elapsed().as_secs_f32());
    Ok(())
}

/// One line per node, indented by depth: "name" for a group, "name: kind, material" for a part.
fn graph_lines(b: &build::Built, n: &build::ExNode, depth: usize, out: &mut Vec<String>) {
    let what = match n.part {
        Some(i) => {
            let p = &b.parts[i];
            let mat = p.subs.first().map(|s| b.mats[s.mat].name.as_str()).unwrap_or("-");
            format!("{}: {}, {}", n.name, p.kind, mat)
        }
        None => n.name.clone(),
    };
    out.push(format!("{}{}", "  ".repeat(depth), what));
    for c in &n.children {
        graph_lines(b, c, depth + 1, out);
    }
}

/// `forge build` exports nothing when a hard relation fails: a model that breaks what its scene declares
/// must not reach a game silently (E_CONSTRAINT). `check` and `look` report the same failures as warnings.
fn refuse_broken(r: &check::Report) -> Result<()> {
    let rels: Vec<String> = r
        .relations
        .iter()
        .filter(|x| x.hard && !x.ok)
        .map(|x| {
            let at = x.at.as_ref().map(|a| format!(" ({a})")).unwrap_or_default();
            format!("  {} '{}' -> {}{}: {}", x.kind, x.part, x.to.join(", "), at, x.problem)
        })
        .collect();
    let reqs: Vec<String> = r.constraints.iter().filter(|c| c.hard && !c.ok).map(|c| format!("  constraint {}: {}", c.name, c.detail)).collect();
    if rels.is_empty() && reqs.is_empty() {
        return Ok(());
    }
    let mut what = Vec::new();
    let mut hint = Vec::new();
    if !rels.is_empty() {
        what.push(format!("{} hard relation(s)", rels.len()));
        hint.push("fix the geometry, or give the relation { hard = false } to only warn");
    }
    if !reqs.is_empty() {
        what.push(format!("{} constraint(s)", reqs.len()));
        hint.push("simplify the model or change the constraint");
    }
    Err(errors::coded(
        errors::Code::Constraint,
        format!("{} failed, nothing exported:\n{}\n({})", what.join(" and "), [rels, reqs].concat().join("\n"), hint.join("; ")),
    ))
}

fn main() {
    if let Err(e) = run() {
        // `error[E_CODE]: message`: the code says what kind of failure it is (see `forge api`, "Errors and limits")
        let code = errors::code_of(&e).unwrap_or(errors::Code::Other);
        eprintln!("error[{}]: {e:#}", code.as_str());
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    OVERRIDES.set(parse_overrides(&cli)?).ok();
    build::set_draft(cli.draft);
    match cli.cmd {
        Cmd::Params { scene } => {
            let desc = script::run_file(&scene, overrides())?;
            println!("{}", serde_json::to_string_pretty(&desc.params)?);
        }
        Cmd::Batch { scene, jobs, cams, size, mode, par, clip, out } => batch(&scene, &jobs, &cams, size, &mode, par, clip.as_deref(), &out)?,
        Cmd::Api => {
            print!("{}", include_str!("api.md"));
        }
        Cmd::New { file } => {
            if file.exists() {
                bail!("{} already exists", file.display());
            }
            // a .json file starts as an IR document (the guide's house), anything else as a Luau scene
            let ir = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
            std::fs::write(&file, if ir { include_str!("template_building.json") } else { include_str!("template.luau") })?;
            println!("{}", json!({"ok": true, "created": file}));
        }
        Cmd::Ir { file } => {
            let src = std::fs::read_to_string(&file).map_err(|e| errors::coded(errors::Code::Io, format!("cannot read {}: {e}", file.display())))?;
            let name = file.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let doc = ir::parse(&src, &name)?;
            // the generator's expansion: every node (part: kind, material) and the relations it declares
            let desc = script::run_ir(&doc, &name)?;
            limits::check_scene(&desc)?;
            let b = build::build(&desc, &doc.asset).map_err(|e| errors::or_code(e, errors::Code::Geometry))?;
            let mut graph = Vec::new();
            graph_lines(&b, &b.root, 0, &mut graph);
            let rels: Vec<String> = b.relations.iter().map(|r| format!("{} {} -> {}", r.kind.as_str(), r.part_ref, r.to_ref.join(", "))).collect();
            println!("{}", serde_json::to_string_pretty(&json!({ "ir": doc, "parts": b.parts.len(), "graph": graph, "relations": rels }))?);
        }
        Cmd::Check { scene } => {
            let l = load(&scene)?;
            let r = check::check(&l.built);
            println!("{}", serde_json::to_string_pretty(&r)?);
        }
        Cmd::Build { scene, out } => {
            let l = load(&scene)?;
            let r = check::check(&l.built);
            refuse_broken(&r)?;
            let dir = out_dir(&scene, &out)?;
            let glb = dir.join(format!("{}.glb", stem(&scene)));
            gltf::write_glb(&l.built, &glb)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "glb": glb, "ms": {"script": l.ms_script, "build": l.ms_build}, "clips": clip_summary(&l.built), "check": clean(&r)
                }))?
            );
        }
        Cmd::Pack { scene, out, lods, ratios, collision, license } => {
            if build::draft().is_some() {
                return Err(errors::coded(errors::Code::Param, "pack writes delivery files: leave out --draft"));
            }
            let t = Instant::now();
            let l = load(&scene)?;
            let mut r = check::check(&l.built);
            refuse_broken(&r)?;
            let asked = l.built.constraints.clone();
            let lods = lods.unwrap_or(asked.as_ref().map(|c| c.lod_levels as usize).unwrap_or(3));
            if !(1..=4).contains(&lods) {
                return Err(errors::coded(errors::Code::Param, format!("--lods {lods}: give 1 to 4 levels (LOD0 included)")));
            }
            let ratios = match ratios {
                Some(s) => {
                    let mut v = Vec::new();
                    for x in s.split(',').map(str::trim).filter(|x| !x.is_empty()) {
                        let f: f32 = x.parse().map_err(|_| errors::coded(errors::Code::Param, format!("--ratios: '{x}' is not a number")))?;
                        if !(f > 0.0 && f < 1.0) || v.last().is_some_and(|p| f >= *p) {
                            return Err(errors::coded(errors::Code::Param, format!("--ratios {s}: each must be between 0 and 1 and smaller than the one before")));
                        }
                        v.push(f);
                    }
                    if v.len() + 1 < lods {
                        return Err(errors::coded(errors::Code::Param, format!("--ratios {s}: {lods} levels need {} ratios (LOD1 onwards)", lods - 1)));
                    }
                    v
                }
                None => vec![0.5, 0.25, 0.125],
            };
            let collision = collision.unwrap_or(asked.as_ref().map(|c| c.generate_collision).unwrap_or(true));
            let text = std::fs::read_to_string(&scene).map_err(|e| errors::coded(errors::Code::Io, format!("cannot read {}: {e}", scene.display())))?;
            let fname = scene.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let doc = match scene.extension().and_then(|e| e.to_str()) {
                Some("json") => Some(ir::parse(&text, &fname)?),
                _ => None,
            };
            let src = pack::Source { path: &scene, text: &text, ir: doc.as_ref(), params: overrides() };
            let dir = out_dir(&scene, &out)?.join(stem(&scene));
            let rebuild = |f: f32| -> Result<build::Built> {
                build::set_tris_scale(Some(f));
                let b = load(&scene).map(|l| l.built);
                build::set_tris_scale(None);
                b
            };
            let o = pack::Opts { lods, ratios, collision, license };
            let meta = pack::pack(&l.built, &mut r, &src, &dir, &o, &rebuild).map_err(|e| errors::or_code(e, errors::Code::Io))?;
            println!("{}", serde_json::to_string_pretty(&json!({ "pack": dir, "ms": t.elapsed().as_millis(), "asset": meta }))?);
        }
        Cmd::Look { scene, size, views, mode, wire, nogrid, out } => {
            let l = load(&scene)?;
            let t = Instant::now();
            let rd = render::Renderer::new()?;
            let sc = rd.upload(&l.built);
            let opts = render::Opts { mode: mode_id(&mode)?, wire, grid: !nogrid, exposure: 1.0, transparent: None, light: None };
            let mut tiles = Vec::new();
            for v in views.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let nv = render::named_view(v, sc.bmin, sc.bmax, 1.0)?;
                tiles.push((rd.render(&sc, &nv.cam, size, size, &opts)?, nv.label.to_string()));
            }
            if tiles.is_empty() {
                bail!("no views given");
            }
            let r = check::check(&l.built);
            let grid = if sc.grid_minor < 0.1 {
                format!("{:.0}CM", sc.grid_minor * 100.0)
            } else if sc.grid_minor < 1.0 {
                format!("{:.0}CM", sc.grid_minor * 100.0)
            } else {
                format!("{:.0}M", sc.grid_minor)
            };
            let extra = format!("  GRID {grid}{}", if sc.ground_y != 0.0 { format!("  GROUND Y={:.2}", sc.ground_y) } else { String::new() });
            let cols = if tiles.len() <= 1 { 1 } else if tiles.len() <= 4 { 2 } else { 3 };
            let img = sheet::compose(&tiles, cols, &summary_lines(&r, &extra));
            let dir = out_dir(&scene, &out)?;
            let png = dir.join(format!("{}.look.png", stem(&scene)));
            img.save(&png)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "look": png,
                    "gpu": rd.adapter_name,
                    "ms": {"script": l.ms_script, "build": l.ms_build, "render": t.elapsed().as_millis()},
                    "size_m": clean(&r.size_m), "tris": r.tris, "parts": r.parts, "ground": r.ground, "support": r.support,
                    "warnings": r.warnings, "notes": r.notes, "clips": clip_summary(&l.built),
                }))?
            );
        }
        Cmd::Render { scene, size, view, yaw, pitch, zoom, mode, wire, nogrid, ss, exposure, clip, time, out } => {
            let l = load(&scene)?;
            let (w, h) = parse_size(&size)?;
            let ss = ss.clamp(1, 4);
            let t = Instant::now();
            let rd = render::Renderer::new()?;
            let sc = match clip.as_deref() {
                Some(c) => {
                    let ci = l.built.clip_index(Some(c))?;
                    rd.upload_with(&l.built, &l.built.pose(ci, time), None)
                }
                None => rd.upload(&l.built),
            };
            let aspect = w as f32 / h as f32;
            let cam = match yaw {
                Some(y) => render::orbit_cam(sc.bmin, sc.bmax, y, pitch, aspect, zoom),
                None => {
                    let mut c = render::named_view(&view, sc.bmin, sc.bmax, aspect)?.cam;
                    if zoom != 1.0 {
                        if let Some((hw, hh)) = c.ortho {
                            c.ortho = Some((hw / zoom, hh / zoom));
                        } else {
                            c.eye = c.target + (c.eye - c.target) / zoom;
                        }
                    }
                    c
                }
            };
            let opts = render::Opts { mode: mode_id(&mode)?, wire, grid: !nogrid, exposure, transparent: None, light: None };
            let big = rd.render(&sc, &cam, w * ss, h * ss, &opts)?;
            let img = if ss > 1 { image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle) } else { big };
            let dir = out_dir(&scene, &out)?;
            let png = dir.join(format!("{}.render.png", stem(&scene)));
            img.save(&png)?;
            println!("{}", json!({"render": png, "ms": t.elapsed().as_millis()}));
        }
        Cmd::Anim { scene, clip, frames, size, views, yaw, pitch, mode, video, gif, vsize, out } => {
            let l = load(&scene)?;
            let b = &l.built;
            let ci = b.clip_index(clip.as_deref())?;
            let c = &b.clips[ci];
            let t = Instant::now();
            // every sampled pose: per-frame checks + steady camera bounds
            let mut union: Option<(glam::Vec3, glam::Vec3)> = None;
            let mut warnings = Vec::new();
            let rest = b.bounds();
            for &tm in &c.times {
                if let Some((lo, hi)) = b.bounds_with(&b.pose(ci, tm)) {
                    union = Some(match union {
                        Some((a, z)) => (a.min(lo), z.max(hi)),
                        None => (lo, hi),
                    });
                    let ground = rest.map(|r| r.0.y.min(0.0)).unwrap_or(0.0);
                    if lo.y < ground - 0.005 && warnings.len() < 5 {
                        let (p, what) = lowest_point(b, &b.pose(ci, tm));
                        warnings.push(format!(
                            "t={tm:.2}s: {what} goes {:.3} m below the ground at ({:.2}, {:.2}, {:.2})",
                            ground - lo.y,
                            p.x,
                            p.y,
                            p.z
                        ));
                    }
                }
            }
            let mot = motion::check_clip(b, ci);
            warnings.extend(mot.warnings.iter().cloned());
            let rd = render::Renderer::new()?;
            let opts = render::Opts { mode: mode_id(&mode)?, wire: false, grid: true, exposure: 1.0, transparent: None, light: None };
            let view_list: Vec<String> = match yaw {
                Some(y) => vec![format!("yaw:{y}")],
                None => views.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
            };
            if view_list.is_empty() {
                bail!("--views needs at least one view");
            }
            // (camera, label, flat side view that gets a ground line)
            let cam_for = |name: &str, sc: &render::SceneGpu, aspect: f32| -> Result<(render::Camera, String, bool)> {
                if let Some(y) = name.strip_prefix("yaw:") {
                    let y: f32 = y.parse()?;
                    return Ok((render::orbit_cam(sc.bmin, sc.bmax, y, pitch, aspect, 1.0), format!("YAW {y:.0}"), false));
                }
                let nv = render::named_view(name, sc.bmin, sc.bmax, aspect)?;
                Ok((nv.cam, nv.label.split(' ').next().unwrap_or("").to_string(), matches!(name, "front" | "back" | "side" | "otherside")))
            };
            let mut nodes = Vec::new();
            build::flat_nodes(&b.root, &mut nodes);
            let contacts: Vec<usize> = nodes.iter().filter(|x| x.contact).map(|x| x.id).collect();
            let ground = rest.map(|r| r.0.y.min(0.0)).unwrap_or(0.0);
            let ground = if ground.abs() < 0.01 { 0.0 } else { ground };
            let n = frames.clamp(1, 24);
            let mut tiles = Vec::new();
            for vname in &view_list {
                for k in 0..n {
                    let tm = if n == 1 { 0.0 } else if c.looping { c.length * k as f32 / n as f32 } else { c.length * k as f32 / (n - 1) as f32 };
                    let pose = b.pose(ci, tm);
                    let sc = rd.upload_with(b, &pose, union);
                    let (cam, label, flat) = cam_for(vname, &sc, 1.0)?;
                    let mut img = rd.render(&sc, &cam, size, size, &opts)?;
                    if flat {
                        let cc = (sc.bmin + sc.bmax) * 0.5;
                        if let Some(g) = render::project(&cam, glam::Vec3::new(cc.x, ground, cc.z), size, size) {
                            sheet::hline(&mut img, g.y, [230, 60, 60]);
                        }
                    }
                    for &cid in &contacts {
                        let p = pose[b.node_slot(cid)].transform_point3(glam::Vec3::ZERO);
                        if let Some(q) = render::project(&cam, p, size, size) {
                            let col = if p.y <= ground + 0.002 { [60, 210, 90] } else { [245, 160, 40] };
                            sheet::dot(&mut img, q.x, q.y, (size as f32 / 90.0).max(2.5), col);
                        }
                    }
                    tiles.push((img, format!("{label} T={tm:.2}S")));
                }
            }
            let dir = out_dir(&scene, &out)?;
            let cols = if view_list.len() > 1 || n <= 6 { n } else { n.div_ceil(2) };
            let footer = vec![format!(
                "{} / CLIP {}  {:.2}S{}  {} TRACKS  {} FRAMES @ {:.0} FPS{}",
                b.name.to_uppercase(),
                c.name.to_uppercase(),
                c.length,
                if c.looping { " LOOP" } else { "" },
                c.channels.len(),
                c.times.len(),
                if c.length > 0.0 { (c.times.len() - 1) as f32 / c.length } else { 0.0 },
                if contacts.is_empty() { String::new() } else { "  DOTS: GREEN PLANTED, ORANGE LIFTED".to_string() }
            )];
            let img = sheet::compose(&tiles, cols, &footer);
            let png = dir.join(format!("{}.{}.strip.png", stem(&scene), c.name));
            img.save(&png)?;
            let mut vid = None;
            if video || gif {
                let tmp = dir.join(format!(".{}-{}-frames", stem(&scene), c.name));
                std::fs::create_dir_all(&tmp)?;
                let fps = if c.length > 0.0 { ((c.times.len() - 1) as f32 / c.length).round().max(1.0) as u32 } else { 30 };
                // loops: skip the last sample (same pose as the first)
                let count = if c.looping { c.times.len() - 1 } else { c.times.len() };
                let mut res = Ok(());
                for (k, &tm) in c.times.iter().take(count.max(1)).enumerate() {
                    let sc = rd.upload_with(b, &b.pose(ci, tm), union);
                    match cam_for(view_list.last().unwrap(), &sc, 1.0).and_then(|(cam, _, _)| rd.render(&sc, &cam, vsize, vsize, &opts)) {
                        Ok(img) => img.save(tmp.join(format!("f{k:04}.png")))?,
                        Err(e) => {
                            res = Err(e);
                            break;
                        }
                    }
                }
                let ext = if gif { "gif" } else { "mp4" };
                let v = dir.join(format!("{}.{}.{ext}", stem(&scene), c.name));
                let res = res.and_then(|_| encode_video(&tmp, fps, gif, &v));
                std::fs::remove_dir_all(&tmp).ok();
                res?;
                vid = Some(v);
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "strip": png, "video": vid, "clip": c.name, "length": ((c.length as f64) * 1000.0).round() / 1000.0, "loop": c.looping,
                    "ms": {"script": l.ms_script, "build": l.ms_build, "render": t.elapsed().as_millis()},
                    "moving": mot.moving, "warnings": warnings, "feet": mot.feet, "bob_m": mot.bob_m,
                    "speed": c.speed.to_array(), "clips": clip_summary(b),
                }))?
            );
        }
        Cmd::Sprites { scene, clip, frames, dirs, size, pitch, start, shadow, mode, pixel, colors, outline, out } => {
            let l = load(&scene)?;
            let b = &l.built;
            let t = Instant::now();
            if ![1, 2, 4, 8, 16].contains(&dirs) {
                bail!("--dirs must be 1, 2, 4, 8 or 16 (got {dirs})");
            }
            if !(16..=1024).contains(&size) {
                bail!("--size must be 16..1024 pixels (got {size})");
            }
            let outline_mode = pixel::Outline::parse(&outline).ok_or_else(|| anyhow!("--outline must be shade, dark or none (got {outline})"))?;
            if pixel && !(2..=64).contains(&colors) {
                bail!("--colors must be 2..64 (got {colors})");
            }
            if pixel && size > 256 {
                bail!("--pixel wants a small --size (16..256 pixels per frame, got {size})");
            }
            let ci = match &clip {
                Some(_) => Some(b.clip_index(clip.as_deref())?),
                None => None,
            };
            // frame times
            let times: Vec<f32> = match ci {
                Some(ci) => {
                    let c = &b.clips[ci];
                    let n = frames.clamp(1, 64);
                    (0..n)
                        .map(|k| if n == 1 { 0.0 } else if c.looping { c.length * k as f32 / n as f32 } else { c.length * k as f32 / (n - 1) as f32 })
                        .collect()
                }
                None => vec![0.0],
            };
            let poses: Vec<Vec<glam::Mat4>> = times.iter().map(|&tm| match ci { Some(ci) => b.pose(ci, tm), None => b.rest() }).collect();
            // facings: the model turns about the vertical axis through its origin; the camera and
            // the light stay put, so every facing is lit the same way and the origin keeps its pixel
            let names8 = ["S", "SE", "E", "NE", "N", "NW", "W", "SW"];
            let angles: Vec<f32> = match dirs {
                1 => vec![start],
                2 => vec![start + 90.0, start + 270.0],
                n => (0..n).map(|k| start + k as f32 * 360.0 / n as f32).collect(),
            };
            let facing = |a: f32| -> String {
                let k = (a.rem_euclid(360.0) / 22.5).round() as i32;
                if k % 2 == 0 { names8[((k / 2) % 8) as usize].to_string() } else { format!("{:.1}", a.rem_euclid(360.0)) }
            };
            let union = poses.iter().filter_map(|p| b.bounds_with(p)).reduce(|a, z| (a.0.min(z.0), a.1.max(z.1)));
            let Some((lo, hi)) = union else { bail!("the scene is empty") };
            let turned_corners = |a: f32| {
                let r = glam::Mat4::from_rotation_y(a.to_radians());
                render::corners(lo, hi).map(|c| r.transform_point3(c))
            };
            let all: Vec<glam::Vec3> = angles.iter().flat_map(|&a| turned_corners(a)).collect();
            let wlo = all.iter().fold(glam::Vec3::splat(f32::MAX), |m, p| m.min(*p));
            let whi = all.iter().fold(glam::Vec3::splat(f32::MIN), |m, p| m.max(*p));
            let reach = ((whi - wlo).length() * 0.5).max(0.01) + glam::Vec3::new(0.0, (lo.y + hi.y) * 0.5, 0.0).length();
            // window: centred horizontally on the turning axis, vertically on the extent
            let axis = glam::Vec3::new(0.0, (lo.y + hi.y) * 0.5, 0.0);
            let probe = render::sprite_cam(axis, 0.0, pitch, 1.0, reach);
            // frame on the posed vertices in every facing, and on where their ground shadows fall (the shadow
            // light is fixed in the world while the model turns), so nothing is cut at the cell edge
            let mut frame_pts: Vec<glam::Vec3> = Vec::new();
            let sun = render::SPRITE_SHADOW_LIGHT.normalize();
            for pose in &poses {
                let pts = b.points_with(pose);
                let step = (pts.len() / 6000).max(1);
                for &a in &angles {
                    let r = glam::Mat4::from_rotation_y(a.to_radians());
                    for v in pts.iter().step_by(step) {
                        let w = r.transform_point3(*v);
                        frame_pts.push(w);
                        if shadow > 0.0 {
                            frame_pts.push(w - sun * ((w.y - lo.y) / sun.y));
                        }
                    }
                }
            }
            let (mut xm, mut y0, mut y1) = (0.0f32, f32::MAX, f32::MIN);
            for p in &frame_pts {
                let v = render::view_xy(&probe, *p);
                xm = xm.max(v.x.abs());
                y0 = y0.min(v.y);
                y1 = y1.max(v.y);
            }
            let half = (xm.max((y1 - y0) * 0.5) * 1.06).max(0.005);
            let up_axis = {
                let fwd = (probe.target - probe.eye).normalize();
                fwd.cross(probe.up).normalize().cross(fwd)
            };
            let cam = render::sprite_cam(axis + up_axis * ((y0 + y1) * 0.5), 0.0, pitch, half, reach);
            let origin_v = render::view_xy(&cam, glam::Vec3::ZERO);
            let pivot_px = [(origin_v.x / half + 1.0) * 0.5 * size as f32, (1.0 - origin_v.y / half) * 0.5 * size as f32];
            let rd = render::Renderer::new()?;
            let opts = render::Opts { mode: mode_id(&mode)?, wire: false, grid: false, exposure: 1.0, transparent: Some(shadow), light: None };
            let (cols, rows) = (times.len() as u32, angles.len() as u32);
            let mut atlas = image::RgbaImage::new(cols * size, rows * size);
            let mut tiles = Vec::new();
            let mut pix_frames: Vec<(usize, usize, pixel::PixFrame)> = Vec::new(); // (row, frame, pixels), row-major
            for (ri, &a) in angles.iter().enumerate() {
                let turn = glam::Mat4::from_rotation_y(a.to_radians());
                for (fi, pose) in poses.iter().enumerate() {
                    let worlds: Vec<glam::Mat4> = pose.iter().map(|m| turn * *m).collect();
                    let sc = rd.upload_with(b, &worlds, Some((wlo, whi)));
                    if pixel {
                        // 4x render without shadow (coverage, colour) and with it (shadow pixels)
                        let k = 4;
                        let model = rd.render(&sc, &cam, size * k, size * k, &render::Opts { transparent: Some(0.0), ..opts })?;
                        let shadowed = if shadow > 0.0 { Some(rd.render(&sc, &cam, size * k, size * k, &opts)?) } else { None };
                        let mut f = pixel::reduce(&model, shadowed.as_ref(), k);
                        pixel::outline(&mut f, outline_mode);
                        pix_frames.push((ri, fi, f));
                        continue;
                    }
                    let big = rd.render(&sc, &cam, size * 2, size * 2, &opts)?;
                    let img = sheet::downsample2_premul(&big);
                    image::imageops::replace(&mut atlas, &img, (fi as u32 * size) as i64, (ri as u32 * size) as i64);
                    if fi < 8 {
                        tiles.push((sheet::over_checker(&img), format!("{} T={:.2}", facing(a), times[fi])));
                    }
                }
            }
            let mut pal_hex: Vec<String> = Vec::new();
            if pixel {
                let frames_only: Vec<pixel::PixFrame> = pix_frames.into_iter().map(|(_, _, f)| f).collect();
                let pal = pixel::palette(&frames_only, colors);
                pal_hex = pal.iter().map(|c| { let b = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8); format!("#{:02x}{:02x}{:02x}", b[0], b[1], b[2]) }).collect();
                // preview: nearest-neighbour upscale to about 128 px per frame
                let up = (128 / size).max(1);
                for (n, f) in frames_only.iter().enumerate() {
                    let (ri, fi) = (n / times.len(), n % times.len());
                    let img = pixel::to_rgba(f, &pal, shadow);
                    image::imageops::replace(&mut atlas, &img, (fi as u32 * size) as i64, (ri as u32 * size) as i64);
                    if fi < 8 {
                        tiles.push((sheet::over_checker(&pixel::upscale(&img, up)), format!("{} T={:.2}", facing(angles[ri]), times[fi])));
                    }
                }
            }
            let dir = out_dir(&scene, &out)?;
            let base = match &ci {
                Some(ci) => format!("{}.{}", stem(&scene), b.clips[*ci].name),
                None => stem(&scene),
            };
            let png = dir.join(format!("{base}.sprites.png"));
            atlas.save(&png)?;
            let preview = dir.join(format!("{base}.sprites.preview.png"));
            let footer = vec![format!(
                "{} SPRITES  {} DIRS X {} FRAMES  {}PX  PITCH {:.0}  PIVOT X{:.0} Y{:.0}",
                b.name.to_uppercase(),
                rows,
                cols,
                size,
                pitch,
                pivot_px[0],
                pivot_px[1]
            )];
            let pcols = if cols == 1 { rows.min(4) } else { cols.min(8) };
            sheet::compose(&tiles, pcols, &footer).save(&preview)?;
            let (fps, looping) = match ci {
                Some(ci) => {
                    let c = &b.clips[ci];
                    (if c.length > 0.0 { (cols as f32 - if c.looping { 0.0 } else { 1.0 }) / c.length } else { 0.0 }, c.looping)
                }
                None => (0.0, false),
            };
            let mut atlas_json = json!({
                "image": png.file_name().map(|s| s.to_string_lossy().to_string()),
                "frame": [size, size], "cols": cols, "rows": rows,
                "pivot_px": [(pivot_px[0] * 10.0).round() / 10.0, (pivot_px[1] * 10.0).round() / 10.0],
                "metres_per_px": 2.0 * half / size as f32,
                "pitch": pitch, "fps": (fps * 100.0).round() / 100.0, "loop": looping,
                "clip": ci.map(|ci| b.clips[ci].name.clone()),
                "times": times.iter().map(|t| (t * 1000.0).round() / 1000.0).collect::<Vec<_>>(),
                "rows_info": angles.iter().enumerate().map(|(r, &a)| json!({"row": r, "facing": facing(a), "angle": a.rem_euclid(360.0)})).collect::<Vec<_>>(),
                "note": "row = facing on screen (S = towards the viewer, E = screen right); column = frame; pivot_px = where the model's origin (feet) lands in every frame",
            });
            if pixel {
                atlas_json["pixel_art"] = json!({"colors": pal_hex.len(), "palette": pal_hex, "outline": outline, "shadow_alpha": shadow,
                    "note": "hard pixels: alpha is 0, 255 or the shadow alpha; scale by whole numbers with nearest-neighbour filtering"});
            }
            if let Some(ci) = ci {
                let sp = b.clips[ci].speed.length();
                if sp > 0.0 {
                    // an in-place walk/run: move the sprite at this ground speed so the feet do not slide
                    atlas_json["speed_m_per_s"] = json!((sp * 1000.0).round() / 1000.0);
                    atlas_json["speed_px_per_s_side"] = json!((sp / (2.0 * half / size as f32) * 10.0).round() / 10.0);
                }
            }
            let jpath = dir.join(format!("{base}.sprites.json"));
            std::fs::write(&jpath, serde_json::to_string_pretty(&atlas_json)?)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "sprites": png, "atlas": jpath, "preview": preview, "rows": rows, "cols": cols,
                    "pivot_px": atlas_json["pivot_px"], "ms": {"script": l.ms_script, "build": l.ms_build, "render": t.elapsed().as_millis()},
                }))?
            );
        }
        Cmd::Turntable { scene, frames, size, fps, pitch, mode, gif, out } => {
            let l = load(&scene)?;
            let t = Instant::now();
            let rd = render::Renderer::new()?;
            let sc = rd.upload(&l.built);
            let opts = render::Opts { mode: mode_id(&mode)?, wire: false, grid: true, exposure: 1.0, transparent: None, light: None };
            let dir = out_dir(&scene, &out)?;
            let tmp = dir.join(format!(".{}-frames", stem(&scene)));
            std::fs::create_dir_all(&tmp)?;
            for f in 0..frames.max(1) {
                let yaw = f as f32 / frames.max(1) as f32 * 360.0;
                let cam = render::orbit_cam(sc.bmin, sc.bmax, yaw, pitch, 1.0, 1.0);
                let img = rd.render(&sc, &cam, size, size, &opts)?;
                img.save(tmp.join(format!("f{f:04}.png")))?;
            }
            let ext = if gif { "gif" } else { "mp4" };
            let video = dir.join(format!("{}.turntable.{ext}", stem(&scene)));
            let res = encode_video(&tmp, fps, gif, &video);
            std::fs::remove_dir_all(&tmp).ok();
            res?;
            println!("{}", json!({"video": video, "frames": frames, "ms": t.elapsed().as_millis()}));
        }
    }
    Ok(())
}
