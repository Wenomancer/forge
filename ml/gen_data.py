"""Training data from a forge family: random knob settings (uniform in each range) and a random clip phase,
built in draft quality and rendered from several side cameras with `forge batch`.

Writes <out>/<id>.<cam>.png (alpha = silhouette) and <out>/labels.jsonl ({"id", "params", "phase"}).
usage: .venv/bin/python -I ml/gen_data.py --scene examples/lion.luau --n 2000 --out data/lion_v1 [--clip walk]
"""
import argparse
import json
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
            if j["id"] not in done:
                jobs.append(j)
        if not jobs:
            continue
        jf = out / "jobs.jsonl"
        jf.write_text("".join(json.dumps(j) + "\n" for j in jobs))
        cmd = [FORGE, "batch", a.scene, "--jobs", str(jf), "--cams", a.cams, "--size", str(a.size), "--draft", "-o", str(out)]
        if a.clip:
            cmd += ["--clip", a.clip]
        r = subprocess.run(cmd, capture_output=True, text=True)
        res = {json.loads(l)["id"]: json.loads(l) for l in r.stdout.splitlines() if l.strip()}
        with labels.open("a") as f:
            for j in jobs:
                if res.get(j["id"], {}).get("ok"):
                    f.write(json.dumps(j) + "\n")
                    ok += 1
                else:
                    bad += 1
        print(json.dumps({"done": start + len(jobs), "ok": ok, "failed": bad, "t": round(time.time() - t0)}), flush=True)
    (out / "jobs.jsonl").unlink(missing_ok=True)


if __name__ == "__main__":
    main()
