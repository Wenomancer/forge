//! forge: a small, AI-driven 3D modelling / rendering tool used only from the terminal.

mod build;
mod check;
mod decimate;
mod gltf;
mod mesh;
mod prims;
mod render;
mod scene;
mod script;
mod sdf;
mod sheet;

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
        /// lit | clay | normals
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
        o => bail!("unknown mode '{o}' (lit, clay, normals)"),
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
                    "glb": glb, "ms": {"script": l.ms_script, "build": l.ms_build}, "check": r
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
                    "warnings": r.warnings, "notes": r.notes,
                }))?
            );
        }
        Cmd::Render { scene, size, view, yaw, pitch, zoom, mode, wire, nogrid, ss, exposure, out } => {
            let l = load(&scene)?;
            let (w, h) = parse_size(&size)?;
            let ss = ss.clamp(1, 4);
            let t = Instant::now();
            let rd = render::Renderer::new()?;
            let sc = rd.upload(&l.built);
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
            let pattern = tmp.join("f%04d.png");
            let mut cmd = std::process::Command::new("ffmpeg");
            cmd.args(["-y", "-loglevel", "error", "-framerate", &fps.to_string(), "-i"]).arg(&pattern);
            if gif {
                cmd.args(["-vf", "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4"]);
            } else {
                cmd.args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20"]);
            }
            let status = cmd.arg(&video).status().context("ffmpeg not found (brew install ffmpeg)")?;
            std::fs::remove_dir_all(&tmp).ok();
            if !status.success() {
                bail!("ffmpeg failed");
            }
            println!("{}", json!({"video": video, "frames": frames, "ms": t.elapsed().as_millis()}));
        }
    }
    Ok(())
}
