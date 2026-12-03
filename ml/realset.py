"""A real-photo test set from iNaturalist open data: research-grade observations whose photo is CC0 or CC BY
(commercial use allowed, attribution kept), downloaded once, cut out with segment.py and filtered to whole animals
seen roughly from the side. Nothing here trains a model: these photos only measure how well the family and the
image -> knobs model match real animals.

  fetch:   .venv/bin/python -I ml/realset.py fetch --taxon 41964 --male --n 80 --out real/lion_inat
  segment: .venv/bin/python -I ml/realset.py segment --out real/lion_inat
           -> <id>.mask.png per photo, candidates.json (whole animal, side-ish) and sheet.png to choose from
Every photo's licence, attribution and source are in manifest.jsonl; the API asks for at most ~1 request a second.
"""
import argparse
import json
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

API = "https://api.inaturalist.org/v1/observations"
OK = {"cc0", "cc-by"}
UA = {"User-Agent": "forge-ml/0.1 (research test set)"}


def get(url, timeout=30):
    with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=timeout) as r:
        return r.read()


def fetch(a):
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    man = out / "manifest.jsonl"
    have = {json.loads(l)["id"] for l in man.read_text().splitlines()} if man.exists() else set()
    got, page = len(have), 1
    while got < a.n and page <= 20:
        q = {"taxon_id": a.taxon, "quality_grade": "research", "photo_license": "cc0,cc-by", "per_page": 100,
             "page": page, "order_by": "votes"}
        if a.male:
            q.update({"term_id": 9, "term_value_id": 11})
        res = json.loads(get(API + "?" + urllib.parse.urlencode(q)))["results"]
        time.sleep(1.0)
        if not res:
            break
        for o in res:
            ph = next((p for p in o.get("photos", []) if p.get("license_code") in OK), None)
            if ph is None:
                continue
            pid = f"inat{ph['id']}"
            if pid in have:
                continue
            url = ph["url"].replace("/square.", "/large.")
            try:
                data = get(url)
            except Exception as e:  # noqa: BLE001
                print(json.dumps({"skip": pid, "error": str(e)}))
                continue
            (out / f"{pid}.jpg").write_bytes(data)
            rec = {"id": pid, "license": ph["license_code"], "attribution": ph.get("attribution"), "photo_url": url,
                   "observation": f"https://www.inaturalist.org/observations/{o['id']}", "taxon": a.taxon}
            with man.open("a") as f:
                f.write(json.dumps(rec) + "\n")
            have.add(pid)
            got += 1
            time.sleep(1.0)
            if got >= a.n:
                break
        print(json.dumps({"page": page, "photos": got}), flush=True)
        page += 1


def segment_all(a):
    import numpy as np
    from PIL import Image, ImageDraw, ImageFont

    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import segment  # noqa: E402

    out = Path(a.out)
    recs = [json.loads(l) for l in (out / "manifest.jsonl").read_text().splitlines() if l.strip()]
    cands, tiles = [], []
    for r in recs:
        img_p, m_p = out / f"{r['id']}.jpg", out / f"{r['id']}.mask.png"
        try:
            img = Image.open(img_p).convert("RGB")
        except Exception:  # noqa: BLE001
            continue
        if m_p.exists():
            mask = np.array(Image.open(m_p).convert("L")) > 127
        else:
            mask = segment.rough(img)
            if mask is None:
                continue
            ref, score = segment.sam(img, mask)
            if ref is not None:
                mask = ref
            Image.fromarray((mask * 255).astype(np.uint8)).save(m_p)
        ys, xs = np.nonzero(mask)
        h, w = mask.shape
        x0, x1, y0, y1 = xs.min(), xs.max(), ys.min(), ys.max()
        border = x0 <= 1 or y0 <= 1 or x1 >= w - 2 or y1 >= h - 2
        aspect = (x1 - x0 + 1) / (y1 - y0 + 1)
        area = float(mask.mean())
        ok = bool((not border) and aspect >= a.aspect and 0.03 <= area <= 0.85)
        info = {"id": r["id"], "aspect": round(float(aspect), 2), "area": round(area, 3), "border": bool(border), "ok": ok}
        print(json.dumps(info), flush=True)
        if ok:
            cands.append(info)
            prev = np.array(img).astype(np.float32)
            prev[~mask] *= 0.3
            t = Image.fromarray(prev.astype(np.uint8))
            t.thumbnail((300, 220))
            tiles.append((r["id"], t))
    (out / "candidates.json").write_text(json.dumps(cands, indent=1))
    cols = 5
    font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial.ttf", 14)
    sheet = Image.new("RGB", (cols * 310, ((len(tiles) + cols - 1) // cols) * 245 + 5), (28, 28, 30))
    d = ImageDraw.Draw(sheet)
    for i, (pid, t) in enumerate(tiles):
        x, y = (i % cols) * 310 + 5, (i // cols) * 245 + 5
        sheet.paste(t, (x, y + 18))
        d.text((x, y), f"{i}: {pid}", fill=(235, 235, 235), font=font)
    sheet.save(out / "sheet.png")
    print(json.dumps({"photos": len(recs), "candidates": len(cands), "sheet": str(out / "sheet.png")}))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("step", choices=["fetch", "segment"])
    ap.add_argument("--out", required=True)
    ap.add_argument("--taxon", type=int, default=41964)
    ap.add_argument("--male", action="store_true", help="only observations annotated Sex = Male")
    ap.add_argument("--n", type=int, default=80)
    ap.add_argument("--aspect", type=float, default=1.2, help="segment: keep masks at least this much wider than tall")
    a = ap.parse_args()
    fetch(a) if a.step == "fetch" else segment_all(a)


if __name__ == "__main__":
    main()
