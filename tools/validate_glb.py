#!/usr/bin/env python3
"""Independent structural check of a .glb written by forge (no third-party packages)."""
import json, struct, sys

def main(path):
    data = open(path, "rb").read()
    errs = []
    magic, ver, length = struct.unpack_from("<III", data, 0)
    if magic != 0x46546C67 or ver != 2 or length != len(data):
        errs.append(f"bad header magic={magic:x} ver={ver} len={length}/{len(data)}")
    jlen, jtype = struct.unpack_from("<II", data, 12)
    if jtype != 0x4E4F534A or jlen % 4:
        errs.append("bad JSON chunk")
    doc = json.loads(data[20:20 + jlen])
    off = 20 + jlen
    blen, btype = struct.unpack_from("<II", data, off)
    if btype != 0x004E4942:
        errs.append("bad BIN chunk")
    bin_ = data[off + 8: off + 8 + blen]
    if doc["buffers"][0]["byteLength"] > len(bin_):
        errs.append("buffer longer than BIN chunk")
    views = doc.get("bufferViews", [])
    for i, v in enumerate(views):
        if v["byteOffset"] + v["byteLength"] > len(bin_) or v["byteOffset"] % 4:
            errs.append(f"bufferView {i} out of range or misaligned")
    comp = {5126: ("f", 4), 5123: ("H", 2), 5125: ("I", 4)}
    ncomp = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
    def read(ai):
        a = doc["accessors"][ai]
        v = views[a["bufferView"]]
        fmt, size = comp[a["componentType"]]
        n = a["count"] * ncomp[a["type"]]
        if n * size > v["byteLength"]:
            errs.append(f"accessor {ai} larger than its view")
            return []
        return struct.unpack_from("<" + fmt * n, bin_, v["byteOffset"])
    tris = 0
    skinned_prims = []
    for mi, m in enumerate(doc.get("meshes", [])):
        for pi, p in enumerate(m["primitives"]):
            pa = doc["accessors"][p["attributes"]["POSITION"]]
            pos = read(p["attributes"]["POSITION"])
            xs, ys, zs = pos[0::3], pos[1::3], pos[2::3]
            mn, mx = [min(xs), min(ys), min(zs)], [max(xs), max(ys), max(zs)]
            if any(abs(a - b) > 1e-5 for a, b in zip(mn, pa["min"])) or any(abs(a - b) > 1e-5 for a, b in zip(mx, pa["max"])):
                errs.append(f"mesh {mi} prim {pi}: POSITION min/max wrong")
            nrm = read(p["attributes"]["NORMAL"])
            for k in range(0, len(nrm), 3):
                l = (nrm[k] ** 2 + nrm[k + 1] ** 2 + nrm[k + 2] ** 2) ** 0.5
                if abs(l - 1) > 1e-3:
                    errs.append(f"mesh {mi} prim {pi}: normal {k // 3} not unit ({l:.4f})")
                    break
            if "TEXCOORD_0" in p["attributes"] and doc["accessors"][p["attributes"]["TEXCOORD_0"]]["count"] != pa["count"]:
                errs.append(f"mesh {mi} prim {pi}: uv count mismatch")
            if "JOINTS_0" in p["attributes"] or "WEIGHTS_0" in p["attributes"]:
                ja, wa = p["attributes"].get("JOINTS_0"), p["attributes"].get("WEIGHTS_0")
                if ja is None or wa is None:
                    errs.append(f"mesh {mi} prim {pi}: JOINTS_0 and WEIGHTS_0 must come together")
                else:
                    if doc["accessors"][ja]["count"] != pa["count"] or doc["accessors"][wa]["count"] != pa["count"]:
                        errs.append(f"mesh {mi} prim {pi}: joints/weights count mismatch")
                    w = read(wa)
                    for k in range(0, len(w), 4):
                        if abs(sum(w[k:k + 4]) - 1.0) > 2e-3 or min(w[k:k + 4]) < 0:
                            errs.append(f"mesh {mi} prim {pi}: weights of vertex {k // 4} do not sum to 1")
                            break
                    skinned_prims.append((mi, max(read(ja)) if pa["count"] else 0))
            if "COLOR_0" in p["attributes"]:
                ca = doc["accessors"][p["attributes"]["COLOR_0"]]
                if ca["count"] != pa["count"] or ca["type"] not in ("VEC3", "VEC4"):
                    errs.append(f"mesh {mi} prim {pi}: COLOR_0 count/type mismatch")
                elif ca["componentType"] == 5126 and any(not (0.0 <= c <= 1.0) for c in read(p["attributes"]["COLOR_0"])):
                    errs.append(f"mesh {mi} prim {pi}: COLOR_0 outside 0..1")
            idx = read(p["indices"])
            if len(idx) % 3:
                errs.append(f"mesh {mi} prim {pi}: index count not a multiple of 3")
            if idx and max(idx) >= pa["count"]:
                errs.append(f"mesh {mi} prim {pi}: index out of range")
            if p.get("material", 0) >= len(doc.get("materials", [])):
                errs.append(f"mesh {mi} prim {pi}: bad material")
            tris += len(idx) // 3
    # animations: sampler inputs increasing with min/max, outputs match, targets valid, unit quaternions
    clips = []
    for ai, an in enumerate(doc.get("animations", [])):
        for si, sm in enumerate(an["samplers"]):
            ia = doc["accessors"][sm["input"]]
            if "min" not in ia or "max" not in ia:
                errs.append(f"animation {ai} sampler {si}: input accessor needs min/max")
            t = read(sm["input"])
            if any(b <= a for a, b in zip(t, t[1:])):
                errs.append(f"animation {ai} sampler {si}: times not strictly increasing")
            if t and (abs(t[0] - ia.get("min", [t[0]])[0]) > 1e-6 or abs(t[-1] - ia.get("max", [t[-1]])[0]) > 1e-6):
                errs.append(f"animation {ai} sampler {si}: input min/max wrong")
            oa = doc["accessors"][sm["output"]]
            if oa["count"] != ia["count"]:
                errs.append(f"animation {ai} sampler {si}: output count {oa['count']} != input count {ia['count']}")
            if "target" in views[ia["bufferView"]] or "target" in views[oa["bufferView"]]:
                errs.append(f"animation {ai} sampler {si}: animation bufferViews must not have a target")
            if sm.get("interpolation", "LINEAR") not in ("LINEAR", "STEP", "CUBICSPLINE"):
                errs.append(f"animation {ai} sampler {si}: bad interpolation")
        for ci, ch in enumerate(an["channels"]):
            tgt = ch["target"]
            if tgt.get("node", -1) >= len(doc["nodes"]):
                errs.append(f"animation {ai} channel {ci}: bad node")
            sm = an["samplers"][ch["sampler"]]
            oa = doc["accessors"][sm["output"]]
            want = {"rotation": "VEC4", "translation": "VEC3", "scale": "VEC3"}.get(tgt["path"])
            if want != oa["type"]:
                errs.append(f"animation {ai} channel {ci}: {tgt['path']} needs {want}, got {oa['type']}")
            if tgt["path"] == "rotation":
                q = read(sm["output"])
                for k in range(0, len(q), 4):
                    if abs(sum(c * c for c in q[k:k + 4]) - 1) > 1e-3:
                        errs.append(f"animation {ai} channel {ci}: quaternion {k // 4} not unit")
                        break
        tin = doc["accessors"][an["samplers"][0]["input"]] if an["samplers"] else {}
        clips.append({"name": an.get("name"), "channels": len(an["channels"]), "length": tin.get("max", [0])[0]})
    # node graph: every node reachable once from the scene root, no cycles
    seen = set()
    def walk(n):
        if n in seen:
            errs.append(f"node {n} reached twice (cycle or shared)")
            return
        seen.add(n)
        node = doc["nodes"][n]
        if "mesh" in node and node["mesh"] >= len(doc.get("meshes", [])):
            errs.append(f"node {n}: bad mesh index")
        if "rotation" in node:
            q = node["rotation"]
            if abs(sum(c * c for c in q) - 1) > 1e-4:
                errs.append(f"node {n}: rotation not normalised")
        for c in node.get("children", []):
            walk(c)
    for r in doc["scenes"][doc.get("scene", 0)]["nodes"]:
        walk(r)
    if len(seen) != len(doc["nodes"]):
        errs.append(f"{len(doc['nodes']) - len(seen)} nodes not reachable from the scene")
    # skins: joints exist, inverse bind matrices match, skinned meshes use them correctly
    skins = doc.get("skins", [])
    for si, sk in enumerate(skins):
        if any(j >= len(doc["nodes"]) for j in sk["joints"]):
            errs.append(f"skin {si}: joint index out of range")
        if "inverseBindMatrices" in sk:
            ia = doc["accessors"][sk["inverseBindMatrices"]]
            if ia["type"] != "MAT4" or ia["count"] != len(sk["joints"]):
                errs.append(f"skin {si}: inverseBindMatrices must be one MAT4 per joint")
            m = read(sk["inverseBindMatrices"])
            for k in range(0, len(m), 16):
                if abs(m[k + 15] - 1) > 1e-4 or any(abs(x) > 1e-4 for x in (m[k + 3], m[k + 7], m[k + 11])):
                    errs.append(f"skin {si}: inverse bind matrix {k // 16} is not affine")
                    break
    for ni, node in enumerate(doc["nodes"]):
        if "skin" in node:
            if node["skin"] >= len(skins) or "mesh" not in node:
                errs.append(f"node {ni}: skin without a mesh or bad skin index")
                continue
            nj = len(skins[node["skin"]]["joints"])
            for mi, top in skinned_prims:
                if mi == node["mesh"] and top >= nj:
                    errs.append(f"node {ni}: JOINTS_0 uses joint {top} but the skin has {nj}")
            for pi, p in enumerate(doc["meshes"][node["mesh"]]["primitives"]):
                if "JOINTS_0" not in p["attributes"]:
                    errs.append(f"node {ni}: skinned mesh primitive {pi} has no JOINTS_0/WEIGHTS_0")
    print(json.dumps({"file": path, "ok": not errs, "nodes": len(doc["nodes"]), "meshes": len(doc.get("meshes", [])),
                      "materials": len(doc.get("materials", [])), "tris": tris, "animations": clips, "skins": len(skins), "errors": errs[:20]}))
    return 0 if not errs else 1

if __name__ == "__main__":
    sys.exit(max(main(p) for p in sys.argv[1:]))
