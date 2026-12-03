"""Train a small image -> knobs model for a forge family on its own synthetic renders (from gen_data.py).

Input of the model, per image (the animal cut out on flat grey, the same way fit.py treats a photo):
  DINOv2-small features (frozen; CLS + mean patch), a soft silhouette at a fixed height, a coarse Lab colour
  grid and the box aspect. Features are cached in <out>/feats.npz.
Output: every knob (normalised to 0..1 over its range), the clip phase (as sin, cos), the camera pitch and the
camera yaw away from the side view (data from gen_data.py --vary carries per-image cameras; older data is all side).
Reports the held-out error per knob (% of its range, and R2 against predicting the mean), predicts each --photo,
and draws a sheet: input | the family rendered with the predicted knobs, for a few held-out renders and the photos.

usage: .venv/bin/python -I ml/train.py --scene examples/lion.luau --data data/lion_v1 --out models/lion_v1 \
         [--photo ref/c0.jpg:ref/c0.mask.png] [--photo ref/c2.jpg:ref/c2.mask.png:flip]
"""
import argparse
import json
import math
import sys
import time
from pathlib import Path

import numpy as np
import torch
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).resolve().parent))  # run with -I: our own folder only
from fit import Features, bbox, canon_mask, colour_grid, cutout  # noqa: E402

PITCH_MAX = 25.0
YAW_MAX = 30.0  # yaw output: (yaw + 90) / YAW_MAX


def describe(rgb, mask):
    """The hand-made part of the input: soft silhouette (18 x 48), Lab grid + which cells it covers, box aspect."""
    s = (canon_mask(mask) * 255).astype(np.uint8)
    sil = np.asarray(Image.fromarray(s).resize((48, 18), Image.BOX), np.float32) / 255
    g = colour_grid(rgb, mask)
    occ = np.isfinite(g[..., 0]).astype(np.float32)
    g = np.nan_to_num(g, nan=0.0).astype(np.float32) / 100
    x0, y0, x1, y1 = bbox(mask)
    return np.concatenate([sil.ravel(), g.ravel(), occ.ravel(), [(x1 - x0) / (y1 - y0)]]).astype(np.float32)


def featurise(feats, pairs):
    cuts = [cutout(rgb, m) for rgb, m in pairs]
    return np.concatenate([feats(cuts), np.stack([describe(rgb, m) for rgb, m in pairs])], 1)


def load_render(path):
    a = np.array(Image.open(path).convert("RGBA"))
    return a[..., :3], a[..., 3] > 127


def load_photo(spec):
    parts = spec.split(":")
    img, m = Image.open(parts[0]).convert("RGB"), Image.open(parts[1]).convert("L")
    if len(parts) > 2 and parts[2] == "flip":
        img, m = img.transpose(Image.FLIP_LEFT_RIGHT), m.transpose(Image.FLIP_LEFT_RIGHT)
    return np.array(img), np.array(m) > 127


class Head(torch.nn.Module):
    def __init__(self, d_in, d_out):
        super().__init__()
        self.net = torch.nn.Sequential(
            torch.nn.Linear(d_in, 512), torch.nn.GELU(), torch.nn.Dropout(0.2),
            torch.nn.Linear(512, 256), torch.nn.GELU(), torch.nn.Linear(256, d_out))

    def forward(self, x):
        return self.net(x)


