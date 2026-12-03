"""Show a fitting run: the photo, the family default and the fitted knobs, rendered at full quality from the
photo's camera, plus both silhouettes over the photo's.

usage: .venv/bin/python -I ml/compare.py --scene examples/lion.luau --run runs/c0 --photo ref/c0.jpg \
         --mask ref/c0.mask.png [--flip] --pitch 20 [--clip walk] --out runs/c0/compare.png
"""
import argparse
import json
import subprocess
import tempfile
from pathlib import Path

import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).resolve().parent))  # run with -I: our own folder only
from fit import FORGE, canon_mask, cutout  # noqa: E402

S = 420


def clip_length(scene, clip, params):
    with tempfile.TemporaryDirectory() as d:
        pf = Path(d) / "p.json"
        pf.write_text(json.dumps(params))
        r = subprocess.run([FORGE, "build", scene, "--draft", "--params", str(pf), "-o", d], capture_output=True, text=True, check=True)
    for c in json.loads(r.stdout)["clips"]:
        if c["name"] == clip:
            return c["length"]
    raise SystemExit(f"no clip {clip}")


def render(scene, params, yaw, pitch, clip, phase, draft=False):
    with tempfile.TemporaryDirectory() as d:
        pf = Path(d) / "p.json"
        pf.write_text(json.dumps(params))
        cmd = [FORGE, "render", scene, "--params", str(pf), "--size", f"{S}x{S}", f"--yaw={yaw}", "--pitch", str(pitch),
               "--nogrid", "-o", d]
        if clip:
            cmd += ["--clip", clip, "--time", str(phase * clip_length(scene, clip, params))]
        if draft:
            cmd += ["--draft"]
        subprocess.run(cmd, capture_output=True, check=True)
        return Image.open(next(Path(d).glob("*.render.png"))).convert("RGB")


def batch_mask(scene, params, yaw, pitch, clip, phase):
    with tempfile.TemporaryDirectory() as d:
        jf = Path(d) / "j.jsonl"
        jf.write_text(json.dumps({"id": "m", "params": params, "phase": phase}) + "\n")
        cmd = [FORGE, "batch", scene, "--jobs", str(jf), "--cams", f"c={yaw}:{pitch}", "--size", "256", "--draft", "-o", d]
        if clip:
            cmd += ["--clip", clip]
        subprocess.run(cmd, capture_output=True, check=True)
        return np.array(Image.open(Path(d) / "m.c.png").convert("RGBA"))[..., 3] > 127


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scene", required=True)
    ap.add_argument("--run", required=True)
    ap.add_argument("--photo", required=True)
    ap.add_argument("--mask", required=True)
    ap.add_argument("--flip", action="store_true")
    ap.add_argument("--yaw", type=float, default=None, help="default: the run's")
    ap.add_argument("--pitch", type=float, default=None, help="default: the run's")
    ap.add_argument("--clip", default=None)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    res = json.loads((Path(a.run) / "result.json").read_text())
    a.yaw = res.get("yaw", -90) if a.yaw is None else a.yaw
    a.pitch = res.get("pitch", 10) if a.pitch is None else a.pitch
    decl = json.loads(subprocess.run([FORGE, "params", a.scene], capture_output=True, text=True, check=True).stdout)
    default = res.get("start_params") or {k: v["default"] for k, v in decl.items()}
    start_name = "Agin tahmini" if res.get("start") == "init" else "Varsayilan"
    best, base = res["best"], res["baseline"]

    img = Image.open(a.photo).convert("RGB")
    m = Image.open(a.mask).convert("L")
    if a.flip:
        img, m = img.transpose(Image.FLIP_LEFT_RIGHT), m.transpose(Image.FLIP_LEFT_RIGHT)
    rgb, mask = np.array(img), np.array(m) > 127
    photo = cutout(rgb, mask, size=S, margin=0.04)

    r_def = render(a.scene, default, a.yaw, a.pitch, a.clip, base["phase"])
    r_fit = render(a.scene, best["params"], a.yaw, a.pitch, a.clip, best["phase"])

    target = canon_mask(mask)
    sils = []
    for p, ph in ((default, base["phase"]), (best["params"], best["phase"])):
        s = canon_mask(batch_mask(a.scene, p, a.yaw, a.pitch, a.clip, ph))
        o = np.full(s.shape + (3,), 30, np.uint8)
        o[target] = (0, 140, 255)
        o[s] = (255, 120, 0)
        o[s & target] = (225, 225, 225)
        sils.append(Image.fromarray(o).resize((S * 256 // 96 // 2, S // 2), Image.NEAREST))

    font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 22)
    small = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial.ttf", 18)
    W = S * 3 + 40
    H = 40 + S + 30 + S // 2 + 60
    out = Image.new("RGB", (W, H), (28, 28, 30))
    d = ImageDraw.Draw(out)
    for i, (title, im) in enumerate((("Fotograf (hedef)", photo), (f"{start_name} aslan", r_def), ("Uydurulmus aslan", r_fit))):
        x = i * (S + 20)
        d.text((x + 8, 8), title, fill=(255, 210, 80), font=font)
        out.paste(im, (x, 40))
    y = 40 + S + 10
    for i, (title, sil, r) in enumerate(((start_name, sils[0], base), ("Uydurulmus", sils[1], best))):
        x = i * (sils[0].width + 20)
        out.paste(sil, (x, y + 24))
        d.text((x + 4, y), f"{title}: siluet ortusmesi {r['iou'] * 100:.0f}%  puan {r['loss']:.3f}", fill=(235, 235, 235), font=small)
    d.text((8, H - 28), "mavi = sadece fotograf, turuncu = sadece model, beyaz = ortusen", fill=(170, 170, 170), font=small)
    out.save(a.out)
    print(json.dumps({"out": a.out, "default_iou": base["iou"], "fit_iou": best["iou"], "default_loss": base["loss"], "fit_loss": best["loss"]}))


if __name__ == "__main__":
    main()
