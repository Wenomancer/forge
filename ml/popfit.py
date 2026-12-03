"""Learn a family's default shape from a set of real photos: the knob setting whose silhouette fits all of them
best on average (each photo at its own best clip phase). CMA-ES over the chosen knobs; one `forge batch` per
generation (every candidate x 12 phases), silhouette IoU on height-normalised masks against every photo.

Tune on one photo set and check the result on another (ml/evaluate.py --set k=v): tuning and judging on the same
photos would only fit those photos.

usage: .venv/bin/python -I ml/popfit.py --scene examples/lion.luau --set real/lion_tune.json --out runs/popfit \
         [--knobs head_pitch,head_low,...] [--gens 30 --pop 12]
"""
import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))  # run with -I: our own folder only
from fit import CMA, FORGE, canon_mask, forge_batch  # noqa: E402

PHASES = 12


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scene", required=True)
    ap.add_argument("--set", required=True, help="JSON list of {name, photo, mask, flip} (paths relative to it)")
    ap.add_argument("--out", required=True)
    ap.add_argument("--knobs", default=None, help="comma list (default: every knob whose description is not a colour)")
    ap.add_argument("--clip", default="walk")
    ap.add_argument("--cam", default="-90:10")
    ap.add_argument("--gens", type=int, default=30)
    ap.add_argument("--pop", type=int, default=12)
    ap.add_argument("--sigma", type=float, default=0.2)
    ap.add_argument("--seed", type=int, default=0)
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    t0 = time.time()

    decl = json.loads(subprocess.run([FORGE, "params", a.scene], capture_output=True, text=True, check=True).stdout)
    default = {k: v["default"] for k, v in decl.items()}
    colourish = ("colour", "color", "light", "hue", "red", "dark")
    names = a.knobs.split(",") if a.knobs else [k for k, v in decl.items()
                                                 if not any(w in (v.get("describe") or "").lower() for w in colourish)]
    for n in names:
        if n not in decl:
            sys.exit(f"unknown knob '{n}'")
    lo = np.array([decl[n]["min"] for n in names])
    hi = np.array([decl[n]["max"] for n in names])

    base = Path(a.set).parent
    photos = []
    for t in json.loads(Path(a.set).read_text()):
        m = Image.open(base / t["mask"]).convert("L")
        if t.get("flip"):
            m = m.transpose(Image.FLIP_LEFT_RIGHT)
        photos.append((t["name"], canon_mask(np.array(m) > 127)))
    P = np.stack([p for _, p in photos])  # (n_photos, H, W)

    def params_of(x):
        p = dict(default)
        p.update({n: round(float(l + np.clip(v, 0, 1) * (h - l)), 5) for n, v, l, h in zip(names, x, lo, hi)})
        return p

    def evaluate(X):
        """mean over photos of the best-phase IoU, per candidate"""
        jobs = [{"id": f"c{i}_{k}", "params": params_of(x), "phase": k / PHASES} for i, x in enumerate(X) for k in range(PHASES)]
        res = {r["id"]: r for r in forge_batch(a.scene, jobs, f"c={a.cam}", 200, a.clip, out / "tmp")}
        scores = []
        for i in range(len(X)):
            sils = []
            for k in range(PHASES):
                jid = f"c{i}_{k}"
                if not res.get(jid, {}).get("ok"):
                    continue
                sils.append(canon_mask(np.array(Image.open(out / "tmp" / f"{jid}.c.png").convert("RGBA"))[..., 3] > 127))
            if not sils:
                scores.append(None)
                continue
            S = np.stack(sils)  # (phases, H, W)
            inter = np.einsum("phw,qhw->pq", S.astype(np.float32), P.astype(np.float32))
            union = S.reshape(len(S), -1).sum(1)[:, None] + P.reshape(len(P), -1).sum(1)[None, :] - inter
            scores.append(float((inter / union).max(0).mean()))
        return scores

    x0 = np.array([(default[n] - l) / (h - l) for n, l, h in zip(names, lo, hi)])
    base_score = evaluate([x0])[0]
    print(json.dumps({"photos": len(photos), "knobs": names, "default_iou": round(base_score, 4)}), flush=True)
    cma = CMA(x0, a.sigma, a.pop, a.seed)
    best_x, best = x0, base_score
    history = [round(base_score, 4)]
    for g in range(a.gens):
        X = np.clip(cma.ask(), 0, 1)
        s = evaluate(X)
        f = np.array([1 - v if v is not None else 9.0 for v in s])
        cma.tell(X, f)
        i = int(np.argmin(f))
        if s[i] is not None and s[i] > best:
            best, best_x = s[i], X[i].copy()
        history.append(round(best, 4))
        print(json.dumps({"gen": g + 1, "best_iou": round(best, 4), "t": round(time.time() - t0)}), flush=True)
    learnt = {n: params_of(best_x)[n] for n in names}
    (out / "result.json").write_text(json.dumps({"default_iou": base_score, "best_iou": best, "learnt": learnt,
                                                 "default": {n: default[n] for n in names}, "history": history,
                                                 "photos": [n for n, _ in photos], "seconds": round(time.time() - t0)}, indent=1))
    print(json.dumps({"done": True, "default_iou": round(base_score, 4), "best_iou": round(best, 4), "learnt": learnt}))


if __name__ == "__main__":
    main()
