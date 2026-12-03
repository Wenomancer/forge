"""Training data from a forge family: random knob settings (uniform in each range) and a random clip phase,
built in draft quality and rendered from several side cameras with `forge batch`.

Writes <out>/<id>.<cam>.png (alpha = silhouette) and <out>/labels.jsonl ({"id", "params", "phase"}).
With --vary (v2): every job gets its own cameras (yaw around the side view, random pitch) and its own light
(direction, strength, warm/cool colour, ambient), stored in the label as "cams" {name: [yaw, pitch]} and "light".
usage: .venv/bin/python -I ml/gen_data.py --scene examples/lion.luau --n 2000 --out data/lion_v1 [--clip walk]
       .venv/bin/python -I ml/gen_data.py --scene examples/lion.luau --n 2500 --out data/lion_v2 --vary
"""
import argparse
import json
import math
import random
import subprocess
import time
from pathlib import Path

FORGE = str(Path(__file__).resolve().parents[1] / "target" / "release" / "forge")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scene", required=True)
    ap.add_argument("--n", type=int, default=2000)
    ap.add_argument("--out", required=True)
    ap.add_argument("--clip", default="walk")
    ap.add_argument("--cams", default="p05=-90:5,p12=-90:12,p20=-90:20")
    ap.add_argument("--size", type=int, default=224)
    ap.add_argument("--chunk", type=int, default=100)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--vary", action="store_true", help="per job: cameras (yaw +-YAW, pitch 0..PITCH) and light")
    ap.add_argument("--views", type=int, default=3, help="with --vary: cameras per job")
    ap.add_argument("--yaw", type=float, default=25.0)
    ap.add_argument("--pitch", type=float, default=22.0)
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    decl = json.loads(subprocess.run([FORGE, "params", a.scene], capture_output=True, text=True, check=True).stdout)
    (out / "params.json").write_text(json.dumps(decl, indent=1))
    rng = random.Random(a.seed)
    labels = out / "labels.jsonl"
    done = {json.loads(l)["id"] for l in labels.read_text().splitlines()} if labels.exists() else set()
    t0, ok, bad = time.time(), 0, 0
    for start in range(0, a.n, a.chunk):
        jobs = []
        for i in range(start, min(a.n, start + a.chunk)):
            p = {k: round(rng.uniform(v["min"], v["max"]), 5) for k, v in decl.items()}
            j = {"id": f"s{i:05d}", "params": p, "phase": round(rng.random(), 4)}
            if a.vary:
                cams = {f"v{k}": [round(-90 + rng.uniform(-a.yaw, a.yaw), 2), round(rng.uniform(0, a.pitch), 2)]
                        for k in range(a.views)}
                j["cams"] = ",".join(f"{n}={y}:{p}" for n, (y, p) in cams.items())
                j["cam"] = cams
                # sun anywhere above the horizon (seen from 15..75 degrees up), warm to cool, harsh to soft
                az, el = rng.uniform(0, 2 * math.pi), math.radians(rng.uniform(15, 75))
                warm = rng.uniform(-1, 1)
                j["light"] = {"dir": [round(math.cos(el) * math.sin(az), 4), round(math.sin(el), 4), round(math.cos(el) * math.cos(az), 4)],
                              "power": round(rng.uniform(1.5, 5.0), 3),
                              "color": [round(1.0, 3), round(0.95 - 0.04 * warm, 3), round(0.9 - 0.2 * warm, 3)] if warm > 0
                              else [round(0.9 + 0.1 * warm, 3), round(0.95 + 0.02 * warm, 3), 1.0],
                              "env": round(rng.uniform(0.3, 1.4), 3)}
            if j["id"] not in done:
                jobs.append(j)
        if not jobs:
            continue
        jf = out / "jobs.jsonl"
        jf.write_text("".join(json.dumps({k: v for k, v in j.items() if k != "cam"}) + "\n" for j in jobs))
        cmd = [FORGE, "batch", a.scene, "--jobs", str(jf), "--cams", a.cams, "--size", str(a.size), "--draft", "-o", str(out)]
        if a.clip:
            cmd += ["--clip", a.clip]
        r = subprocess.run(cmd, capture_output=True, text=True)
        res = {json.loads(l)["id"]: json.loads(l) for l in r.stdout.splitlines() if l.strip()}
        with labels.open("a") as f:
            for j in jobs:
                if res.get(j["id"], {}).get("ok"):
                    lab = {k: v for k, v in j.items() if k != "cams"}
                    if "cam" in lab:
                        lab["cams"] = lab.pop("cam")
                    f.write(json.dumps(lab) + "\n")
                    ok += 1
                else:
                    bad += 1
        print(json.dumps({"done": start + len(jobs), "ok": ok, "failed": bad, "t": round(time.time() - t0)}), flush=True)
    (out / "jobs.jsonl").unlink(missing_ok=True)


if __name__ == "__main__":
    main()
