//! Semantic design IR, version 1 (guide §3): a versioned, strict JSON description of an asset that a
//! generator compiles into the general part graph (scene nodes + relations, see `gen_building.luau`).
//!
//! Strict means nothing is ignored: unknown fields (with a "did you mean"), wrong types, fractions where a
//! count is expected, out-of-range values, duplicate keys and a `schema_version` this forge does not read
//! are all errors that name the JSON path (`$.structure.floors: ...`). Requests that contradict each other
//! (a balcony on a one-floor house, more windows than fit) are E_CONSTRAINT errors from the generator.
//!
//! The Luau constructors that take the same sections (`building{}`, `constraints{}`) are checked by these
//! same functions, so a scene and an IR file cannot disagree on what is valid.

use crate::errors::{Code, coded};
use anyhow::Result;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;

pub const SCHEMA_VERSION: u64 = 1;

/// A whole IR document, normalized: every default filled in, materials resolved to colours.
#[derive(Serialize, Clone, Debug)]
pub struct Ir {
    pub schema_version: u64,
    pub asset: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub seed: u64,
    pub style: String,
    pub units: String,
    pub generator: String,
    pub structure: Structure,
    pub parts: Parts,
    pub materials: BTreeMap<String, Mat>,
    pub constraints: Constraints,
}

/// `structure` of the building generator: the massing.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Structure {
    pub floors: u32,
    /// along x (the front faces +z)
    pub width: f64,
    /// along z
    pub depth: f64,
    pub floor_height: f64,
    /// gable | flat
    pub roof: String,
    /// gable roof slope in degrees
    pub roof_pitch: f64,
    /// how far the roof reaches past the walls (m)
    pub overhang: f64,
    /// how far each upper floor sticks out over the one below (m), the timber-house jetty
    pub jetty: f64,
}

/// `parts` of the building generator: what it puts on the massing.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Parts {
    /// windows on the whole house; the generator spreads them over the facades
    pub windows: u32,
    pub door: bool,
    pub chimney: bool,
    pub balcony: bool,
    /// timber framing on the plaster floors
    pub timber_frame: bool,
    /// the ground floor in the `base` material (stone), the floors above in `walls`
    pub stone_base: bool,
}

/// A material: a preset (optionally with overrides) or plain values. Normalized: all four are set.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Mat {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// #rrggbb (sRGB)
    pub color: String,
    pub rough: f64,
    pub metal: f64,
}

/// Requirements on the result. Hard ones stop `forge build`; ones forge cannot meet yet are reported.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Constraints {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_triangles: Option<u64>,
    pub generate_uv: bool,
    pub generate_collision: bool,
    /// LOD0 included: 1 = only the full mesh
    pub lod_levels: u32,
}

impl Default for Constraints {
    fn default() -> Self {
        Constraints { max_triangles: None, generate_uv: true, generate_collision: false, lod_levels: 1 }
    }
}

/// Named materials of the stylized low-poly style: (name, colour, roughness, metalness).
pub const PRESETS: &[(&str, &str, f64, f64)] = &[
    ("aged_plaster", "#e6d8b8", 0.9, 0.0),
    ("white_plaster", "#efe9dc", 0.9, 0.0),
    ("stone", "#8d8a82", 0.95, 0.0),
    ("dark_stone", "#6e6b65", 0.95, 0.0),
    ("sandstone", "#c9ae7c", 0.92, 0.0),
    ("brick", "#9c4a35", 0.9, 0.0),
    ("red_tiles", "#a3452f", 0.85, 0.0),
    ("slate", "#4a5058", 0.8, 0.0),
    ("thatch", "#b8954a", 1.0, 0.0),
    ("dark_wood", "#4a3222", 0.8, 0.0),
    ("oak", "#8a6238", 0.75, 0.0),
    ("pine", "#b98a52", 0.7, 0.0),
    ("painted_green", "#3f6b4a", 0.7, 0.0),
    ("painted_blue", "#3d5a7a", 0.7, 0.0),
    ("glass", "#2a3846", 0.15, 0.0),
    ("iron", "#5d6066", 0.5, 1.0),
];

