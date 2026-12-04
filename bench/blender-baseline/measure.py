#!/usr/bin/env python3
"""Blender baseline for the forge benchmark (guide section 7): the same prompts, built in Blender by a script.

usage: python3 -I bench/blender-baseline/measure.py [--blender PATH] [--forge target/release/forge] [--out bench/results]

For chair, barrel and stone_wall of bench/set-v1 it builds the Blender answer (<id>.py through run.py, headless
Blender under tools/guard.sh) and makes the forge answer (`forge build` for the LOD0 time, `forge pack` for the
game-ready folder). Both get the same measures: the Khronos validator, triangles against the budget, size against
the range, draw calls, UVs, levels, collision, time, peak memory, lines of code, and the technical check (forge:
its own report; Blender: checks() in common.py, forge's support rule and open edges). For the walls it measures
how much light passes through the body and where two copies meet (seethrough.py). It renders both in one studio
(shots.py: same renderer, light and camera rule) and writes, never over an earlier result:
  <out>/<date>-blender-baseline.json and .md   the numbers side by side
  <out>/<date>-blender-baseline-ab.png         a blind A/B sheet: 3/4 front and back, and the front (the wall:
                                               two copies side by side) of each answer, no names, no numbers
  <out>/<date>-blender-baseline-ab-key.json    which side is which: open it after choosing
Fix rounds come from fixes.json next to this file, written by hand when a fix was made; never estimated.
Heavy steps run one at a time.
"""
import argparse
import datetime
import json
import os
import platform
import random
import re
import struct
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
IDS = ("chair", "barrel", "stone_wall")
WALL = {"body": {"x": [-1.25, 1.25], "z": [0.03, 0.75]}, "repeat": {"x": [1.2, 1.8], "z": [0.03, 0.75], "tile": 3.0}}


def run(cmd, timeout):
    t = time.time()
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, cwd=ROOT)
    return p, time.time() - t


def peak(text):
    m = re.findall(r"GUARD_PEAK_MB=(\d+)", text)
    return int(m[-1]) if m else None


def khronos(files):
    """{file: {errors, warnings, draws, tris}} as the official validator counts them."""
    p, _ = run(["node", "tools/khronos/validate.mjs", *files], 300)
    out = {}
    for line in p.stdout.splitlines():
        m = re.match(r"(.+?): (\d+) errors, (\d+) warnings.*?(\d+) draws, \d+ verts, (\d+) tris", line)
        if m:
            out[m.group(1)] = {"errors": int(m.group(2)), "warnings": int(m.group(3)), "draws": int(m.group(4)), "tris": int(m.group(5))}
    return out


def has_uv(path):
    b = open(path, "rb").read()
    j = json.loads(b[20:20 + struct.unpack("<I", b[12:16])[0]])
    return all("TEXCOORD_0" in p["attributes"] for m in j.get("meshes", []) for p in m["primitives"])


def code_lines(path, comment):
    return sum(1 for line in open(path) if line.strip() and not line.strip().startswith(comment))


def within(v, lohi):
    return lohi[0] <= v <= lohi[1]


def free_name(out_dir, base):
    name, n = base, 1
    while os.path.exists(os.path.join(out_dir, name + ".json")):
        n += 1
        name = "%s-%d" % (base, n)
    return name


def blender(args, script, *rest, mb="3000", secs="600"):
    return run(["tools/guard.sh", mb, secs, args.blender, "-b", "--factory-startup", "--python", os.path.join(HERE, script), "--", *rest], int(secs) + 100)


def side(glb, kv, it, extra):
    k = kv.get(glb, {})
    size = extra.pop("size_m")
    return {"glb": os.path.basename(glb), "valid_export": bool(k) and k["errors"] == 0,
            "khronos_errors": k.get("errors"), "khronos_warnings": k.get("warnings"), "tris": k.get("tris"),
            "within_budget": k.get("tris") is not None and k["tris"] <= it["max_triangles"], "draws": k.get("draws"),
            "uv_all": has_uv(glb), "size_m": size, "scale_ok": all(within(size[i], it["size_m"][c]) for i, c in enumerate("whd")),
            **extra}


