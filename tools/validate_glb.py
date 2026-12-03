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
    ncomp = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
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
            idx = read(p["indices"])
            if len(idx) % 3:
                errs.append(f"mesh {mi} prim {pi}: index count not a multiple of 3")
            if idx and max(idx) >= pa["count"]:
                errs.append(f"mesh {mi} prim {pi}: index out of range")
            if p.get("material", 0) >= len(doc.get("materials", [])):
                errs.append(f"mesh {mi} prim {pi}: bad material")
            tris += len(idx) // 3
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
    print(json.dumps({"file": path, "ok": not errs, "nodes": len(doc["nodes"]), "meshes": len(doc.get("meshes", [])),
                      "materials": len(doc.get("materials", [])), "tris": tris, "errors": errs[:20]}))
    return 0 if not errs else 1

if __name__ == "__main__":
    sys.exit(max(main(p) for p in sys.argv[1:]))