/// Material roles of the building generator and their default presets.
pub const BUILDING_ROLES: &[(&str, &str)] = &[
    ("walls", "aged_plaster"),
    ("base", "stone"),
    ("plinth", "dark_stone"),
    ("roof", "red_tiles"),
    ("frame", "dark_wood"),
    ("glass", "glass"),
    ("chimney", "stone"),
];

const TOP_KEYS: &[&str] =
    &["schema_version", "asset", "description", "seed", "style", "units", "generator", "structure", "parts", "materials", "constraints"];
const STRUCTURE_KEYS: &[&str] = &["floors", "width", "depth", "floor_height", "roof", "roof_pitch", "overhang", "jetty"];
const PARTS_KEYS: &[&str] = &["windows", "door", "chimney", "balcony", "timber_frame", "stone_base"];
const MAT_KEYS: &[&str] = &["preset", "color", "rough", "metal"];
const CONSTRAINT_KEYS: &[&str] = &["max_triangles", "generate_uv", "generate_collision", "lod_levels"];
pub const STYLES: &[&str] = &["stylized_low_poly"];
pub const UNITS: &[&str] = &["meters"];
pub const GENERATORS: &[&str] = &["building"];
pub const ROOFS: &[&str] = &["gable", "flat"];

// ------------------------------------------------------------------ strict JSON (duplicate keys are errors)

struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor).map(Strict)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_bool<E>(self, v: bool) -> std::result::Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E>(self, v: i64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_u64<E>(self, v: u64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> std::result::Result<Value, E> {
        serde_json::Number::from_f64(v).map(Value::Number).ok_or_else(|| E::custom("numbers must be finite"))
    }
    fn visit_str<E>(self, v: &str) -> std::result::Result<Value, E> {
        Ok(Value::String(v.to_string()))
    }
    fn visit_string<E>(self, v: String) -> std::result::Result<Value, E> {
        Ok(Value::String(v))
    }
    fn visit_unit<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_none<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> std::result::Result<Value, A::Error> {
        let mut v = Vec::new();
        while let Some(Strict(x)) = a.next_element()? {
            v.push(x);
        }
        Ok(Value::Array(v))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> std::result::Result<Value, A::Error> {
        let mut m = Map::new();
        while let Some(k) = a.next_key::<String>()? {
            if m.contains_key(&k) {
                return Err(de::Error::custom(format!("duplicate key '{k}'")));
            }
            let Strict(v) = a.next_value()?;
            m.insert(k, v);
        }
        Ok(Value::Object(m))
    }
}

/// Parse JSON text, refusing duplicate keys. Syntax errors carry the line and column.
pub fn parse_json(src: &str, file: &str) -> Result<Value> {
    let mut d = serde_json::Deserializer::from_str(src);
    let v = Strict::deserialize(&mut d).map_err(|e| coded(Code::Syntax, format!("{file}: {e}")))?;
    d.end().map_err(|e| coded(Code::Syntax, format!("{file}: {e}")))?;
    Ok(v.0)
}

// ------------------------------------------------------------------ validation with JSON paths

fn bad(path: &str, msg: impl fmt::Display) -> anyhow::Error {
    coded(Code::Schema, format!("{path}: {msg}"))
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "true/false",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + usize::from(a[i - 1] != b[j - 1]));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// " (did you mean 'x'?)" when one allowed name is close to what was written
fn did_you_mean(got: &str, allowed: &[&str]) -> String {
    let best = allowed.iter().map(|a| (edit_distance(got, a), *a)).min();
    match best {
        Some((d, a)) if d <= 2 || (d <= 3 && got.len() > 6) => format!(" (did you mean '{a}'?)"),
        _ => String::new(),
    }
}

fn obj<'a>(v: &'a Value, path: &str, allowed: &[&str]) -> Result<&'a Map<String, Value>> {
    let Value::Object(m) = v else {
        return Err(bad(path, format!("must be an object, got {}", kind(v))));
    };
    for k in m.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(bad(&format!("{path}.{k}"), format!("unknown field{} (allowed: {})", did_you_mean(k, allowed), allowed.join(", "))));
        }
    }
    Ok(m)
}

