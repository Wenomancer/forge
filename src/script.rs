//! Runs a scene script (Luau, sandboxed) and returns the scene description.

use crate::errors::{Code, coded, take_tag};
use crate::scene::SceneDesc;
use anyhow::Result;
use mlua::{Function, Lua, LuaSerdeExt, Value, Variadic, VmState};
use std::path::Path;
use std::time::{Duration, Instant};

const PRELUDE: &str = include_str!("prelude.luau");
/// Generators: built on the prelude's constructors, callable from scenes and from IR files
const GEN_BUILDING: &str = include_str!("gen_building.luau");
/// What an IR file runs: its sections go to the generator as data (`__IR`), never as code.
const IR_MAIN: &str = "constraints(__IR.constraints)\n\
return building{ name = __IR.asset, seed = __IR.seed, structure = __IR.structure, parts = __IR.parts, materials = __IR.materials }\n";
const TIMEOUT: Duration = Duration::from_secs(30);

/// The script memory limit; FORGE_SCRIPT_MEMORY_MB lowers it, for tests.
fn script_memory() -> usize {
    let max = crate::limits::SCRIPT_MEMORY;
    std::env::var("FORGE_SCRIPT_MEMORY_MB").ok().and_then(|v| v.parse::<usize>().ok()).filter(|m| *m > 0).map_or(max, |m| (m << 20).min(max))
}

/// The script time limit; FORGE_SCRIPT_TIMEOUT (seconds) lowers it, for tests.
fn timeout() -> Duration {
    std::env::var("FORGE_SCRIPT_TIMEOUT").ok().and_then(|v| v.parse::<f64>().ok()).filter(|s| *s > 0.0).map(Duration::from_secs_f64).map_or(TIMEOUT, |t| t.min(TIMEOUT))
}

pub type Overrides = serde_json::Map<String, serde_json::Value>;

/// A `.luau` scene, or a `.json` IR document (compiled by its generator).
pub fn run_file(path: &Path, over: &Overrides) -> Result<SceneDesc> {
    let src = std::fs::read_to_string(path).map_err(|e| coded(Code::Io, format!("cannot read {}: {e}", path.display())))?;
    let chunk = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "scene".into());
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        if !over.is_empty() {
            return Err(coded(Code::Param, "--param sets knobs of .luau scenes; an IR file states its values itself"));
        }
        return run_ir(&crate::ir::parse(&src, &chunk)?, &chunk);
    }
    run_source_with(&src, &chunk, over)
}

