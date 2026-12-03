#!/usr/bin/env python3
"""Replay a glb's animation on its own (no forge code): node TRS + LINEAR/slerp samplers, glTF skinning
(joint world x inverseBindMatrix, ignoring the skinned mesh node's transform). Prints, per sample time,
the lowest vertex y and the world position of nodes whose name starts with --nodes (default contact_).
Use it to confirm an exported file moves the way forge's own checks say.
usage: python3 -I tools/glb_pose.py out/x.glb [--clip walk] [--samples 24] [--nodes contact_]"""
import json, math, struct, sys


def load(path):
    data = open(path, "rb").read()
    jl = struct.unpack_from("<I", data, 12)[0]
    doc = json.loads(data[20:20 + jl])
    off = 20 + jl
    bl = struct.unpack_from("<I", data, off)[0]
    return doc, data[off + 8: off + 8 + bl]


def accessor(doc, bin_, ai):
    a = doc["accessors"][ai]
    v = doc["bufferViews"][a["bufferView"]]
    fmt = {5126: "f", 5123: "H", 5125: "I", 5121: "B"}[a["componentType"]]
    n = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[a["type"]]
    flat = struct.unpack_from("<" + fmt * (a["count"] * n), bin_, v["byteOffset"] + a.get("byteOffset", 0))
    return [flat[i * n:(i + 1) * n] for i in range(a["count"])] if n > 1 else list(flat)


def mat_mul(a, b):  # 4x4 row-major lists
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def trs(t, r, s):
    x, y, z, w = r
    m = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
         [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
         [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]
    return [[m[i][0] * s[0], m[i][1] * s[1], m[i][2] * s[2], t[i]] for i in range(3)] + [[0, 0, 0, 1]]


def col_major(m16):
    return [[m16[c * 4 + r] for c in range(4)] for r in range(4)]


def slerp(a, b, f):
    d = sum(x * y for x, y in zip(a, b))
    if d < 0:
        b, d = [-x for x in b], -d
    if d > 0.9995:
        q = [x + (y - x) * f for x, y in zip(a, b)]
    else:
        th = math.acos(d)
        sa, sb = math.sin((1 - f) * th) / math.sin(th), math.sin(f * th) / math.sin(th)
        q = [x * sa + y * sb for x, y in zip(a, b)]
    n = math.sqrt(sum(x * x for x in q))
    return [x / n for x in q]


def sample(times, vals, t, rot):
    if t <= times[0]:
        return list(vals[0])
    if t >= times[-1]:
        return list(vals[-1])
    for i in range(len(times) - 1):
        if times[i] <= t <= times[i + 1]:
            f = (t - times[i]) / max(times[i + 1] - times[i], 1e-9)
            return slerp(vals[i], vals[i + 1], f) if rot else [x + (y - x) * f for x, y in zip(vals[i], vals[i + 1])]


def main():
    args = sys.argv[1:]
    path = args[0]
    opt = {args[i]: args[i + 1] for i in range(1, len(args) - 1, 2)}
    doc, bin_ = load(path)
    anims = doc.get("animations", [])
    anim = next((a for a in anims if a["name"] == opt.get("--clip", a["name"])), None)
    nodes = doc["nodes"]
    parent = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            parent[c] = i
    tracks = {}
    length = 0.0
    if anim:
        for ch in anim["channels"]:
            sm = anim["samplers"][ch["sampler"]]
            ts = accessor(doc, bin_, sm["input"])
            length = max(length, ts[-1])
            tracks[(ch["target"]["node"], ch["target"]["path"])] = (ts, accessor(doc, bin_, sm["output"]))
    prims = []
    for ni, n in enumerate(nodes):
        if "mesh" not in n:
            continue
        for p in doc["meshes"][n["mesh"]]["primitives"]:
            at = p["attributes"]
            prims.append((ni, accessor(doc, bin_, at["POSITION"]),
                          accessor(doc, bin_, at["JOINTS_0"]) if "JOINTS_0" in at else None,
                          accessor(doc, bin_, at["WEIGHTS_0"]) if "WEIGHTS_0" in at else None))
    skins = doc.get("skins", [])
    ibms = [[col_major(m) for m in accessor(doc, bin_, s["inverseBindMatrices"])] for s in skins]
    prefix = opt.get("--nodes", "contact_")
    watch = [i for i, n in enumerate(nodes) if n.get("name", "").startswith(prefix)]
    k = int(opt.get("--samples", "24"))
    out = {"clip": anim["name"] if anim else None, "length": length, "extras": anim.get("extras") if anim else None, "samples": []}
    for si in range(k):
        t = length * si / k if k > 1 else 0.0
        local = []
        for i, n in enumerate(nodes):
            tr = list(n.get("translation", [0, 0, 0]))
            ro = list(n.get("rotation", [0, 0, 0, 1]))
            sc = list(n.get("scale", [1, 1, 1]))
            if (i, "translation") in tracks:
                tr = sample(*tracks[(i, "translation")], t, False)
            if (i, "rotation") in tracks:
                ro = sample(*tracks[(i, "rotation")], t, True)
            if (i, "scale") in tracks:
                sc = sample(*tracks[(i, "scale")], t, False)
            local.append(col_major(n["matrix"]) if "matrix" in n else trs(tr, ro, sc))
        world = {}

        def w(i):
            if i not in world:
                world[i] = local[i] if i not in parent else mat_mul(w(parent[i]), local[i])
            return world[i]

        low = (1e9, None)
        for ni, pos, jts, wts in prims:
            sk = nodes[ni].get("skin")
            if sk is None:
                m = w(ni)
                for p in pos:
                    y = sum(m[1][c] * p[c] for c in range(3)) + m[1][3]
                    if y < low[0]:
                        low = (y, nodes[ni].get("name"))
                continue
            jm = [mat_mul(w(j), ibms[sk][k2]) for k2, j in enumerate(skins[sk]["joints"])]
            for p, jj, ww in zip(pos, jts, wts):
                y = 0.0
                for j, wt in zip(jj, ww):
                    if wt > 0:
                        m = jm[j]
                        y += wt * (sum(m[1][c] * p[c] for c in range(3)) + m[1][3])
                if y < low[0]:
                    low = (y, nodes[ni].get("name"))
        pts = {nodes[i]["name"]: [round(w(i)[r][3], 4) for r in range(3)] for i in watch}
        out["samples"].append({"t": round(t, 4), "min_y": round(low[0], 4), "lowest": low[1], "nodes": pts})
    print(json.dumps(out))


if __name__ == "__main__":
    main()