fn field<'a>(m: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    m.get(key).filter(|v| !v.is_null())
}

fn missing(path: &str, key: &str, what: &str) -> anyhow::Error {
    bad(&format!("{path}.{key}"), format!("missing: {what}"))
}

fn whole(m: &Map<String, Value>, path: &str, key: &str, def: Option<u64>, lo: u64, hi: u64) -> Result<u64> {
    let p = format!("{path}.{key}");
    let Some(v) = field(m, key) else {
        return def.ok_or_else(|| missing(path, key, &format!("a whole number {lo}..{hi}")));
    };
    let x = v.as_f64().ok_or_else(|| bad(&p, format!("must be a whole number {lo}..{hi}, got {}", kind(v))))?;
    if x.fract() != 0.0 || x < 0.0 {
        return Err(bad(&p, format!("must be a whole number {lo}..{hi}, got {x}")));
    }
    let n = x as u64;
    if n < lo || n > hi {
        return Err(bad(&p, format!("must be {lo}..{hi}, got {n}")));
    }
    Ok(n)
}

fn number(m: &Map<String, Value>, path: &str, key: &str, def: Option<f64>, lo: f64, hi: f64) -> Result<f64> {
    let p = format!("{path}.{key}");
    let Some(v) = field(m, key) else {
        return def.ok_or_else(|| missing(path, key, &format!("a number {lo}..{hi}")));
    };
    let x = v.as_f64().ok_or_else(|| bad(&p, format!("must be a number {lo}..{hi}, got {}", kind(v))))?;
    if !(lo..=hi).contains(&x) {
        return Err(bad(&p, format!("must be {lo}..{hi}, got {x}")));
    }
    Ok(x)
}

fn boolean(m: &Map<String, Value>, path: &str, key: &str, def: bool) -> Result<bool> {
    match field(m, key) {
        None => Ok(def),
        Some(Value::Bool(b)) => Ok(*b),
        Some(v) => Err(bad(&format!("{path}.{key}"), format!("must be true or false, got {}", kind(v)))),
    }
}

fn choice(m: &Map<String, Value>, path: &str, key: &str, def: Option<&str>, allowed: &[&str]) -> Result<String> {
    let p = format!("{path}.{key}");
    let Some(v) = field(m, key) else {
        return def.map(str::to_string).ok_or_else(|| missing(path, key, &format!("one of {}", allowed.join(", "))));
    };
    let Value::String(s) = v else {
        return Err(bad(&p, format!("must be one of {}, got {}", allowed.join(", "), kind(v))));
    };
    if !allowed.contains(&s.as_str()) {
        return Err(bad(&p, format!("'{s}' is not supported{} (one of: {})", did_you_mean(s, allowed), allowed.join(", "))));
    }
    Ok(s.clone())
}

fn hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// One material: a preset name, or { preset?, color?, rough?, metal? } (a preset with overrides, or plain values).
pub fn material(v: &Value, path: &str) -> Result<Mat> {
    let names: Vec<&str> = PRESETS.iter().map(|p| p.0).collect();
    let preset = |name: &str, p: &str| -> Result<Mat> {
        let Some(&(n, c, r, m)) = PRESETS.iter().find(|x| x.0 == name) else {
            return Err(bad(p, format!("unknown material '{name}'{} (presets: {})", did_you_mean(name, &names), names.join(", "))));
        };
        Ok(Mat { preset: Some(n.to_string()), color: c.to_string(), rough: r, metal: m })
    };
    match v {
        Value::String(s) => preset(s, path),
        Value::Object(_) => {
            let m = obj(v, path, MAT_KEYS)?;
            let mut out = match field(m, "preset") {
                Some(Value::String(s)) => preset(s, &format!("{path}.preset"))?,
                Some(x) => return Err(bad(&format!("{path}.preset"), format!("must be a preset name, got {}", kind(x)))),
                None => {
                    if field(m, "color").is_none() {
                        return Err(missing(path, "color", "'#rrggbb' (or give a preset)"));
                    }
                    Mat { preset: None, color: String::new(), rough: 0.8, metal: 0.0 }
                }
            };
            if let Some(c) = field(m, "color") {
                match c {
                    Value::String(s) if hex_color(s) => out.color = s.to_ascii_lowercase(),
                    _ => return Err(bad(&format!("{path}.color"), format!("must be '#rrggbb', got {c}"))),
                }
            }
            out.rough = number(m, path, "rough", Some(out.rough), 0.0, 1.0)?;
            out.metal = number(m, path, "metal", Some(out.metal), 0.0, 1.0)?;
            Ok(out)
        }
        _ => Err(bad(path, format!("must be a preset name or an object, got {}", kind(v)))),
    }
}