def decode(y, names, lo, hi):
    """One output row -> (params, phase, pitch, yaw)."""
    k = len(names)
    p = {n: round(float(l + min(1, max(0, v)) * (h - l)), 5) for n, v, l, h in zip(names, y[:k], lo, hi)}
    phase = (math.atan2(y[k], y[k + 1]) / (2 * math.pi)) % 1.0
    yaw = -90.0 + float(np.clip(y[k + 3], -1, 1)) * YAW_MAX if len(y) > k + 3 else -90.0
    return p, phase, float(np.clip(y[k + 2], 0, 1) * PITCH_MAX), yaw


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scene", required=True)
    ap.add_argument("--data", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--cams", default="p05=-90:5,p12=-90:12,p20=-90:20", help="as given to gen_data.py")
    ap.add_argument("--photo", action="append", default=[], help="photo:mask[:flip]")
    ap.add_argument("--epochs", type=int, default=300)
    ap.add_argument("--val", type=float, default=0.1)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--show", type=int, default=4, help="held-out renders on the sheet")
    a = ap.parse_args()
    data, out = Path(a.data), Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    t0 = time.time()
    torch.manual_seed(a.seed)
    rng = np.random.default_rng(a.seed)

    decl = json.loads((data / "params.json").read_text())
    names = sorted(decl)
    lo = np.array([decl[n]["min"] for n in names])
    hi = np.array([decl[n]["max"] for n in names])
    cams = {c.split("=")[0]: [float(c.split("=")[1].split(":")[0]), float(c.split("=")[1].split(":")[1])] for c in a.cams.split(",")}
    labels = [json.loads(l) for l in (data / "labels.jsonl").read_text().splitlines() if l.strip()]
    rows = [(j, c) for j in labels for c in j.get("cams", cams) if (data / f"{j['id']}.{c}.png").exists()]
    cam_of = lambda j, c: j.get("cams", cams)[c]  # noqa: E731  [yaw, pitch]
    keys = [f"{j['id']}.{c}" for j, c in rows]

    # ---- features (cached)
    feats = Features()
    cache = out / "feats.npz"
    if cache.exists() and list(np.load(cache)["keys"]) == keys:
        X = np.load(cache)["X"]
    else:
        X = []
        for i in range(0, len(rows), 64):
            X.append(featurise(feats, [load_render(data / f"{k}.png") for k in keys[i:i + 64]]))
            print(json.dumps({"features": min(len(rows), i + 64), "of": len(rows), "t": round(time.time() - t0)}), flush=True)
        X = np.concatenate(X)
        np.savez(cache, X=X, keys=np.array(keys))
    Y = np.array([[(j["params"][n] - l) / (h - l) for n, l, h in zip(names, lo, hi)]
                  + [math.sin(2 * math.pi * j["phase"]), math.cos(2 * math.pi * j["phase"]), cam_of(j, c)[1] / PITCH_MAX,
                     (cam_of(j, c)[0] + 90) / YAW_MAX]
                  for j, c in rows], np.float32)

    # ---- split by lion, not by image (the three views of one lion stay together)
    ids = sorted({j["id"] for j in labels})
    val_ids = set(rng.permutation(ids)[: int(len(ids) * a.val)])
    va = np.array([j["id"] in val_ids for j, _ in rows])
    # inputs that hardly vary in training (silhouette cells that are always empty, ...) are not scaled up:
    # dividing by a tiny spread turns any difference in a photo into a huge number
    mu, sd = X[~va].mean(0), X[~va].std(0)
    sd = np.where(sd < 1e-3, 1.0, sd)
    Xn = np.clip((X - mu) / sd, -6, 6).astype(np.float32)
    xt, yt = torch.tensor(Xn[~va]), torch.tensor(Y[~va])
    xv, yv = torch.tensor(Xn[va]), torch.tensor(Y[va])

    # ---- train
    net = Head(X.shape[1], Y.shape[1])
    opt = torch.optim.AdamW(net.parameters(), lr=1e-3, weight_decay=1e-3)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, a.epochs)
    best, best_state = 1e9, None
    for ep in range(a.epochs):
        net.train()
        perm = torch.randperm(len(xt))
        for b in range(0, len(xt), 256):
            i = perm[b:b + 256]
            x = xt[i] + 0.05 * torch.randn_like(xt[i])  # feature noise: a little robustness to photos
            loss = torch.nn.functional.mse_loss(net(x), yt[i])
            opt.zero_grad()
            loss.backward()
            opt.step()
        sched.step()
        net.eval()
        with torch.no_grad():
            vl = torch.nn.functional.mse_loss(net(xv), yv).item()
        if vl < best:
            best, best_state = vl, {k: v.clone() for k, v in net.state_dict().items()}
        if ep % 50 == 0 or ep == a.epochs - 1:
            print(json.dumps({"epoch": ep, "train": round(loss.item(), 5), "val": round(vl, 5)}), flush=True)
    net.load_state_dict(best_state)
    net.eval()

    # ---- held-out report
    with torch.no_grad():
        pv = net(xv).numpy()
    yvn = Y[va]
    report = {}
    for i, n in enumerate(names):
        err = np.abs(np.clip(pv[:, i], 0, 1) - yvn[:, i])
        r2 = 1 - np.sum((pv[:, i] - yvn[:, i]) ** 2) / np.sum((yvn[:, i] - yvn[:, i].mean()) ** 2)
        report[n] = {"mae_pct_of_range": round(100 * float(err.mean()), 1), "r2": round(float(r2), 2)}
    k = len(names)
    ph_err = np.abs(((np.arctan2(pv[:, k], pv[:, k + 1]) - np.arctan2(yvn[:, k], yvn[:, k + 1])) / (2 * math.pi) + 0.5) % 1 - 0.5)
    report["phase"] = {"mae_cycles": round(float(ph_err.mean()), 3)}
    report["pitch"] = {"mae_deg": round(float(np.abs(np.clip(pv[:, k + 2], 0, 1) - yvn[:, k + 2]).mean() * PITCH_MAX), 1)}
    report["yaw"] = {"mae_deg": round(float(np.abs(np.clip(pv[:, k + 3], -1, 1) - yvn[:, k + 3]).mean() * YAW_MAX), 1)}
    torch.save({"state": net.state_dict(), "mu": mu, "sd": sd, "names": names, "lo": lo, "hi": hi,
                "d_in": X.shape[1], "d_out": Y.shape[1]}, out / "head.pt")

    # ---- photos
    preds = {}
    for spec in a.photo:
        rgb, mask = load_photo(spec)
        x = torch.tensor(np.clip((featurise(feats, [(rgb, mask)]) - mu) / sd, -6, 6).astype(np.float32))
        with torch.no_grad():
            p, ph, pitch, yaw = decode(net(x).numpy()[0], names, lo, hi)
        preds[Path(spec.split(":")[0]).stem] = {"params": p, "phase": round(ph, 4), "pitch": round(pitch, 1), "yaw": round(yaw, 1)}
    (out / "photo_preds.json").write_text(json.dumps(preds, indent=1))
    result = {"images": len(rows), "train": int((~va).sum()), "val": int(va.sum()), "val_mse": round(best, 5),
              "per_knob": report, "photos": preds, "seconds": round(time.time() - t0)}
    (out / "report.json").write_text(json.dumps(result, indent=1))
    print(json.dumps(result))

    # ---- sheet: input | predicted family member
    from compare import render  # noqa: E402  (only needed here; it calls forge)

    show = []
    vi = np.nonzero(va)[0]
    for r in rng.choice(vi, size=min(a.show, len(vi)), replace=False):
        rgb, m = load_render(data / f"{keys[r]}.png")
        show.append((f"test {keys[r]}", cutout(rgb, m, size=300, margin=0.04), decode(pv[np.searchsorted(vi, r)], names, lo, hi)))
    for spec in a.photo:
        rgb, mask = load_photo(spec)
        pr = preds[Path(spec.split(":")[0]).stem]
        show.append((f"foto {Path(spec.split(':')[0]).stem}", cutout(rgb, mask, size=300, margin=0.04),
                     (pr["params"], pr["phase"], pr["pitch"], pr["yaw"])))
    font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial.ttf", 18)
    sheet = Image.new("RGB", (2 * 300 + 30, len(show) * 330 + 10), (28, 28, 30))
    d = ImageDraw.Draw(sheet)
    for i, (title, im, (p, ph, pitch, yaw)) in enumerate(show):
        y = 10 + i * 330
        d.text((10, y), f"{title}: girdi  |  tahminle forge (egim {pitch:.0f}, aci {yaw + 90:+.0f})", fill=(235, 235, 235), font=font)
        sheet.paste(im, (0, y + 24))
        sheet.paste(render(a.scene, p, yaw, pitch, "walk", ph).resize((300, 300)), (330, y + 24))
    sheet.save(out / "sheet.png")
    print(json.dumps({"sheet": str(out / "sheet.png"), "seconds": round(time.time() - t0)}))


if __name__ == "__main__":
    main()
