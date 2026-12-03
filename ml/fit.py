"""Fit a forge family's knobs to a reference photo.

CMA-ES searches the knobs (normalised to 0..1); every candidate is built in draft quality and rendered from
the photo's camera with `forge batch`, then scored against the photo:
  silhouette: 1 - IoU of the two masks after scaling both to the same height (proportions show as width)
  features:   1 - cosine of DINOv2 (small) embeddings of the two cut-outs on the same grey
  colour:     mean Lab difference over a coarse grid of the cut-outs (where the mask colours each cell)
The best knobs are rendered again at full quality next to the photo and the family default.

usage: .venv/bin/python -I ml/fit.py --scene examples/lion.luau --photo ref/c0.jpg --mask ref/c0.mask.png \
         --out runs/c0 [--fix width=1] [--clip walk] [--yaw -90 --pitch 20] [--gens 60 --pop 12]
"""
import argparse
import json
import os
import shutil
import subprocess
import time
from pathlib import Path

import numpy as np
import torch
from PIL import Image, ImageDraw

FORGE = str(Path(__file__).resolve().parents[1] / "target" / "release" / "forge")
GREY = (128, 128, 128)
W_SIL, W_FEAT, W_COL = 1.0, 0.6, 0.4


# ------------------------------------------------------------------ CMA-ES (Hansen's standard update)
class CMA:
    def __init__(self, x0, sigma, pop, seed=0):
        n = len(x0)
        self.n, self.m, self.s, self.lam = n, np.array(x0, float), sigma, pop
        self.mu = pop // 2
        w = np.log(self.mu + 0.5) - np.log(np.arange(1, self.mu + 1))
        self.w = w / w.sum()
        self.mueff = 1 / np.sum(self.w**2)
        self.cc = (4 + self.mueff / n) / (n + 4 + 2 * self.mueff / n)
        self.cs = (self.mueff + 2) / (n + self.mueff + 5)
        self.c1 = 2 / ((n + 1.3) ** 2 + self.mueff)
        self.cmu = min(1 - self.c1, 2 * (self.mueff - 2 + 1 / self.mueff) / ((n + 2) ** 2 + self.mueff))
        self.damps = 1 + 2 * max(0, np.sqrt((self.mueff - 1) / (n + 1)) - 1) + self.cs
        self.pc, self.ps = np.zeros(n), np.zeros(n)
        self.C, self.B, self.D = np.eye(n), np.eye(n), np.ones(n)
        self.chiN = np.sqrt(n) * (1 - 1 / (4 * n) + 1 / (21 * n * n))
        self.g = 0
        self.rng = np.random.default_rng(seed)

    def ask(self):
        z = self.rng.standard_normal((self.lam, self.n))
        return self.m + self.s * ((z * self.D) @ self.B.T)

    def tell(self, X, f):
        idx = np.argsort(f)
        Xs = X[idx[: self.mu]]
        old = self.m.copy()
        self.m = self.w @ Xs
        y = (self.m - old) / self.s
        inv_sqrt = self.B @ np.diag(1 / self.D) @ self.B.T
        self.ps = (1 - self.cs) * self.ps + np.sqrt(self.cs * (2 - self.cs) * self.mueff) * (inv_sqrt @ y)
        self.g += 1
        hs = np.linalg.norm(self.ps) / np.sqrt(1 - (1 - self.cs) ** (2 * self.g)) / self.chiN < 1.4 + 2 / (self.n + 1)
        self.pc = (1 - self.cc) * self.pc + hs * np.sqrt(self.cc * (2 - self.cc) * self.mueff) * y
        Y = (Xs - old) / self.s
        self.C = (
            (1 - self.c1 - self.cmu) * self.C
            + self.c1 * (np.outer(self.pc, self.pc) + (1 - hs) * self.cc * (2 - self.cc) * self.C)
            + self.cmu * (Y.T * self.w) @ Y
        )
        self.s *= np.exp((self.cs / self.damps) * (np.linalg.norm(self.ps) / self.chiN - 1))
        self.C = np.triu(self.C) + np.triu(self.C, 1).T
        d2, self.B = np.linalg.eigh(self.C)
        self.D = np.sqrt(np.maximum(d2, 1e-20))


# ------------------------------------------------------------------ image measures
def bbox(mask):
    ys, xs = np.nonzero(mask)
    return xs.min(), ys.min(), xs.max() + 1, ys.max() + 1