pub fn structure(v: Option<&Value>, path: &str) -> Result<Structure> {
    let empty = Value::Object(Map::new());
    let m = obj(v.unwrap_or(&empty), path, STRUCTURE_KEYS)?;
    Ok(Structure {
        floors: whole(m, path, "floors", Some(2), 1, 4)? as u32,
        width: number(m, path, "width", Some(6.0), 3.0, 20.0)?,
        depth: number(m, path, "depth", Some(8.0), 3.0, 20.0)?,
        floor_height: number(m, path, "floor_height", Some(2.8), 2.4, 4.0)?,
        roof: choice(m, path, "roof", Some("gable"), ROOFS)?,
        roof_pitch: number(m, path, "roof_pitch", Some(40.0), 15.0, 60.0)?,
        overhang: number(m, path, "overhang", Some(0.4), 0.0, 1.0)?,
        jetty: number(m, path, "jetty", Some(0.1), 0.0, 0.6)?,
    })
}

pub fn parts(v: Option<&Value>, path: &str) -> Result<Parts> {
    let empty = Value::Object(Map::new());
    let m = obj(v.unwrap_or(&empty), path, PARTS_KEYS)?;
    Ok(Parts {
        windows: whole(m, path, "windows", Some(6), 0, 64)? as u32,
        door: boolean(m, path, "door", true)?,
        chimney: boolean(m, path, "chimney", true)?,
        balcony: boolean(m, path, "balcony", false)?,
        timber_frame: boolean(m, path, "timber_frame", false)?,
        stone_base: boolean(m, path, "stone_base", true)?,
    })
}

/// Building materials by role; roles not given get the style's defaults.
pub fn building_materials(v: Option<&Value>, path: &str) -> Result<BTreeMap<String, Mat>> {
    let roles: Vec<&str> = BUILDING_ROLES.iter().map(|r| r.0).collect();
    let empty = Value::Object(Map::new());
    let m = obj(v.unwrap_or(&empty), path, &roles)?;
    let mut out = BTreeMap::new();
    for (role, def) in BUILDING_ROLES {
        let mat = match field(m, role) {
            Some(x) => material(x, &format!("{path}.{role}"))?,
            None => material(&Value::String(def.to_string()), &format!("{path}.{role}"))?,
        };
        out.insert(role.to_string(), mat);
    }
    Ok(out)
}

pub fn constraints(v: Option<&Value>, path: &str) -> Result<Constraints> {
    let empty = Value::Object(Map::new());
    let m = obj(v.unwrap_or(&empty), path, CONSTRAINT_KEYS)?;
    let max = match field(m, "max_triangles") {
        None => None,
        Some(_) => Some(whole(m, path, "max_triangles", None, 1, crate::limits::TRIS_MAX)?),
    };
    Ok(Constraints {
        max_triangles: max,
        generate_uv: boolean(m, path, "generate_uv", true)?,
        generate_collision: boolean(m, path, "generate_collision", false)?,
        lod_levels: whole(m, path, "lod_levels", Some(1), 1, 4)? as u32,
    })
}

