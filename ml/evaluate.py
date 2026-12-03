"""How well does the family match real photos? For every photo of a test set: the family at its default knobs
(best of 12 walk phases, side view), and each image -> knobs model's single guess (knobs, phase, camera), scored
like fit.py (silhouette IoU of height-normalised masks, DINOv2 similarity, colour grid). No search: this measures
the model, not the optimiser.

test set: JSON list of {"name", "photo", "mask", "flip"} (paths relative to the JSON's folder)
usage: .venv/bin/python -I ml/evaluate.py --scene examples/lion.luau --test real/lion_test.json \
         --model v1=models/lion_v1/head.pt --model v2=models/lion_v2/head.pt --out runs/eval_v2
Writes <out>/eval.json, <out>/preds/<model>/<name>.json (usable as fit.py --init) and <out>/sheet.png.
"""
import argparse
import json
import sys
import time
from pathlib import Path

import numpy as np
import torch
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).resolve().parent))  # run with -I: our own folder only
from compare import render  # noqa: E402
from fit import FORGE, Features, Target, forge_batch, score  # noqa: E402
from train import Head, decode, featurise  # noqa: E402

import subprocess  # noqa: E402


def load_model(path):
    ck = torch.load(path, map_location="cpu", weights_only=False)
    net = Head(ck["d_in"], ck["d_out"])
    net.load_state_dict(ck["state"])
    return net.eval(), ck


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scene", required=True)
    ap.add_argument("--test", required=True)
    ap.add_argument("--model", action="append", default=[], help="name=path/to/head.pt")
    ap.add_argument("--clip", default="walk")
    ap.add_argument("--out", required=True)
    ap.add_argument("--set", action="append", default=[], help="name=value: change a default knob (to test a new default)")
    ap.add_argument("--no-sheet", action="store_true")
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    t0 = time.time()
    base = Path(a.test).parent
    tests = json.loads(Path(a.test).read_text())
    decl = json.loads(subprocess.run([FORGE, "params", a.scene], capture_output=True, text=True, check=True).stdout)
    default = {k: v["default"] for k, v in decl.items()}
    for kv in a.set:
        k, v = kv.split("=", 1)
        if k not in default:
            sys.exit(f"--set: unknown knob '{k}'")
        default[k] = float(v)
    models = {}
    for spec in a.model:
        name, path = spec.split("=", 1)
        models[name] = load_model(path)
    feats = Features()

    rows, sheet_rows = [], []
    for t in tests:
        photo, mask = str(base / t["photo"]), str(base / t["mask"])
        tgt = Target(photo, mask, feats, t.get("flip", False))
        row = {"name": t["name"]}
        # default knobs: the best of 12 phases from the side, like fit.py's first generation
        jobs = [{"id": f"d{i}", "params": default, "phase": i / 12} for i in range(12)]
        d = out / "tmp"
        forge_batch(a.scene, jobs, "c=-90:10", 256, a.clip, d)
        sc = score(tgt, feats, [np.array(Image.open(d / f"d{i}.c.png").convert("RGBA")) for i in range(12)])
        bi = int(np.argmin([s["loss"] for s in sc]))
        row["default"] = {k: round(sc[bi][k], 3) for k in ("loss", "iou", "feat", "col")}
        shown = [("varsayilan", default, -90.0, 10.0, bi / 12)]
        x_raw = featurise(feats, [(tgt.rgb, tgt.mask)])
        for name, (net, ck) in models.items():
            x = torch.tensor(np.clip((x_raw - ck["mu"]) / ck["sd"], -6, 6).astype(np.float32))
            with torch.no_grad():
                p, ph, pitch, yaw = decode(net(x).numpy()[0], ck["names"], ck["lo"], ck["hi"])
            pred = {"params": p, "phase": round(ph, 4), "pitch": round(pitch, 1), "yaw": round(yaw, 1)}
            (out / "preds" / name).mkdir(parents=True, exist_ok=True)
            (out / "preds" / name / f"{t['name']}.json").write_text(json.dumps(pred, indent=1))
            forge_batch(a.scene, [{"id": "m", "params": p, "phase": ph}], f"c={yaw}:{pitch}", 256, a.clip, d)
            s = score(tgt, feats, [np.array(Image.open(d / "m.c.png").convert("RGBA"))])[0]
            row[name] = {k: round(s[k], 3) for k in ("loss", "iou", "feat", "col")} | {"yaw": round(yaw, 1), "pitch": round(pitch, 1)}
            shown.append((name, p, yaw, pitch, ph))
            # the same knobs and camera at the best of 12 phases: how good are the knobs, apart from the pose?
            forge_batch(a.scene, [{"id": f"m{i}", "params": p, "phase": i / 12} for i in range(12)], f"c={yaw}:{pitch}", 256, a.clip, d)
            sp = score(tgt, feats, [np.array(Image.open(d / f"m{i}.c.png").convert("RGBA")) for i in range(12)])
            bj = int(np.argmin([q["loss"] for q in sp]))
            row[name + "+faz"] = {k: round(sp[bj][k], 3) for k in ("loss", "iou", "feat", "col")}
        rows.append(row)
        sheet_rows.append((t, tgt, shown, row))
        print(json.dumps(row), flush=True)

    names = ["default"] + list(models)
    keys = ["default"] + [k for m in models for k in (m, m + "+faz")]
    summary = {n: {k: round(float(np.mean([r[n][k] for r in rows])), 3) for k in ("iou", "loss")} for n in keys}
    (out / "eval.json").write_text(json.dumps({"photos": rows, "mean": summary, "seconds": round(time.time() - t0)}, indent=1))
    print(json.dumps({"mean": summary}))
    if a.no_sheet:
        return

    # sheet: photo | default | each model (full-quality renders)
    from fit import cutout  # noqa: E402

    S = 260
    font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial.ttf", 16)
    W = (1 + len(names)) * (S + 10) + 10
    sheet = Image.new("RGB", (W, 40 + len(sheet_rows) * (S + 30)), (28, 28, 30))
    dr = ImageDraw.Draw(sheet)
    dr.text((10, 10), "foto  |  " + "  |  ".join(f"{n} (IoU ort. {summary[n]['iou'] * 100:.0f}%)" for n in names),
            fill=(240, 240, 240), font=font)
    for i, (t, tgt, shown, row) in enumerate(sheet_rows):
        y = 40 + i * (S + 30)
        dr.text((10, y), t["name"], fill=(200, 200, 200), font=font)
        sheet.paste(cutout(tgt.rgb, tgt.mask, size=S, margin=0.04), (10, y + 20))
        for j, (n, p, yaw, pitch, ph) in enumerate(shown):
            im = render(a.scene, p, yaw, pitch, a.clip, ph).resize((S, S))
            x = 10 + (j + 1) * (S + 10)
            sheet.paste(im, (x, y + 20))
            key = "default" if j == 0 else n
            dr.text((x, y), f"IoU {row[key]['iou'] * 100:.0f}%", fill=(200, 200, 200), font=font)
    sheet.save(out / "sheet.png")
    print(json.dumps({"sheet": str(out / "sheet.png"), "seconds": round(time.time() - t0)}))


if __name__ == "__main__":
    main()