def canon_mask(mask, h=96, w=256):
    """Scale the cut-out to height h (keeping its aspect) and centre it on a w-wide canvas."""
    x0, y0, x1, y1 = bbox(mask)
    m = Image.fromarray((mask[y0:y1, x0:x1] * 255).astype(np.uint8))
    nw = max(1, min(w, round(m.width * h / m.height)))
    m = m.resize((nw, h), Image.BILINEAR)
    c = Image.new("L", (w, h), 0)
    c.paste(m, ((w - nw) // 2, 0))
    return np.array(c) > 127


def cutout(rgb, mask, size=224, margin=0.06):
    """The animal on flat grey, cropped to its box (plus a margin), padded square, resized."""
    x0, y0, x1, y1 = bbox(mask)
    img = np.where(mask[..., None], rgb, np.array(GREY, np.uint8)).astype(np.uint8)
    side = max(x1 - x0, y1 - y0) * (1 + 2 * margin)
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    canvas = Image.new("RGB", (int(side), int(side)), GREY)
    canvas.paste(Image.fromarray(img), (int(side / 2 - cx), int(side / 2 - cy)))
    return canvas.resize((size, size), Image.BICUBIC)


def to_lab(rgb):
    c = rgb.astype(np.float64) / 255
    c = np.where(c > 0.04045, ((c + 0.055) / 1.055) ** 2.4, c / 12.92)
    xyz = c @ np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]]).T
    xyz /= np.array([0.9505, 1.0, 1.089])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def colour_grid(rgb, mask, rows=3, cols=6):
    x0, y0, x1, y1 = bbox(mask)
    lab = to_lab(rgb[y0:y1, x0:x1])
    m = mask[y0:y1, x0:x1]
    out = np.full((rows, cols, 3), np.nan)
    for r in range(rows):
        for c in range(cols):
            ys = slice(r * m.shape[0] // rows, (r + 1) * m.shape[0] // rows)
            xs = slice(c * m.shape[1] // cols, (c + 1) * m.shape[1] // cols)
            cell = m[ys, xs]
            if cell.mean() > 0.3:
                out[r, c] = lab[ys, xs][cell].mean(0)
    return out


class Features:
    def __init__(self):
        from transformers import AutoImageProcessor, AutoModel

        self.dev = "mps" if torch.backends.mps.is_available() else "cpu"
        self.proc = AutoImageProcessor.from_pretrained("facebook/dinov2-small")
        self.net = AutoModel.from_pretrained("facebook/dinov2-small").to(self.dev).eval()

    @torch.no_grad()
    def __call__(self, images):
        x = self.proc(images=images, return_tensors="pt")["pixel_values"].to(self.dev)
        h = self.net(pixel_values=x).last_hidden_state
        e = torch.cat([h[:, 0], h[:, 1:].mean(1)], -1)
        return torch.nn.functional.normalize(e, dim=-1).cpu().numpy()


class Target:
    def __init__(self, photo, mask, feats, flip):
        img = Image.open(photo).convert("RGB")
        m = Image.open(mask).convert("L")
        if flip:
            img, m = img.transpose(Image.FLIP_LEFT_RIGHT), m.transpose(Image.FLIP_LEFT_RIGHT)
        self.rgb, self.mask = np.array(img), np.array(m) > 127
        self.sil = canon_mask(self.mask)
        self.cut = cutout(self.rgb, self.mask)
        self.emb = feats([self.cut])[0]
        self.grid = colour_grid(self.rgb, self.mask)


def score(target, feats, rgbas):
    sils, cuts, grids = [], [], []
    for a in rgbas:
        mask = a[..., 3] > 127
        sils.append(canon_mask(mask))
        cuts.append(cutout(a[..., :3], mask))
        grids.append(colour_grid(a[..., :3], mask))
    emb = feats(cuts)
    out = []
    for s, e, g in zip(sils, emb, grids):
        iou = (s & target.sil).sum() / max(1, (s | target.sil).sum())
        feat = 1 - float(e @ target.emb)
        d = np.linalg.norm(g - target.grid, axis=-1)
        col = float(np.nanmean(d)) / 100 if np.isfinite(d).any() else 1.0
        out.append({"loss": W_SIL * (1 - iou) + W_FEAT * feat + W_COL * col, "iou": float(iou), "feat": feat, "col": col})
    return out


# ------------------------------------------------------------------ forge calls
def forge_batch(scene, jobs, cam, size, clip, outdir):
    outdir.mkdir(parents=True, exist_ok=True)
    jf = outdir / "jobs.jsonl"
    jf.write_text("".join(json.dumps(j) + "\n" for j in jobs))
    cmd = [FORGE, "batch", scene, "--jobs", str(jf), "--cams", cam, "--size", str(size), "--draft", "-o", str(outdir)]
    if clip:
        cmd += ["--clip", clip]
    r = subprocess.run(cmd, capture_output=True, text=True)
    res = [json.loads(l) for l in r.stdout.splitlines() if l.strip()]
    if r.returncode != 0:
        raise RuntimeError(r.stderr[-2000:])
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scene", required=True)
    ap.add_argument("--photo", required=True)
    ap.add_argument("--mask", required=True)
    ap.add_argument("--flip", action="store_true", help="the animal faces left in the photo")
    ap.add_argument("--out", required=True)
    ap.add_argument("--fix", action="append", default=[], help="name=value: keep a knob fixed (e.g. width, unseen from the side)")
    ap.add_argument("--clip", default=None, help="pose with this clip; its phase becomes one more knob")
    ap.add_argument("--yaw", type=float, default=None, help="camera yaw (default: the --init guess, else -90 = side)")
    ap.add_argument("--pitch", type=float, default=None, help="camera pitch (default: the --init guess, else 10)")
    ap.add_argument("--init", default=None, help="start from a JSON {params, phase, pitch}, e.g. train.py's guess for the photo")
    ap.add_argument("--sigma", type=float, default=0.25, help="first search step, as a fraction of each range")
    ap.add_argument("--gens", type=int, default=60)
    ap.add_argument("--pop", type=int, default=12)
    ap.add_argument("--size", type=int, default=256)
    ap.add_argument("--seed", type=int, default=0)
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    t0 = time.time()

    decl = json.loads(subprocess.run([FORGE, "params", a.scene], capture_output=True, text=True, check=True).stdout)
    fixed = {k: float(v) for k, v in (f.split("=") for f in a.fix)}
    names = [k for k in sorted(decl) if k not in fixed]
    lo = np.array([decl[k]["min"] for k in names])
    hi = np.array([decl[k]["max"] for k in names])
    init = json.loads(Path(a.init).read_text()) if a.init else None
    if a.pitch is None:
        a.pitch = init.get("pitch", 10) if init else 10
    if a.yaw is None:
        a.yaw = init.get("yaw", -90) if init else -90
    start = {k: decl[k]["default"] for k in decl}
    start.update(init["params"] if init else {})
    x0 = [(start[k] - decl[k]["min"]) / (decl[k]["max"] - decl[k]["min"]) for k in names]
    if a.clip:
        x0.append(0.0)

    def decode(x):
        xc = np.clip(x, 0, 1)
        p = dict(fixed)
        p.update({k: round(float(v), 5) for k, v in zip(names, lo + xc[: len(names)] * (hi - lo))})
        phase = float(x[len(names)] % 1.0) if a.clip else 0.0
        return p, phase, float(np.sum((x[: len(names)] - xc[: len(names)]) ** 2))

    feats = Features()
    target = Target(a.photo, a.mask, feats, a.flip)
    cam = f"photo={a.yaw}:{a.pitch}"
    work = out / "work"

    # generation 0 also scores the family default, as the baseline
    cma = CMA(x0, a.sigma, a.pop, a.seed)
    best, history = None, []
    for g in range(a.gens + 1):
        X = np.array([x0]) if g == 0 else cma.ask()
        jobs = []
        for i, x in enumerate(X):
            p, phase, _ = decode(x)
            jobs.append({"id": f"g{g:03d}_{i:02d}", "params": p, "phase": phase})
        if g == 0 and a.clip:
            # the default lion at several phases: the baseline is its best phase
            jobs = [{"id": f"g000_{i:02d}", "params": decode(np.array(x0))[0], "phase": i / 12} for i in range(12)]
            X = np.array([x0[:-1] + [i / 12] for i in range(12)])
        if work.exists():
            shutil.rmtree(work)
        res = forge_batch(a.scene, jobs, cam, a.size, a.clip, work)
        rgbas, ok = [], []
        for j, r in zip(jobs, res):
            if r.get("ok"):
                rgbas.append(np.array(Image.open(work / f"{j['id']}.photo.png").convert("RGBA")))
                ok.append(True)
            else:
                ok.append(False)
        scores = iter(score(target, feats, rgbas)) if rgbas else iter([])
        f = []
        for x, j, k in zip(X, jobs, ok):
            s = next(scores) if k else {"loss": 9.0, "iou": 0, "feat": 1, "col": 1}
            pen = decode(x)[2]
            f.append(s["loss"] + 0.5 * pen)
            if best is None or s["loss"] < best["loss"]:
                best = dict(s, params=j["params"], phase=j["phase"], gen=g)
                shutil.copy(work / f"{j['id']}.photo.png", out / "best_draft.png") if k else None
            if g == 0 and (history == [] or s["loss"] < history[0]["loss"]):
                history[:1] = [dict(s, gen=0, phase=j["phase"])]
        if g == 0 and a.clip:
            cma.m[-1] = history[0]["phase"]  # start the search from the default's best phase
        if g > 0:
            cma.tell(X, np.array(f))
            history.append({"gen": g, "loss": float(min(f)), "best": best["loss"], "sigma": float(cma.s)})
        print(json.dumps({"gen": g, "gen_best": round(float(min(f)), 4), "best": round(best["loss"], 4),
                          "iou": round(best["iou"], 3), "t": round(time.time() - t0)}), flush=True)

    (out / "best.json").write_text(json.dumps(best["params"], indent=1))
    (out / "result.json").write_text(json.dumps({"best": best, "baseline": history[0], "history": history[1:],
                                                 "fitted": names, "fixed": fixed, "start": "init" if init else "default",
                                                 "start_params": decode(np.array(x0))[0], "pitch": a.pitch, "yaw": a.yaw, "seconds": round(time.time() - t0)}, indent=1))
    shutil.rmtree(work, ignore_errors=True)
    print(json.dumps({"done": True, "baseline": history[0], "best": {k: best[k] for k in ("loss", "iou", "feat", "col", "phase")},
                      "seconds": round(time.time() - t0)}))


if __name__ == "__main__":
    main()