/// The building generator's own sections (also what `building{}` takes in a scene).
pub fn building_sections(m: &Map<String, Value>, path: &str) -> Result<(Structure, Parts, BTreeMap<String, Mat>)> {
    let p = |k: &str| if path.is_empty() { k.to_string() } else { format!("{path}.{k}") };
    Ok((
        structure(field(m, "structure"), &p("structure"))?,
        parts(field(m, "parts"), &p("parts"))?,
        building_materials(field(m, "materials"), &p("materials"))?,
    ))
}

/// Validate a whole IR document.
pub fn from_value(v: &Value) -> Result<Ir> {
    let m = obj(v, "$", TOP_KEYS)?;
    let version = match field(m, "schema_version") {
        None => return Err(missing("$", "schema_version", "1 (the IR version this file is written for)")),
        Some(x) => x.as_u64().ok_or_else(|| bad("$.schema_version", format!("must be a whole number, got {x}")))?,
    };
    if version != SCHEMA_VERSION {
        let why = if version > SCHEMA_VERSION { "newer than this forge reads" } else { "not a version" };
        return Err(bad("$.schema_version", format!("{version} is {why}; this forge reads schema_version {SCHEMA_VERSION}")));
    }
    let asset = match field(m, "asset") {
        None => return Err(missing("$", "asset", "the asset's name (letters, digits, _ and -)")),
        Some(Value::String(s)) if !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') => {
            s.clone()
        }
        Some(x) => return Err(bad("$.asset", format!("must be a name of 1..64 letters, digits, _ or -, got {x}"))),
    };
    let description = match field(m, "description") {
        None => None,
        Some(Value::String(s)) if s.len() <= 2000 => Some(s.clone()),
        Some(x) => return Err(bad("$.description", format!("must be text up to 2000 characters, got {}", kind(x)))),
    };
    let generator = choice(m, "$", "generator", None, GENERATORS)?;
    let (structure, parts, materials) = building_sections(m, "$")?;
    Ok(Ir {
        schema_version: version,
        asset,
        description,
        seed: whole(m, "$", "seed", Some(0), 0, u32::MAX as u64)?,
        style: choice(m, "$", "style", Some("stylized_low_poly"), STYLES)?,
        units: choice(m, "$", "units", Some("meters"), UNITS)?,
        generator,
        structure,
        parts,
        materials,
        constraints: constraints(field(m, "constraints"), "$.constraints")?,
    })
}