/// Compile a validated IR document with its generator.
pub fn run_ir(ir: &crate::ir::Ir, chunk: &str) -> Result<SceneDesc> {
    let lua = prepare(&Overrides::new())?;
    let v = lua.to_value(ir).map_err(lua_err)?;
    lua.globals().set("__IR", v).map_err(lua_err)?;
    lua.sandbox(true).map_err(lua_err)?;
    let run = || -> mlua::Result<Value> {
        let ret: Value = lua.load(IR_MAIN).set_name(format!("@{chunk}")).eval()?;
        let fin: Function = lua.globals().get("__finalize")?;
        fin.call(ret)
    };
    // positions in IR_MAIN mean nothing to the reader of the IR file: drop them
    let desc_v = run().map_err(|e| {
        let e = lua_err(e);
        let code = crate::errors::code_of(&e).unwrap_or(Code::Script);
        let msg = e.to_string();
        let pre = format!("{chunk}:");
        let msg = match msg.strip_prefix(&pre).and_then(|r| r.split_once(": ")) {
            Some((line, rest)) if line.chars().all(|c| c.is_ascii_digit()) => format!("{chunk}: {rest}"),
            _ => msg,
        };
        coded(code, msg)
    })?;
    lua.from_value(desc_v).map_err(|e| coded(Code::Param, format!("scene data error: {e}")))
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn run_source(src: &str, chunk_name: &str) -> Result<SceneDesc> {
    run_source_with(src, chunk_name, &Overrides::new())
}

/// `over` sets values for knobs the script declares with `params{}` (read by the prelude at load).
pub fn run_source_with(src: &str, chunk_name: &str, over: &Overrides) -> Result<SceneDesc> {
    let lua = prepare(over)?;
    lua.sandbox(true).map_err(lua_err)?;
    let ret: Value = lua.load(src).set_name(format!("@{chunk_name}")).eval().map_err(lua_err)?;
    let fin: Function = lua.globals().get("__finalize").map_err(lua_err)?;
    let desc_v: Value = fin.call(ret).map_err(lua_err)?;
    let desc: SceneDesc = lua.from_value(desc_v).map_err(|e| coded(Code::Param, format!("scene data error: {e}")))?;
    Ok(desc)
}

/// Validators the prelude and generators call: the IR's own checks, so scenes and IR files agree.
/// Each returns the normalized table, or nil and the message.
fn ir_checks(lua: &Lua) -> mlua::Result<()> {
    use crate::build::lua_json;
    let building = lua.create_function(move |lua, t: Value| {
        let v = lua_json(lua.from_value::<serde_json::Value>(t)?);
        let Some(m) = v.as_object() else {
            return Ok((Value::Nil, lua.to_value("expected a table")?));
        };
        match crate::ir::building_sections(m, "") {
            Ok((s, p, mats)) => {
                let out = lua.create_table()?;
                out.set("structure", lua.to_value(&s)?)?;
                out.set("parts", lua.to_value(&p)?)?;
                out.set("materials", lua.to_value(&mats)?)?;
                Ok((Value::Table(out), Value::Nil))
            }
            Err(e) => Ok((Value::Nil, lua.to_value(&e.to_string())?)),
        }
    })?;
    let constraints = lua.create_function(move |lua, t: Value| {
        let v = lua_json(lua.from_value::<serde_json::Value>(t)?);
        match crate::ir::constraints(Some(&v), "constraints") {
            Ok(c) => Ok((lua.to_value(&c)?, Value::Nil)),
            Err(e) => Ok((Value::Nil, lua.to_value(&e.to_string())?)),
        }
    })?;
    let preset = lua.create_function(move |lua, name: Value| {
        let v = lua_json(lua.from_value::<serde_json::Value>(name)?);
        match crate::ir::material(&v, "preset") {
            Ok(m) => {
                let out = lua.create_table()?;
                out.set("color", m.color)?;
                out.set("rough", m.rough)?;
                out.set("metal", m.metal)?;
                Ok((Value::Table(out), Value::Nil))
            }
            Err(e) => Ok((Value::Nil, lua.to_value(&e.to_string())?)),
        }
    })?;
    lua.globals().set("__ir_building", building)?;
    lua.globals().set("__ir_constraints", constraints)?;
    lua.globals().set("__ir_preset", preset)?;
    Ok(())
}

/// A Luau state with the limits, the prelude and the generators loaded (not yet sandboxed).
fn prepare(over: &Overrides) -> Result<Lua> {
    let lua = Lua::new();
    lua.set_memory_limit(script_memory()).map_err(lua_err)?;
    let start = Instant::now();
    let limit = timeout();
    lua.set_interrupt(move |_| {
        if start.elapsed() > limit {
            Err(mlua::Error::runtime(format!("[E_TIMEOUT] script timed out ({:.0} s): check for endless loops", limit.as_secs_f64())))
        } else {
            Ok(VmState::Continue)
        }
    });
    // print goes to stderr so stdout stays machine-readable
    let print = lua
        .create_function(|_, args: Variadic<Value>| {
            let parts: Vec<String> = args.iter().map(|v| v.to_string().unwrap_or_else(|_| format!("{v:?}"))).collect();
            eprintln!("[script] {}", parts.join("\t"));
            Ok(())
        })
        .map_err(lua_err)?;
    lua.globals().set("print", print).map_err(lua_err)?;
    let ov = lua.create_table().map_err(lua_err)?;
    for (k, v) in over {
        let n = v.as_f64().ok_or_else(|| coded(Code::Param, format!("param '{k}' must be a number, got {v}")))?;
        ov.set(k.as_str(), n).map_err(lua_err)?;
    }
    lua.globals().set("__PARAMS", ov).map_err(lua_err)?;
    {
        use crate::limits::*;
        let l = lua.create_table().map_err(lua_err)?;
        for (k, v) in [
            ("seg", SEG_MAX),
            ("rseg", RSEG_MAX),
            ("bseg", BSEG_MAX),
            ("div", DIV_MAX),
            ("smooth", SMOOTH_MAX),
            ("fur", FUR_MAX),
            ("copies", COPIES_MAX),
            ("fps", FPS_MAX),
            ("frames", FRAMES_MAX),
            ("tris", TRIS_MAX as usize),
            ("nodes", NODES_MAX),
        ] {
            l.set(k, v).map_err(lua_err)?;
        }
        lua.globals().set("__LIMITS", l).map_err(lua_err)?;
    }
    ir_checks(&lua).map_err(lua_err)?;
    lua.load(PRELUDE).set_name("=forge-prelude").exec().map_err(lua_err)?;
    lua.load(GEN_BUILDING).set_name("=forge-gen-building").exec().map_err(lua_err)?;
    Ok(lua)
}

/// The kind of a Luau error from its variant (syntax, out of memory), looking through wrappers.
fn lua_kind(e: &mlua::Error) -> Option<Code> {
    match e {
        mlua::Error::SyntaxError { .. } => Some(Code::Syntax),
        mlua::Error::MemoryError(_) => Some(Code::Memory),
        mlua::Error::CallbackError { cause, .. } => lua_kind(cause),
        mlua::Error::WithContext { cause, .. } => lua_kind(cause),
        _ => None,
    }
}

fn lua_err(e: mlua::Error) -> anyhow::Error {
    // keep the first line(s) that matter; drop the Rust-side stack noise
    let kind = lua_kind(&e);
    let s = e.to_string();
    let mut lines: Vec<&str> = Vec::new();
    for l in s.lines() {
        if l.trim_start().starts_with("stack traceback") {
            break;
        }
        lines.push(l);
    }
    // the prelude tags its errors ([E_PARAM] ...); untagged run-time errors are the script's own
    let joined = lines.join("\n");
    let (tag, msg) = take_tag(joined.strip_prefix("runtime error: ").unwrap_or(&joined));
    let msg = match kind {
        Some(Code::Memory) => format!("{msg} (the scene script may use {} MB; check for runaway loops or huge tables)", script_memory() >> 20),
        _ => msg,
    };
    coded(tag.or(kind).unwrap_or(Code::Script), msg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Geo;

    #[test]
    fn basic_scene() {
        let d = run_source(
            r#"
            local wood = mat{ color = "wood", rough = 0.8 }
            return group{ name = "root", mat = wood,
              box{ size = {1, 0.5, 0.5}, bevel = 0.02, at = {0, 0.25, 0} },
              mirror(cyl{ name = "leg_L", r = 0.05, h = 0.4, at = {0.4, 0.2, 0} }, "x"),
              sculpt{ S.sphere{ r = 0.2 }, S.capsule{ a = {0,0,0}, b = {0,0.4,0}, r = 0.05, blend = 0.05 } },
            }
            "#,
            "test.luau",
        )
        .unwrap();
        assert_eq!(d.materials.len(), 1);
        assert_eq!(d.root.children.len(), 4);
        assert_eq!(d.root.children[2].name.as_deref(), Some("leg_R"));
        assert_eq!(d.root.children[2].t.scale[0], -1.0);
        assert!(matches!(d.root.children[3].geo, Geo::Sculpt { .. }));
    }

    #[test]
    fn params_knobs() {
        let src = r#"
            local P = params{ leg = { 1.0, 0.5, 2.0, "leg length" }, w = { default = 0.3, min = 0.1, max = 0.5 } }
            return box{ size = { P.w, P.leg, P.w } }
        "#;
        let d = run_source(src, "p.luau").unwrap();
        assert_eq!(d.params["leg"].value, 1.0);
        assert_eq!(d.params["leg"].describe.as_deref(), Some("leg length"));
        let mut o = Overrides::new();
        o.insert("leg".into(), serde_json::json!(1.5));
        let d = run_source_with(src, "p.luau", &o).unwrap();
        assert_eq!(d.params["leg"].value, 1.5);
        o.insert("leg".into(), serde_json::json!(3.0));
        let e = run_source_with(src, "p.luau", &o).unwrap_err().to_string();
        assert!(e.contains("outside"), "{e}");
        let mut o = Overrides::new();
        o.insert("arm".into(), serde_json::json!(1.0));
        let e = run_source_with(src, "p.luau", &o).unwrap_err().to_string();
        assert!(e.contains("unknown param 'arm'"), "{e}");
        let e = run_source("local P = params{ a = {1, 0, 2} } return box{ size = { P.b, 1, 1 } }", "q.luau").unwrap_err().to_string();
        assert!(e.contains("'b' is not declared"), "{e}");
        let d = run_source("return box{}", "n.luau").unwrap();
        assert!(d.params.is_empty());
    }

    #[test]
    fn helpful_errors() {
        let e = run_source("return box{ sz = 1 }", "t.luau").unwrap_err().to_string();
        assert!(e.contains("unknown parameter 'sz'") && e.contains("t.luau:1"), "{e}");
        let e = run_source("local x = 1", "t.luau").unwrap_err().to_string();
        assert!(e.contains("must end with 'return"), "{e}");
    }
}
