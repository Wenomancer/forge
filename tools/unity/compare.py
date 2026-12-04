#!/usr/bin/env python3
"""Compares the Unity test's report (tools/unity/ForgePackTest.cs) with each pack's asset.json; run by
tools/unity_check.sh. Prints one line "FORGE_UNITY {json}" and exits 1 when any check failed.

usage: python3 -I tools/unity/compare.py <unity_report.json> <folder holding the packs>
"""
import json
import os
import sys


def check(name, u, a):
    if u.get("problem"):
        return [u["problem"]]
    p = []
    lods = a["lods"]
    if u["lod_group"] != len(lods):
        p.append("the LODGroup has %d levels, asset.json %d" % (u["lod_group"], len(lods)))
    clips = sorted(c["name"] for c in a.get("clips", []))
    for lv, ul in zip(lods, u["levels"]):
        if ul["tris"] != lv["tris"]:
            p.append("%s: %d triangles in Unity, %d in asset.json" % (lv["file"], ul["tris"], lv["tris"]))
        if ul["submeshes"] != lv["draw_calls"]:
            p.append("%s: %d submeshes in Unity, %d draw calls in asset.json" % (lv["file"], ul["submeshes"], lv["draw_calls"]))
        if ul["without_uv"]:
            p.append("%s: %d meshes without UVs" % (lv["file"], ul["without_uv"]))
        if sorted(ul["clips"]) != clips:
            p.append("%s: clips %s in Unity, %s in asset.json" % (lv["file"], sorted(ul["clips"]), clips))
    if any(abs(x - y) > 0.002 for x, y in zip(u["size"], a["size_m"])):
        p.append("size %s in Unity, %s in asset.json" % (u["size"], a["size_m"]))
    col = a.get("collision") or {}
    pieces = col.get("pieces", 0) if col.get("file") else 0
    c = u["colliders"]
    if c["count"] != pieces:
        p.append("%d colliders, %d pieces in asset.json" % (c["count"], pieces))
    if c["convex"] != c["count"] or c["cooked"] != c["count"]:
        p.append("of %d colliders %d convex, %d cooked" % (c["count"], c["convex"], c["cooked"]))
    if c["max_tris"] > 255:
        p.append("a collider has %d triangles (Unity's convex limit is 255)" % c["max_tris"])
    if c["ray_hits"] != c["count"]:
        p.append("a ray from above hit %d of %d colliders" % (c["ray_hits"], c["count"]))
    moving = sum(1 for x in col.get("list", []) if x.get("moves_with"))
    if c["moving"] != moving:
        p.append("%d colliders hang under moving nodes, asset.json says %d" % (c["moving"], moving))
    if clips and c["moved_with_clip"] != moving:
        p.append("clip '%s' moved %d of %d moving colliders" % (u["clip_sampled"], c["moved_with_clip"], moving))
    said = sorted((c["name"], c["loop"]) for c in a.get("clips", []))
    got = sorted((c["name"], c["loop"]) for c in u.get("prefab_clips", []))
    if got != said:
        p.append("the prefab plays clips %s (name, loop), asset.json says %s" % (got, said))
    if clips and u.get("starts_in") != "rest":
        p.append("the prefab starts in state %s, not the still 'rest'" % u.get("starts_in"))
    if clips and len(lods) > 1 and u["levels_follow"] is not True:
        p.append("the lower levels did not follow clip '%s' (%s m apart)" % (u["clip_sampled"], u.get("levels_apart_at_clip_end_m")))
    return p


def main():
    report = json.load(open(sys.argv[1]))
    out = {"unity": report["unity"], "graphics": report["graphics"], "packs": {}, "problems": []}
    for name, u in sorted(report["packs"].items()):
        a = json.load(open(os.path.join(sys.argv[2], name, "asset.json")))
        probs = check(name, u, a)
        out["packs"][name] = {
            "levels": [lv["tris"] for lv in u.get("levels", [])],
            "colliders": (u.get("colliders") or {}).get("count"),
            "clip": u.get("clip_sampled"),
            "image": u.get("image"),
            "problems": probs,
        }
        out["problems"] += ["%s: %s" % (name, x) for x in probs]
    print("FORGE_UNITY " + json.dumps(out))
    sys.exit(1 if out["problems"] else 0)


if __name__ == "__main__":
    main()