def sheet(rows, path, prompts):
    from PIL import Image, ImageDraw, ImageFont
    tile, pad, head, per = 300, 12, 34, 3
    try:
        big, small = ImageFont.load_default(size=26), ImageFont.load_default(size=17)
    except TypeError:
        big = small = ImageFont.load_default()
    w = pad * 2 + 2 * per * tile + (per - 1) * 2 * (pad // 2) + pad * 3
    img = Image.new("RGB", (w, 60 + len(rows) * (head + tile + pad)), (236, 236, 232))
    d = ImageDraw.Draw(img)
    d.text((pad, 14), "Same prompt, two answers: which would you put in a game? (A or B per row)", fill=(25, 25, 25), font=big)
    y = 60
    for rid, (a, b) in rows:
        d.text((pad, y + 6), "%s: %s" % (rid, prompts[rid]), fill=(40, 40, 40), font=small)
        y += head
        for k, (label, pics) in enumerate((("A", a), ("B", b))):
            x0 = pad + k * (per * tile + (per - 1) * (pad // 2) + pad * 3)
            for j, pic in enumerate(pics):
                im = Image.open(pic).convert("RGB").resize((tile, tile), Image.LANCZOS)
                img.paste(im, (x0 + j * (tile + pad // 2), y))
            d.text((x0 + 8, y + 6), label, fill=(20, 20, 20), font=big)
        y += tile + pad
    img.save(path)


def forge_check(a):
    q = a["quality"]
    held, total = (int(x) for x in re.match(r"(\d+)/(\d+)", q["relations"]).groups())
    short = [c for c in q.get("constraints", []) if c["name"] == "lod_levels" and not c["ok"]]
    return {"support": q["support"], "relations": q["relations"], "warnings_other_than_lod_levels": q["warnings"] - len(short),
            "pass": q["warnings"] - len(short) == 0 and q["support"].startswith("all ") and held == total}


def blender_check(c):
    n, up = c["parts"], c["reach_ground"]
    return {"support": ("all %d parts reach the ground" % n) if up == n else ("%d of %d parts in the air" % (n - up, n)),
            "open_edges": c["open_edges"], "floating": c["floating"], "pass": up == n and c["open_edges"] == 0}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--blender", default="/Applications/Blender.app/Contents/MacOS/Blender")
    ap.add_argument("--forge", default="target/release/forge")
    ap.add_argument("--set", default="bench/set-v1")
    ap.add_argument("--out", default="bench/results")
    args = ap.parse_args()
    spec = json.load(open(os.path.join(ROOT, args.set, "set.json")))
    items = {it["id"]: it for it in spec["items"] if it["id"] in IDS}
    fixes = json.load(open(os.path.join(HERE, "fixes.json"))).get("rounds", [])
    out_dir = os.path.join(ROOT, args.out)
    os.makedirs(out_dir, exist_ok=True)
    name = free_name(out_dir, datetime.datetime.now().strftime("%Y-%m-%d") + "-blender-baseline")
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    dirty = subprocess.run(["git", "status", "--porcelain", "src", "bench/blender-baseline", args.set], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    helper = code_lines(os.path.join(HERE, "common.py"), "#")
    results, version = [], None
    with tempfile.TemporaryDirectory(prefix="forge-blender-") as work:
        made = {}
        for rid in IDS:
            it = items[rid]
            bglb = os.path.join(work, "blender_%s.glb" % rid)
            p, secs = blender(args, "run.py", rid, bglb, secs="300")
            line = next((l for l in p.stdout.splitlines() if l.startswith("BASELINE ")), None)
            if p.returncode != 0 or not line or not os.path.exists(bglb):
                print("%s: Blender failed (exit %d)\n%s" % (rid, p.returncode, p.stdout[-2000:] + p.stderr[-2000:]), file=sys.stderr)
                sys.exit(1)
            stats = json.loads(line[len("BASELINE "):])
            version = stats["blender"]
            b = {"size_m": stats["size_m_xyz_gltf"], "objects": stats["objects"], "levels": 1, "collision": None,
                 "check": blender_check(stats["check"]), "build_seconds": round(secs, 2), "pack_seconds": None,
                 "peak_mb": peak(p.stderr), "code_lines": code_lines(os.path.join(HERE, rid + ".py"), "#"),
                 "fix_rounds": sum(1 for f in fixes if f["asset"] == rid)}
            src = os.path.join(ROOT, args.set, it["answer"])
            pb, bsecs = run(["tools/guard.sh", "3000", "300", args.forge, "build", src, "-o", os.path.join(work, "fb")], 400)
            pp, psecs = run(["tools/guard.sh", "3000", "300", args.forge, "pack", src, "-o", os.path.join(work, "fp")], 400)
            if pb.returncode != 0 or pp.returncode != 0:
                print("%s: forge failed\n%s" % (rid, pb.stderr[-1500:] + pp.stderr[-1500:]), file=sys.stderr)
                sys.exit(1)
            pack = json.loads(pp.stdout)["pack"]
            a = json.load(open(os.path.join(pack, "asset.json")))
            fglb = os.path.join(pack, a["lods"][0]["file"])
            col = a.get("collision")
            f = {"size_m": a["size_m"], "levels": len(a["lods"]), "collision": col["pieces"] if col and col.get("file") else None,
                 "check": forge_check(a), "build_seconds": round(bsecs, 2), "pack_seconds": round(psecs, 2),
                 "peak_mb": max(peak(pb.stderr) or 0, peak(pp.stderr) or 0), "code_lines": code_lines(src, "--"), "fix_rounds": None}
            made[rid] = (fglb, bglb, f, b)
        kv = khronos([g for fglb, bglb, _, _ in made.values() for g in (fglb, bglb)])
        # the walls: light through the body, and where two copies meet
        sj = [{"name": "%s %s" % (who, part), "glb": g, **spec_} for who, g in (("forge", made["stone_wall"][0]), ("blender", made["stone_wall"][1]))
              for part, spec_ in WALL.items()]
        jf = os.path.join(work, "see.json")
        json.dump(sj, open(jf, "w"))
        p, _ = blender(args, "seethrough.py", jf)
        line = next((l for l in p.stdout.splitlines() if l.startswith("SEETHROUGH ")), None)
        if p.returncode != 0 or not line:
            print("see-through failed\n" + p.stdout[-2000:] + p.stderr[-2000:], file=sys.stderr)
            sys.exit(1)
        see = json.loads(line[len("SEETHROUGH "):])
        for who, k in (("forge", 2), ("blender", 3)):
            made["stone_wall"][k]["see_through_pct"] = {part: round(100 * see["%s %s" % (who, part)]["share"], 2) for part in WALL}
        for rid in IDS:
            fglb, bglb, f, b = made[rid]
            results.append({"id": rid, "prompt": items[rid]["prompt"], "max_triangles": items[rid]["max_triangles"],
                            "size_range_m": items[rid]["size_m"], "forge": side(fglb, kv, items[rid], f), "blender": side(bglb, kv, items[rid], b)})
        # one studio for both: 3/4 front and back, and the front (the wall: two copies)
        views = ("iso", "iso_back", "front")
        jobs = [{"glb": g, "png": os.path.join(work, "%s_%s_%s.png" % (who, rid, v)), "view": v, "px": 600,
                 **({"tile": 3.0} if rid == "stone_wall" and v == "front" else {})}
                for rid in IDS for who, g in (("forge", made[rid][0]), ("blender", made[rid][1])) for v in views]
        jf = os.path.join(work, "jobs.json")
        json.dump(jobs, open(jf, "w"))
        p, _ = blender(args, "shots.py", jf, mb="4000", secs="900")
        if p.returncode != 0 or any(not os.path.exists(j["png"]) for j in jobs):
            print("renders failed\n" + p.stdout[-2000:] + p.stderr[-2000:], file=sys.stderr)
            sys.exit(1)
        rng = random.SystemRandom()
        key, rows = {}, []
        for rid in IDS:
            pics = {who: [os.path.join(work, "%s_%s_%s.png" % (who, rid, v)) for v in views] for who in ("forge", "blender")}
            a_is = rng.choice(("forge", "blender"))
            b_is = "blender" if a_is == "forge" else "forge"
            key[rid] = {"A": a_is, "B": b_is}
            rows.append((rid, (pics[a_is], pics[b_is])))
        sheet(rows, os.path.join(out_dir, name + "-ab.png"), {rid: items[rid]["prompt"] for rid in IDS})
    json.dump({"sheet": name + "-ab.png", "key": key, "note": "a random choice per row (SystemRandom), stored only here"},
              open(os.path.join(out_dir, name + "-ab-key.json"), "w"), indent=1)
    report = {
        "set": spec["set"], "run": datetime.datetime.now().isoformat(timespec="minutes"),
        "forge_commit": commit + ("+changes" if dirty else ""), "blender": version, "machine": "%s %s" % (platform.system(), platform.machine()),
        "how": ("Same prompts, same author: Claude Code wrote both answers by hand from the prompt (forge: the bench answer in Luau; "
                "Blender: a bpy script per asset plus shared helpers). Blender ran headless with bpy, the Python API Blender MCP drives; "
                "the owner's Blender was closed and nothing was opened in it. The material colours are the same on both sides. "
                "The Blender answers went through one critic round (a fresh agent saw five renders of each) and the same support, "
                "open-edge and see-through measures as forge; the forge answers were made earlier with forge's own look/check loop "
                "and got no critic round here."),
        "blender_helper_lines": helper,
        "fix_rounds": fixes,
        "not_measured": {
            "forge_fix_rounds": "the forge answers were made over earlier sessions and their fixes were not counted",
            "human_preference": "the blind A/B sheet waits for people; the owner has seen forge's versions before, so for them it is not fully blind",
            "blender_lods_and_collision": "the baseline makes LOD0 only: Blender can make levels (Decimate) and hulls, with more code that was not written",
            "authoring_time": "how long writing each answer took was not timed on either side",
        },
        "items": results,
    }
    json.dump(report, open(os.path.join(out_dir, name + ".json"), "w"), indent=1, ensure_ascii=False)
    yes = {True: "yes", False: "NO", None: "-"}
    md = ["# Blender baseline vs forge, %s (%s: chair, barrel, stone wall)" % (name[:10], spec["set"]), "",
          report["how"], "",
          "Blender %s; forge %s. Times are wall-clock on this Mac (%s) and include starting the program; "
          "forge's build is LOD0 only, its pack adds the lower levels, collision, pictures and metadata." % (version, report["forge_commit"], report["machine"]), "",
          "| asset | tool | valid glb | check | LOD0 tris / budget | size (m) | scale | draw calls | UV | levels | collision | build s | pack s | peak MB | code lines | fix rounds |",
          "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for r in results:
        for who in ("forge", "blender"):
            s = r[who]
            md.append("| %s | %s | %s | %s | %s / %d %s | %s | %s | %s | %s | %s | %s | %s | %s | %s | %s | %s |" % (
                r["id"], who, yes[s["valid_export"]], yes[s["check"]["pass"]], s["tris"], r["max_triangles"], yes[s["within_budget"]],
                " x ".join("%g" % v for v in s["size_m"]), yes[s["scale_ok"]], s["draws"], yes[s["uv_all"]], s["levels"],
                ("%d piece%s" % (s["collision"], "" if s["collision"] == 1 else "s")) if s["collision"] else "none",
                s["build_seconds"], s["pack_seconds"] if s["pack_seconds"] is not None else "-", s["peak_mb"], s["code_lines"],
                s["fix_rounds"] if s["fix_rounds"] is not None else "not counted"))
    w = next(r for r in results if r["id"] == "stone_wall")
    md += ["", "Check: forge's own report (every part reaches the ground, relations hold, no warning but lod_levels); "
           "Blender: the same support rule (parts closer than 3 mm touch; every part connects to the ground) and no open edges.",
           "",
           "Stone wall, light straight through it front to back on a 4 mm grid: forge %.2f %% of the body (x -1.25..1.25 m, "
           "height 0.03..0.75 m), %.2f %% where two copies 3 m apart meet (x 1.2..1.8 m); Blender %.2f %% and %.2f %%." % (
               w["forge"]["see_through_pct"]["body"], w["forge"]["see_through_pct"]["repeat"],
               w["blender"]["see_through_pct"]["body"], w["blender"]["see_through_pct"]["repeat"]),
           "",
           "Code lines leave out blank lines and comments. The Blender answers also use %d lines of shared helpers "
           "(bevelled boxes, a lathe, box UVs, materials, the check) written once in common.py; forge has these built in. "
           "Blender writes one draw call per object because the scripts do not join parts by material; forge's pack does." % helper, ""]
    if fixes:
        md += ["Fix rounds on the Blender answers after their first export:", ""]
        md += ["- %s, round %d: %s. Found by: %s. Change: %s.%s" % (f["asset"], f["round"], f["problem"], f["found_by"], f["change"],
                                                                     (" Left alone: %s." % f["not_done"]) if f.get("not_done") else "") for f in fixes]
        md.append("")
    md += ["Blind A/B sheet: `%s-ab.png` (LOD0 renders, same studio; the wall's third picture is two copies side by side). "
           "The key is in `%s-ab-key.json`: open it after choosing." % (name, name), "",
           "Not measured: " + "; ".join("%s: %s" % kv for kv in report["not_measured"].items()) + "."]
    open(os.path.join(out_dir, name + ".md"), "w").write("\n".join(md) + "\n")
    print(json.dumps({"report": os.path.join(args.out, name + ".md"), "sheet": os.path.join(args.out, name + "-ab.png")}))


if __name__ == "__main__":
    main()
