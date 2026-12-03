//! forge: a small, AI-driven 3D modelling / rendering tool used only from the terminal.

mod build;
mod check;
mod decimate;
mod gltf;
mod mesh;
mod motion;
mod prims;
mod render;
mod scene;
mod script;
mod sdf;
mod sheet;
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
    /// Print the check report only (JSON)
    Check { scene: PathBuf },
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
        #[arg(long, default_value_t = 320)]
        size: u32,
        #[arg(long, default_value = "iso")]
        view: String,
        /// Orbit angle around Y in degrees; overrides --view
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
    /// Print the scene API reference
    Api,
    /// Write a template scene file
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
    let mut desc = script::run_file(scene)?;
    let ms_script = t0.elapsed().as_millis();
    if desc.root.name.is_none() {
        desc.root.name = Some(stem(scene));
    }
    let t1 = Instant::now();
    let built = build::build(&desc, &stem(scene))?;
    Ok(Loaded { built, ms_script, ms_build: t1.elapsed().as_millis() })
}

fn parse_size(s: &str) -> Result<(u32, u32)> {
    let (a, b) = s.split_once('x').ok_or_else(|| anyhow!("size must look like 1600x1200"))?;
    Ok((a.trim().parse()?, b.trim().parse()?))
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

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Api => {
            print!("{}", include_str!("api.md"));
        }
        Cmd::New { file } => {
            if file.exists() {
                bail!("{} already exists", file.display());
            }
            std::fs::write(&file, include_str!("template.luau"))?;
            println!("{}", json!({"ok": true, "created": file}));
        }
        Cmd::Check { scene } => {
            let l = load(&scene)?;
            let r = check::check(&l.built);
            println!("{}", serde_json::to_string_pretty(&r)?);
        }
        Cmd::Build { scene, out } => {
            let l = load(&scene)?;
            let dir = out_dir(&scene, &out)?;
            let glb = dir.join(format!("{}.glb", stem(&scene)));
            gltf::write_glb(&l.built, &glb)?;
            let r = check::check(&l.built);
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "glb": glb, "ms": {"script": l.ms_script, "build": l.ms_build}, "clips": clip_summary(&l.built), "check": r
                }))?
            );
        }
        Cmd::Look { scene, size, views, mode, wire, nogrid, out } => {
            let l = load(&scene)?;
            let t = Instant::now();
            let rd = render::Renderer::new()?;
            let sc = rd.upload(&l.built);
            let opts = render::Opts { mode: mode_id(&mode)?, wire, grid: !nogrid, exposure: 1.0 };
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
                    "size_m": r.size_m, "tris": r.tris, "parts": r.parts, "ground": r.ground,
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
            let opts = render::Opts { mode: mode_id(&mode)?, wire, grid: !nogrid, exposure };
            let big = rd.render(&sc, &cam, w * ss, h * ss, &opts)?;
            let img = if ss > 1 { image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle) } else { big };
            let dir = out_dir(&scene, &out)?;
            let png = dir.join(format!("{}.render.png", stem(&scene)));
            img.save(&png)?;
            println!("{}", json!({"render": png, "ms": t.elapsed().as_millis()}));
        }
        Cmd::Anim { scene, clip, frames, size, view, yaw, pitch, mode, video, gif, vsize, out } => {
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
                        warnings.push(format!("t={tm:.2}s: goes {:.3} m below the ground", ground - lo.y));
                    }
                }
            }
            let mot = motion::check_clip(b, ci);
            warnings.extend(mot.warnings.iter().cloned());
            let rd = render::Renderer::new()?;
            let opts = render::Opts { mode: mode_id(&mode)?, wire: false, grid: true, exposure: 1.0 };
            let cam_for = |sc: &render::SceneGpu, aspect: f32| -> Result<render::Camera> {
                Ok(match yaw {
                    Some(y) => render::orbit_cam(sc.bmin, sc.bmax, y, pitch, aspect, 1.0),
                    None => render::named_view(&view, sc.bmin, sc.bmax, aspect)?.cam,
                })
            };
            let n = frames.clamp(1, 24);
            let mut tiles = Vec::new();
            for k in 0..n {
                let tm = if n == 1 { 0.0 } else if c.looping { c.length * k as f32 / n as f32 } else { c.length * k as f32 / (n - 1) as f32 };
                let sc = rd.upload_with(b, &b.pose(ci, tm), union);
                tiles.push((rd.render(&sc, &cam_for(&sc, 1.0)?, size, size, &opts)?, format!("T={tm:.2}S")));
            }
            let dir = out_dir(&scene, &out)?;
            let cols = if n <= 6 { n } else { n.div_ceil(2) };
            let footer = vec![format!(
                "{} / CLIP {}  {:.2}S{}  {} TRACKS  {} FRAMES @ {:.0} FPS",
                b.name.to_uppercase(),
                c.name.to_uppercase(),
                c.length,
                if c.looping { " LOOP" } else { "" },
                c.channels.len(),
                c.times.len(),
                if c.length > 0.0 { (c.times.len() - 1) as f32 / c.length } else { 0.0 }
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
                    match cam_for(&sc, 1.0).and_then(|cam| rd.render(&sc, &cam, vsize, vsize, &opts)) {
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
                    "moving": mot.moving, "warnings": warnings, "clips": clip_summary(b),
                }))?
            );
        }
        Cmd::Turntable { scene, frames, size, fps, pitch, mode, gif, out } => {
            let l = load(&scene)?;
            let t = Instant::now();
            let rd = render::Renderer::new()?;
            let sc = rd.upload(&l.built);
            let opts = render::Opts { mode: mode_id(&mode)?, wire: false, grid: true, exposure: 1.0 };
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
