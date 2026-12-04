#!/usr/bin/env python3
"""Run a fixed benchmark set (guide section 7) through `forge pack` and measure it.

usage: python3 -I tools/bench.py [bench/set-v1] [--out bench/results] [--only id,id] [--tag name] [--forge target/release/forge]

For every item of <set>/set.json it packs the answer under tools/guard.sh (one process at a time, 3 GB cap),
validates every glb with the Khronos validator and records: valid export, technical check, triangle budget,
scale, LOD targets, levels made against levels asked, covered faces left out, parts drawn as cards, collision,
time, peak memory and the LOD0 hash (to see what a change touched). It writes <out>/<date>-<set>[-<tag>].json
and .md, and a contact sheet .png of the thumbnails when Pillow is installed; an earlier result of the same name
is never overwritten (the new one gets -2, -3, ...).
The technical check is support, relations, UV and every warning except the lod_levels one: a pack that makes
fewer levels than asked says so in its own column, with the reason.
What it cannot measure is listed as not measured; it never fills in a number.
"""
import argparse
import datetime
import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def run(cmd, timeout):
    t = time.time()
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, cwd=ROOT)
    return p, time.time() - t


def guard_peak(stderr):
    m = re.findall(r"GUARD_PEAK_MB=(\d+)", stderr)
    return int(m[-1]) if m else None


def khronos(files):
    """{file name: (errors, warnings)} from the official validator."""
    p, _ = run(["node", "tools/khronos/validate.mjs", *files], 300)
    out = {}
    for line in p.stdout.splitlines():
        m = re.match(r"(.+?): (\d+) errors, (\d+) warnings", line)
        if m:
            out[os.path.basename(m.group(1))] = (int(m.group(2)), int(m.group(3)))
    return out


def within(v, lohi):
    return lohi[0] <= v <= lohi[1]


def bench_item(it, set_dir, work, forge):
    src = os.path.join(set_dir, it["answer"])
    r = {"id": it["id"], "answer": it["answer"], "seed": it["seed"], "max_triangles": it["max_triangles"]}
    p, secs = run(["tools/guard.sh", "3000", "300", forge, "pack", src, "-o", work], 400)
    r["seconds"] = round(secs, 2)
    r["peak_mb"] = guard_peak(p.stderr)
    if p.returncode != 0:
        errs = [line for line in p.stderr.splitlines() if line.startswith("error[")]
        r["exported"] = False
        r["error"] = errs[0] if errs else "exit code %d" % p.returncode
        return r, None
    pack = json.loads(p.stdout)["pack"]
    a = json.load(open(os.path.join(pack, "asset.json")))
    glbs = sorted(f for f in os.listdir(pack) if f.endswith(".glb"))
    kv = khronos([os.path.join(pack, f) for f in glbs])
    r["exported"] = True
    r["khronos"] = {"files": len(glbs), "checked": len(kv), "errors": sum(e for e, _ in kv.values()),
                    "warnings": sum(w for _, w in kv.values())}
    r["valid_export"] = len(kv) == len(glbs) and r["khronos"]["errors"] == 0
    q = a["quality"]
    held, total = (int(x) for x in re.match(r"(\d+)/(\d+)", q["relations"]).groups())
    short = [c["detail"] for c in q.get("constraints", []) if c["name"] == "lod_levels" and not c["ok"]]
    r["check"] = {"warnings": q["warnings"], "support": q["support"], "relations": q["relations"], "uv": q["uv"],
                  "levels_short": short[0] if short else None}
    r["check_pass"] = q["warnings"] - len(short) == 0 and q["support"].startswith("all ") and held == total
    lods = a["lods"]
    r["levels"] = {"made": len(lods), "asked": a.get("levels_asked")}
    r["covered_faces_left_out"] = [lv.get("covered_faces_left_out") for lv in lods]
    r["tris"] = [lv["tris"] for lv in lods]
    r["draw_calls"] = lods[0]["draw_calls"]
    r["within_budget"] = lods[0]["tris"] <= it["max_triangles"]
    low = lods[1:]
    r["lods_met"] = all(lv["met"] for lv in low) if low else None
    r["silhouette"] = [lv.get("silhouette") for lv in low]
    r["parts_as_cards"] = [lv.get("parts_as_cards") for lv in low]
    r["size_m"] = a["size_m"]
    r["scale_ok"] = all(within(a["size_m"][i], it["size_m"][k]) for i, k in enumerate("whd"))
    col = a.get("collision")
    r["collision"] = {"pieces": col["pieces"], "tris": col["tris"]} if col and col.get("file") else None
    r["clips"] = [c["name"] for c in a.get("clips", [])]
    lod0 = os.path.join(pack, lods[0]["file"])
    r["lod0_sha256"] = hashlib.sha256(open(lod0, "rb").read()).hexdigest()[:16]
    r["notes"] = a.get("notes", [])
    return r, os.path.join(pack, a["thumbnail"])


