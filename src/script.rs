//! Runs a scene script (Luau, sandboxed) and returns the scene description.

use crate::scene::SceneDesc;
use anyhow::{Result, anyhow};
use mlua::{Function, Lua, LuaSerdeExt, Value, Variadic, VmState};
use std::path::Path;
use std::time::{Duration, Instant};

const PRELUDE: &str = include_str!("prelude.luau");
const TIMEOUT: Duration = Duration::from_secs(30);

pub type Overrides = serde_json::Map<String, serde_json::Value>;

pub fn run_file(path: &Path, over: &Overrides) -> Result<SceneDesc> {
    let src = std::fs::read_to_string(path).map_err(|e| anyhow!("cannot read {}: {e}", path.display()))?;
    let chunk = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "scene".into());
    run_source_with(&src, &chunk, over)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn run_source(src: &str, chunk_name: &str) -> Result<SceneDesc> {
    run_source_with(src, chunk_name, &Overrides::new())
}

/// `over` sets values for knobs the script declares with `params{}` (read by the prelude at load).
pub fn run_source_with(src: &str, chunk_name: &str, over: &Overrides) -> Result<SceneDesc> {
    let lua = Lua::new();
    lua.set_memory_limit(2 << 30).map_err(lua_err)?;
    let start = Instant::now();
    lua.set_interrupt(move |_| {
        if start.elapsed() > TIMEOUT {
            Err(mlua::Error::runtime("script timed out (30 s): check for endless loops"))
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
        let n = v.as_f64().ok_or_else(|| anyhow!("param '{k}' must be a number, got {v}"))?;
        ov.set(k.as_str(), n).map_err(lua_err)?;
    }
    lua.globals().set("__PARAMS", ov).map_err(lua_err)?;
    lua.load(PRELUDE).set_name("=forge-prelude").exec().map_err(lua_err)?;
    lua.sandbox(true).map_err(lua_err)?;
    let ret: Value = lua.load(src).set_name(format!("@{chunk_name}")).eval().map_err(lua_err)?;
    let fin: Function = lua.globals().get("__finalize").map_err(lua_err)?;
    let desc_v: Value = fin.call(ret).map_err(lua_err)?;
    let desc: SceneDesc = lua.from_value(desc_v).map_err(|e| anyhow!("scene data error: {e}"))?;
    Ok(desc)
}

fn lua_err(e: mlua::Error) -> anyhow::Error {
    // keep the first line(s) that matter; drop the Rust-side stack noise
    let s = e.to_string();
    let mut lines: Vec<&str> = Vec::new();
    for l in s.lines() {
        if l.trim_start().starts_with("stack traceback") {
            break;
        }
        lines.push(l);
    }
    anyhow!("{}", lines.join("\n"))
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
