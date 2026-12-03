//! Binary glTF 2.0 (.glb) writer: node hierarchy with TRS, one mesh per part,
//! one primitive per material, PBR metallic-roughness materials.

use crate::build::{Built, ChanPath, ExNode};
use anyhow::Result;
use serde_json::{Value, json};
use std::path::Path;

struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Bin {
    fn view(&mut self, bytes: &[u8], target: u32) -> usize {
        while self.data.len() % 4 != 0 {
            self.data.push(0);
        }
        let off = self.data.len();
        self.data.extend_from_slice(bytes);
        self.views.push(json!({"buffer": 0, "byteOffset": off, "byteLength": bytes.len(), "target": target}));
        self.views.len() - 1
    }

    /// Buffer view for non-vertex data (animation): no `target`.
    fn plain_view(&mut self, bytes: &[u8]) -> usize {
        let v = self.view(bytes, 0);
        if let Some(o) = self.views[v].as_object_mut() {
            o.remove("target");
        }
        v
    }

    fn accessor(&mut self, view: usize, comp: u32, count: usize, ty: &str, minmax: Option<([f32; 3], [f32; 3])>) -> usize {
        let mut a = json!({"bufferView": view, "componentType": comp, "count": count, "type": ty});
        if let Some((mn, mx)) = minmax {
            a["min"] = json!(mn);
            a["max"] = json!(mx);
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }
}

fn f32_bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

pub fn write_glb(b: &Built, path: &Path) -> Result<()> {
    let mut bin = Bin { data: Vec::new(), views: Vec::new(), accessors: Vec::new() };
    let mut meshes: Vec<Value> = Vec::new();
    let mut part_mesh: Vec<Option<usize>> = vec![None; b.parts.len()];
    for (pi, p) in b.parts.iter().enumerate() {
        let mut prims = Vec::new();
        for s in &p.subs {
            let m = &s.mesh;
            if m.idx.is_empty() {
                continue;
            }
            let (lo, hi) = m.bounds().unwrap();
            let pos: Vec<f32> = m.pos.iter().flat_map(|v| v.to_array()).collect();
            let nrm: Vec<f32> = m.nrm.iter().flat_map(|v| v.normalize_or(glam::Vec3::Y).to_array()).collect();
            let vp = bin.view(&f32_bytes(&pos), 34962);
            let ap = bin.accessor(vp, 5126, m.pos.len(), "VEC3", Some((lo.to_array(), hi.to_array())));
            let vn = bin.view(&f32_bytes(&nrm), 34962);
            let an = bin.accessor(vn, 5126, m.nrm.len(), "VEC3", None);
            let mut attrs = json!({"POSITION": ap, "NORMAL": an});
            if m.has_uv() {
                let uv: Vec<f32> = m.uv.iter().flat_map(|v| v.to_array()).collect();
                let vu = bin.view(&f32_bytes(&uv), 34962);
                attrs["TEXCOORD_0"] = json!(bin.accessor(vu, 5126, m.uv.len(), "VEC2", None));
            }
            if m.has_col() {
                let col: Vec<f32> = m.col.iter().flat_map(|v| v.clamp(glam::Vec3::ZERO, glam::Vec3::ONE).to_array()).collect();
                let vc = bin.view(&f32_bytes(&col), 34962);
                attrs["COLOR_0"] = json!(bin.accessor(vc, 5126, m.col.len(), "VEC3", None));
            }
            let ai = if m.pos.len() < 65536 {
                let ib: Vec<u8> = m.idx.iter().flat_map(|&i| (i as u16).to_le_bytes()).collect();
                let vi = bin.view(&ib, 34963);
                bin.accessor(vi, 5123, m.idx.len(), "SCALAR", None)
            } else {
                let ib: Vec<u8> = m.idx.iter().flat_map(|&i| i.to_le_bytes()).collect();
                let vi = bin.view(&ib, 34963);
                bin.accessor(vi, 5125, m.idx.len(), "SCALAR", None)
            };
            if p.skin.is_some() {
                let jb: Vec<u8> = s.joints.iter().flat_map(|j| j.iter().flat_map(|x| x.to_le_bytes())).collect();
                let vj = bin.view(&jb, 34962);
                attrs["JOINTS_0"] = json!(bin.accessor(vj, 5123, s.joints.len(), "VEC4", None));
                let wf: Vec<f32> = s.weights.iter().flat_map(|w| *w).collect();
                let vw = bin.view(&f32_bytes(&wf), 34962);
                attrs["WEIGHTS_0"] = json!(bin.accessor(vw, 5126, s.weights.len(), "VEC4", None));
            }
            prims.push(json!({"attributes": attrs, "indices": ai, "material": s.mat, "mode": 4}));
        }
        if !prims.is_empty() {
            meshes.push(json!({"name": p.name, "primitives": prims}));
            part_mesh[pi] = Some(meshes.len() - 1);
        }
    }

    // skins: joints are the bone nodes (ExNode id = glTF node index)
    let mut skins: Vec<Value> = Vec::new();
    let mut part_skin: Vec<Option<usize>> = vec![None; b.parts.len()];
    for (pi, p) in b.parts.iter().enumerate() {
        if let (Some(sk), Some(_)) = (&p.skin, part_mesh[pi]) {
            let m: Vec<f32> = sk.ibm.iter().flat_map(|m| m.to_cols_array()).collect();
            let v = bin.plain_view(&f32_bytes(&m));
            let a = bin.accessor(v, 5126, sk.ibm.len(), "MAT4", None);
            skins.push(json!({"name": p.name, "joints": sk.joints, "inverseBindMatrices": a, "skeleton": sk.root}));
            part_skin[pi] = Some(skins.len() - 1);
        }
    }

    // A skinned mesh node goes to the scene root with no transform of its own (glTF ignores the
    // transforms above it; its placement is already in the inverse bind matrices), so viewers that
    // follow the spec and those that don't agree. Skinned nodes with children stay where they are.
    let mut nodes: Vec<Value> = Vec::new();
    let mut scene_roots: Vec<usize> = Vec::new();
    fn add_node(
        n: &ExNode,
        nodes: &mut Vec<Value>,
        roots: &mut Vec<usize>,
        part_mesh: &[Option<usize>],
        part_skin: &[Option<usize>],
    ) -> usize {
        let idx = nodes.len();
        debug_assert_eq!(idx, n.id, "glTF node order must match ExNode ids");
        nodes.push(Value::Null);
        let mut v = json!({"name": n.name});
        let skinned_leaf = n.children.is_empty() && matches!(n.part.map(|p| part_skin[p]), Some(Some(_)));
        if skinned_leaf {
            v["skin"] = json!(part_skin[n.part.unwrap()].unwrap());
            v["mesh"] = json!(part_mesh[n.part.unwrap()].unwrap());
            nodes[idx] = v;
            roots.push(idx);
            return usize::MAX;
        }
        if n.t.length_squared() > 0.0 {
            v["translation"] = json!(n.t.to_array());
        }
        if n.r.angle_between(glam::Quat::IDENTITY) > 1e-6 {
            v["rotation"] = json!(n.r.normalize().to_array());
        }
        if (n.s - glam::Vec3::ONE).length_squared() > 0.0 {
            v["scale"] = json!(n.s.to_array());
        }
        if let Some(Some(m)) = n.part.map(|p| part_mesh[p]) {
            v["mesh"] = json!(m);
        }
        if let Some(Some(sk)) = n.part.map(|p| part_skin[p]) {
            v["skin"] = json!(sk);
        }
        let kids: Vec<usize> = n
            .children
            .iter()
            .map(|c| add_node(c, nodes, roots, part_mesh, part_skin))
            .filter(|&k| k != usize::MAX)
            .collect();
        if !kids.is_empty() {
            v["children"] = json!(kids);
        }
        nodes[idx] = v;
        idx
    }
    let root = add_node(&b.root, &mut nodes, &mut scene_roots, &part_mesh, &part_skin);
    if root != usize::MAX {
        scene_roots.insert(0, root);
    }

    let mut animations: Vec<Value> = Vec::new();
    for c in &b.clips {
        let tb = f32_bytes(&c.times);
        let tv = bin.plain_view(&tb);
        let t0 = c.times.first().copied().unwrap_or(0.0);
        let t1 = c.times.last().copied().unwrap_or(0.0);
        let mut ta = json!({"bufferView": tv, "componentType": 5126, "count": c.times.len(), "type": "SCALAR"});
        ta["min"] = json!([t0]);
        ta["max"] = json!([t1]);
        bin.accessors.push(ta);
        let tacc = bin.accessors.len() - 1;
        let mut samplers = Vec::new();
        let mut channels = Vec::new();
        for ch in &c.channels {
            let (data, ty, path): (Vec<f32>, &str, &str) = match ch.path {
                ChanPath::Rot => (ch.quats.iter().flat_map(|q| q.normalize().to_array()).collect(), "VEC4", "rotation"),
                ChanPath::Pos => (ch.vecs.iter().flat_map(|v| v.to_array()).collect(), "VEC3", "translation"),
                ChanPath::Scale => (ch.vecs.iter().flat_map(|v| v.to_array()).collect(), "VEC3", "scale"),
            };
            let ov = bin.plain_view(&f32_bytes(&data));
            let oa = bin.accessor(ov, 5126, c.times.len(), ty, None);
            samplers.push(json!({"input": tacc, "output": oa, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": ch.node, "path": path}}));
        }
        let mut a = json!({"name": c.name, "samplers": samplers, "channels": channels, "extras": {"loop": c.looping}});
        if c.speed.length() > 0.0 {
            // ground speed of an in-place locomotion cycle (m/s, model space): move the object at this speed
            a["extras"]["speed"] = json!(c.speed.to_array());
        }
        animations.push(a);
    }

    // keep only the materials a primitive uses (sculpt parts can fold several into vertex colours)
    let mut mat_map: Vec<Option<usize>> = vec![None; b.mats.len()];
    let mut used_mats: Vec<usize> = Vec::new();
    for mesh in meshes.iter_mut() {
        for prim in mesh["primitives"].as_array_mut().into_iter().flatten() {
            if let Some(mi) = prim["material"].as_u64().map(|m| m as usize).filter(|&m| m < b.mats.len()) {
                let ni = *mat_map[mi].get_or_insert_with(|| {
                    used_mats.push(mi);
                    used_mats.len() - 1
                });
                prim["material"] = json!(ni);
            }
        }
    }
    let mut uses_strength = false;
    // textures used by the exported materials: PNG in the binary chunk, one sampler for all
    let mut tex_map: Vec<Option<usize>> = vec![None; b.textures.len()];
    let mut images: Vec<Value> = Vec::new();
    let mut textures: Vec<Value> = Vec::new();
    for &mi in &used_mats {
        if let Some(t) = b.mats[mi].tex
            && tex_map[t].is_none()
        {
            let tx = &b.textures[t];
            let mut png = Vec::new();
            image::RgbaImage::from_raw(tx.w, tx.h, tx.rgba.clone())
                .ok_or_else(|| anyhow::anyhow!("texture '{}' has the wrong size", tx.name))?
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)?;
            let v = bin.plain_view(&png);
            images.push(json!({"name": tx.name, "bufferView": v, "mimeType": "image/png"}));
            textures.push(json!({"sampler": 0, "source": images.len() - 1}));
            tex_map[t] = Some(textures.len() - 1);
        }
    }
    let materials: Vec<Value> = used_mats
        .iter()
        .map(|&mi| &b.mats[mi])
        .map(|m| {
            let mut v = json!({
                "name": m.name,
                "pbrMetallicRoughness": {
                    "baseColorFactor": [m.color.x, m.color.y, m.color.z, 1.0],
                    "metallicFactor": m.metal,
                    "roughnessFactor": m.rough
                }
            });
            if let Some(t) = m.tex.and_then(|t| tex_map[t]) {
                v["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": t});
            }
            if let Some(c) = m.cut {
                v["alphaMode"] = json!("MASK");
                v["alphaCutoff"] = json!(c);
            }
            if m.double {
                v["doubleSided"] = json!(true);
            }
            if m.emit.max_element() > 0.0 {
                v["emissiveFactor"] = json!(m.emit.min(glam::Vec3::ONE).to_array());
                if (m.glow - 1.0).abs() > 1e-4 {
                    v["extensions"] = json!({"KHR_materials_emissive_strength": {"emissiveStrength": m.glow}});
                    uses_strength = true;
                }
            }
            v
        })
        .collect();

    while bin.data.len() % 4 != 0 {
        bin.data.push(0);
    }
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": concat!("forge ", env!("CARGO_PKG_VERSION"))},
        "scene": 0,
        "scenes": [{"name": b.name, "nodes": scene_roots}],
        "nodes": nodes,
        "buffers": [{"byteLength": bin.data.len()}],
        "bufferViews": bin.views,
        "accessors": bin.accessors,
    });
    if !materials.is_empty() {
        doc["materials"] = json!(materials);
    }
    if !textures.is_empty() {
        doc["images"] = json!(images);
        doc["textures"] = json!(textures);
        // linear filtering with trilinear mips, clamped (cards must not wrap their root onto the tip)
        doc["samplers"] = json!([{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}]);
    }
    if !meshes.is_empty() {
        doc["meshes"] = json!(meshes);
    }
    if !animations.is_empty() {
        doc["animations"] = json!(animations);
    }
    if !skins.is_empty() {
        doc["skins"] = json!(skins);
    }
    if uses_strength {
        doc["extensionsUsed"] = json!(["KHR_materials_emissive_strength"]);
    }
    let mut js = serde_json::to_vec(&doc)?;
    while js.len() % 4 != 0 {
        js.push(b' ');
    }
    let total = 12 + 8 + js.len() + 8 + bin.data.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&0x4654_6C67u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&js);
    out.extend_from_slice(&(bin.data.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend_from_slice(&bin.data);
    std::fs::write(path, out)?;
    Ok(())
}