pub fn parse(src: &str, file: &str) -> Result<Ir> {
    let v = parse_json(src, file)?;
    from_value(&v).map_err(|e| coded(Code::Schema, format!("{file}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUIDE: &str = r#"{
      "schema_version": 1,
      "asset": "medieval_house",
      "seed": 42,
      "style": "stylized_low_poly",
      "units": "meters",
      "generator": "building",
      "structure": { "floors": 2, "width": 6, "depth": 8, "roof": "gable" },
      "parts": { "windows": 6, "chimney": true, "balcony": true, "timber_frame": true },
      "materials": { "walls": "aged_plaster", "roof": "red_tiles", "frame": "dark_wood" },
      "constraints": { "max_triangles": 5000, "generate_uv": true, "generate_collision": true, "lod_levels": 3 }
    }"#;

    fn err(src: &str) -> String {
        let e = parse(src, "t.json").unwrap_err();
        assert_eq!(crate::errors::code_of(&e).map(|c| c.as_str()), Some(if e.to_string().contains("line") { "E_SYNTAX" } else { "E_SCHEMA" }));
        e.to_string()
    }

    fn with(key_path: &[&str], val: &str) -> String {
        let mut v: Value = serde_json::from_str(GUIDE).unwrap();
        let mut cur = &mut v;
        for k in &key_path[..key_path.len() - 1] {
            cur = cur.get_mut(*k).unwrap();
        }
        cur.as_object_mut().unwrap().insert(key_path[key_path.len() - 1].to_string(), serde_json::from_str(val).unwrap());
        v.to_string()
    }

    #[test]
    fn the_guide_example_reads_and_normalizes() {
        let ir = parse(GUIDE, "t.json").unwrap();
        assert_eq!((ir.structure.floors, ir.structure.roof.as_str(), ir.parts.windows), (2, "gable", 6));
        assert_eq!(ir.materials["walls"].color, "#e6d8b8");
        assert_eq!(ir.materials["base"].preset.as_deref(), Some("stone")); // a default role
        assert_eq!(ir.constraints, Constraints { max_triangles: Some(5000), generate_uv: true, generate_collision: true, lod_levels: 3 });
        // the normalized form reads back to the same thing
        let again = from_value(&serde_json::to_value(&ir).unwrap()).unwrap();
        assert_eq!(serde_json::to_value(&again).unwrap(), serde_json::to_value(&ir).unwrap());
    }

    #[test]
    fn nothing_wrong_is_ignored() {
        let e = err(&with(&["structure", "flors"], "2"));
        assert!(e.contains("$.structure.flors: unknown field (did you mean 'floors'?)"), "{e}");
        let e = err(&with(&["structure", "floors"], "2.5"));
        assert!(e.contains("$.structure.floors: must be a whole number 1..4, got 2.5"), "{e}");
        let e = err(&with(&["structure", "floors"], "9"));
        assert!(e.contains("$.structure.floors: must be 1..4, got 9"), "{e}");
        let e = err(&with(&["structure", "width"], "\"6\""));
        assert!(e.contains("$.structure.width: must be a number 3..20, got a string"), "{e}");
        let e = err(&with(&["structure", "roof"], "\"gabel\""));
        assert!(e.contains("'gabel' is not supported (did you mean 'gable'?)"), "{e}");
        let e = err(&with(&["parts", "chimney"], "1"));
        assert!(e.contains("$.parts.chimney: must be true or false"), "{e}");
        let e = err(&with(&["materials", "walls"], "\"plaster\""));
        assert!(e.contains("$.materials.walls: unknown material 'plaster'") && e.contains("aged_plaster"), "{e}");
        let e = err(&with(&["materials", "door"], "\"oak\""));
        assert!(e.contains("$.materials.door: unknown field") && e.contains("walls, base, plinth"), "{e}");
        let e = err(&with(&["materials", "roof"], r##"{ "color": "#a3452" }"##));
        assert!(e.contains("$.materials.roof.color: must be '#rrggbb'"), "{e}");
        let e = err(&with(&["constraints", "lod_levels"], "9"));
        assert!(e.contains("$.constraints.lod_levels: must be 1..4"), "{e}");
        let e = err(&with(&["schema_version"], "2"));
        assert!(e.contains("2 is newer than this forge reads"), "{e}");
        let e = err(&with(&["generator"], "\"castle\""));
        assert!(e.contains("$.generator: 'castle' is not supported"), "{e}");
        let e = err(&with(&["asset"], "\"a/b\""));
        assert!(e.contains("$.asset: must be a name"), "{e}");
        let e = err(&GUIDE.replace("\"seed\": 42,", "\"seed\": 42, \"seed\": 43,"));
        assert!(e.contains("duplicate key 'seed'") && e.contains("line 4"), "{e}");
        let e = err(&GUIDE.replace("\"schema_version\": 1,", ""));
        assert!(e.contains("$.schema_version: missing"), "{e}");
        let e = err("{ \"schema_version\": 1, ");
        assert!(e.contains("t.json") && e.contains("line 1"), "{e}");
    }

    #[test]
    fn presets_take_overrides_and_plain_values() {
        let ir = parse(&with(&["materials", "roof"], r##"{ "preset": "red_tiles", "rough": 0.5 }"##), "t.json").unwrap();
        assert_eq!(ir.materials["roof"], Mat { preset: Some("red_tiles".into()), color: "#a3452f".into(), rough: 0.5, metal: 0.0 });
        let ir = parse(&with(&["materials", "roof"], r##"{ "color": "#336699" }"##), "t.json").unwrap();
        assert_eq!(ir.materials["roof"], Mat { preset: None, color: "#336699".into(), rough: 0.8, metal: 0.0 });
        let e = err(&with(&["materials", "roof"], r#"{ "rough": 0.5 }"#));
        assert!(e.contains("$.materials.roof.color: missing"), "{e}");
    }
}