def rate(items, key):
    vals = [it.get(key) for it in items if it.get(key) is not None]
    return "%d/%d" % (sum(1 for v in vals if v), len(items))


def mark(v):
    return {True: "yes", False: "NO", None: "-"}[v]


def sheet(results, thumbs, path):
    try:
        from PIL import Image, ImageDraw, ImageFont
    except ImportError:
        return False
    cols, tile, pad, text_h = 4, 300, 12, 58
    rows = (len(results) + cols - 1) // cols
    img = Image.new("RGB", (cols * (tile + pad) + pad, rows * (tile + text_h + pad) + pad + 40), (236, 236, 232))
    d = ImageDraw.Draw(img)
    try:
        big, small = ImageFont.load_default(size=22), ImageFont.load_default(size=16)
    except TypeError:
        big = small = ImageFont.load_default()
    d.text((pad, 10), "forge benchmark: %s" % os.path.basename(path).rsplit(".", 1)[0], fill=(30, 30, 30), font=big)
    for n, r in enumerate(results):
        x = pad + (n % cols) * (tile + pad)
        y = 44 + (n // cols) * (tile + text_h + pad)
        d.rectangle([x, y, x + tile, y + tile], fill=(214, 216, 220))
        if thumbs.get(r["id"]):
            t = Image.open(thumbs[r["id"]]).convert("RGBA").resize((tile, tile), Image.LANCZOS)
            img.paste(t, (x, y), t)
        ok = r.get("valid_export") and r.get("check_pass") and r.get("within_budget") and r.get("scale_ok")
        d.text((x, y + tile + 6), r["id"], fill=(20, 20, 20), font=big)
        line = ("%d tris / %d, %d of %s levels" % (r["tris"][0], r["max_triangles"], r["levels"]["made"], r["levels"]["asked"])) if r.get("tris") else r.get("error", "failed")[:40]
        miss = r.get("lods_met") is False
        status = ("   ok, LOD1 over" if miss else "   ok") if ok else "   CHECK"
        d.text((x, y + tile + 32), line + status, fill=(40, 90, 40) if ok and not miss else (170, 95, 20) if ok else (160, 40, 30), font=small)
    img.save(path)
    return True


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("set", nargs="?", default="bench/set-v1")
    ap.add_argument("--out", default="bench/results")
    ap.add_argument("--only", default="")
    ap.add_argument("--forge", default="target/release/forge")
    ap.add_argument("--tag", default="", help="added to the result name, e.g. 'lod' -> 2026-12-04-set-v1-lod")
    args = ap.parse_args()
    set_dir = os.path.join(ROOT, args.set)
    spec = json.load(open(os.path.join(set_dir, "set.json")))
    only = {x for x in args.only.split(",") if x}
    items = [it for it in spec["items"] if not only or it["id"] in only]
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    dirty = subprocess.run(["git", "status", "--porcelain", "src"], capture_output=True, text=True, cwd=ROOT).stdout.strip()
    stamp = datetime.datetime.now().strftime("%Y-%m-%d")
    base = "%s-%s" % (stamp, os.path.basename(args.set.rstrip("/"))) + ("-" + args.tag if args.tag else "")
    out_dir = os.path.join(ROOT, args.out)
    os.makedirs(out_dir, exist_ok=True)
    name, n = base, 1
    while os.path.exists(os.path.join(out_dir, name + ".json")):
        n += 1
        name = "%s-%d" % (base, n)
    results, thumbs = [], {}
    with tempfile.TemporaryDirectory(prefix="forge-bench-") as work:
        for it in items:
            r, thumb = bench_item(it, set_dir, work, args.forge)
            r["prompt"] = it["prompt"]
            results.append(r)
            if thumb:
                keep = os.path.join(work, "%s.thumb.png" % it["id"])
                os.replace(thumb, keep)
                thumbs[it["id"]] = keep
            print("%-15s %s" % (it["id"], json.dumps({k: r.get(k) for k in ("valid_export", "check_pass", "within_budget", "scale_ok", "lods_met", "tris", "seconds", "peak_mb")})), file=sys.stderr)
        report = {
            "set": spec["set"], "set_dir": args.set, "run": datetime.datetime.now().isoformat(timespec="minutes"),
            "forge_commit": commit + ("+changes" if dirty else ""), "machine": "%s %s" % (platform.system(), platform.machine()),
            "summary": {
                "valid_export": rate(results, "valid_export"), "check_pass": rate(results, "check_pass"),
                "within_budget": rate(results, "within_budget"), "scale_ok": rate(results, "scale_ok"),
                "lods_met": rate(results, "lods_met"),
                "levels_made": "%d of %d asked" % (sum(r["levels"]["made"] for r in results if r.get("levels")),
                                                   sum(r["levels"]["asked"] or 0 for r in results if r.get("levels"))),
                "seconds_total": round(sum(r.get("seconds", 0) for r in results), 1),
                "peak_mb_max": max((r.get("peak_mb") or 0) for r in results),
                "api_cost_usd": 0,
            },
            "not_measured": {
                "fix_count": "no AI step yet: the answers were written by hand from the prompts",
                "visual_consistency": "the owner's eye on the contact sheet",
                "human_preference": "not run; a blind A/B sheet against the Blender baseline waits for the owner (bench/blender-baseline)",
                "blender_mcp_baseline": "separate run for chair, barrel and stone wall: bench/blender-baseline (headless bpy, the API the MCP drives)",
            },
            "items": results,
        }
        json.dump(report, open(os.path.join(out_dir, name + ".json"), "w"), indent=1, ensure_ascii=False)
        s = report["summary"]
        md = ["# forge benchmark %s (%s, forge %s)" % (name, spec["set"], report["forge_commit"]), "",
              "Valid export %s, technical check %s, within budget %s, scale %s, LOD targets %s, levels made %s; %.1f s in all, peak %d MB, API cost $0."
              % (s["valid_export"], s["check_pass"], s["within_budget"], s["scale_ok"], s["lods_met"], s["levels_made"], s["seconds_total"], s["peak_mb_max"]), "",
              "The check column is support, relations, UV and every warning except lod_levels; levels made against levels asked "
              "have their own column, and the notes below say why a level was not made. 'covered' is the faces LOD0 leaves out "
              "because another closed part hides them; 'cards' is the parts a lower level draws as their front face only.", "",
              "| asset | export | check | LOD0 / budget | covered | lower levels | levels | draws | scale (m) | collision | s | MB |",
              "|---|---|---|---|---|---|---|---|---|---|---|---|"]
        for r in results:
            if not r.get("exported"):
                md.append("| %s | NO: %s | | | | | | | | | %.1f | %s |" % (r["id"], r.get("error", ""), r["seconds"], r["peak_mb"]))
                continue
            col = r["collision"]
            lower = ", ".join("%d%s" % (t, " (%d card%s)" % (c, "" if c == 1 else "s") if c else "") for t, c in zip(r["tris"][1:], r["parts_as_cards"]))
            md.append("| %s | %s | %s | %d / %d %s | %s | %s | %d / %s | %d | %s %s | %s | %.1f | %s |" % (
                r["id"], mark(r["valid_export"]), mark(r["check_pass"]), r["tris"][0], r["max_triangles"], mark(r["within_budget"]),
                r["covered_faces_left_out"][0] if r["covered_faces_left_out"][0] is not None else "-",
                (lower or "none") + (" met" if r["lods_met"] else " MISSED" if r["lods_met"] is False else ""),
                r["levels"]["made"], r["levels"]["asked"] if r["levels"]["asked"] is not None else "-",
                r["draw_calls"], " x ".join("%g" % v for v in r["size_m"]), mark(r["scale_ok"]),
                ("%d piece%s" % (col["pieces"], "" if col["pieces"] == 1 else "s")) if col else "none", r["seconds"], r["peak_mb"]))
        md += ["", "Not measured: " + "; ".join("%s: %s" % kv for kv in report["not_measured"].items()) + ".", ""]
        for r in results:
            for n in r.get("notes", []):
                md.append("- %s: %s" % (r["id"], n))
        open(os.path.join(out_dir, name + ".md"), "w").write("\n".join(md) + "\n")
        made = sheet(results, thumbs, os.path.join(out_dir, name + ".png"))
    print(json.dumps({"report": os.path.join(args.out, name + ".json"), "sheet": made, "summary": report["summary"]}))


if __name__ == "__main__":
    main()
