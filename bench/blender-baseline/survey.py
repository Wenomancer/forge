#!/usr/bin/env python3
"""Pictures for asking people which answer they would put in a game: forge on the left (A), Blender on the right (B).

usage: python3 -I bench/blender-baseline/survey.py [--out vault/Görseller] [--prefix "<date> kör test"] [--force]

Builds both answers for chair, barrel and stone wall the way measure.py does (Blender: run.py headless; forge: the
LOD0 of `forge pack`), renders them in shots.py's studio (3/4 front, 3/4 back, front; the wall's third picture is
two copies end to end) and writes, in Turkish and without any names, one picture per question and one with all
three. The sides are fixed (the owner's choice, 2026-12-04); measure.py's sheet draws them at random instead.
A record, bench/results/<date>-blender-baseline-survey.json, notes exactly which models were shown (sha-256), the
reading rule and a guess written before any answer; the answers go in there when they come.
Nothing is overwritten unless --force, and never a record that already holds answers.
"""
import argparse
import datetime
import hashlib
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import measure  # noqa: E402  run(), blender(), ROOT

ITEMS = (  # id, file name, title, the bench prompt in Turkish
    ("chair", "1 sandalye", "Sandalye", "İstek: basit ahşap meyhane sandalyesi; dört ayak, tahta oturak, çıtalı arkalık."),
    ("barrel", "2 fıçı", "Fıçı", "İstek: demir çemberli, kapaklı ahşap fıçı."),
    ("stone_wall", "3 taş duvar", "Taş duvar", "İstek: bir metreden biraz yüksek, uç uca eklenip uzatılabilen harçsız taş duvar parçası."),
)
QUESTION = "Hangisini bir oyunda kullanırdın, A mı B mi?"
VIEWS = ("iso", "iso_back", "front")
VIEW_NAMES = {"iso": "3/4 önden", "iso_back": "3/4 arkadan", "front": "önden", "tiled": "iki parça uç uca"}
TILE_ASPECT = 2.6
BG, INK, SOFT = (238, 238, 234), (25, 25, 25), (90, 90, 90)
BUILDERS = ("src", "bench/set-v1", *("bench/blender-baseline/%s.py" % f for f in ("common", "run", "chair", "barrel", "stone_wall")))


def sha(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def shot(work, who, rid, view):
    return os.path.join(work, "%s_%s_%s.png" % (who, rid, view))


def views(rid):
    return ("iso", "iso_back", "tiled" if rid == "stone_wall" else "front")


def build(args, work):
    """{(side, id): glb}, and the Blender version"""
    spec = {it["id"]: it for it in json.load(open(os.path.join(measure.ROOT, args.set, "set.json")))["items"]}
    glb, version = {}, None
    for rid, *_ in ITEMS:
        b = os.path.join(work, "blender_%s.glb" % rid)
        p, _ = measure.blender(args, "run.py", rid, b, secs="300")
        line = next((l for l in p.stdout.splitlines() if l.startswith("BASELINE ")), None)
        if p.returncode != 0 or not line or not os.path.exists(b):
            sys.exit("%s: Blender failed\n%s" % (rid, p.stdout[-2000:] + p.stderr[-2000:]))
        version = json.loads(line[len("BASELINE "):])["blender"]
        p, _ = measure.run(["tools/guard.sh", "3000", "300", args.forge, "pack", os.path.join(args.set, spec[rid]["answer"]),
                            "-o", os.path.join(work, "fp")], 400)
        if p.returncode != 0:
            sys.exit("%s: forge pack failed\n%s" % (rid, p.stderr[-2000:]))
        pack = json.loads(p.stdout)["pack"]
        a = json.load(open(os.path.join(pack, "asset.json")))
        glb["forge", rid], glb["blender", rid] = os.path.join(pack, a["lods"][0]["file"]), b
    return glb, version


def render(args, work, glb):
    jobs = []
    for (who, rid), g in glb.items():
        jobs += [{"glb": g, "png": shot(work, who, rid, v), "view": v, "px": 700} for v in VIEWS]
        if rid == "stone_wall":
            jobs.append({"glb": g, "png": shot(work, who, rid, "tiled"), "view": "front", "px": 1400, "aspect": TILE_ASPECT, "tile": 3.0})
    jf = os.path.join(work, "jobs.json")
    json.dump(jobs, open(jf, "w"))
    p, _ = measure.blender(args, "shots.py", jf, mb="4000", secs="900")
    if p.returncode != 0 or any(not os.path.exists(j["png"]) for j in jobs):
        sys.exit("renders failed\n" + p.stdout[-2000:] + p.stderr[-2000:])


def compose(work, paths):
    from PIL import Image, ImageDraw, ImageFont

    def font(bold, size):
        return ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial%s.ttf" % (" Bold" if bold else ""), size)

    def fit(im, w, h):
        """scale to width w and centre on a w x h field: the picture's sky above it, its ground below"""
        s = im.resize((w, round(im.height * w / im.width)), Image.LANCZOS)
        if s.height >= h:
            top = (s.height - h) // 2
            return s.crop((0, top, w, top + h))
        field = Image.new("RGB", (w, h), im.getpixel((2, 2)))
        top = (h - s.height) // 2
        ImageDraw.Draw(field).rectangle([0, top + s.height // 2, w, h], fill=im.getpixel((2, im.height - 3)))
        field.paste(s, (0, top))
        return field

    def pics(who, rid):
        return [Image.open(shot(work, who, rid, v)).convert("RGB") for v in views(rid)]

    def centred(d, x, w, y, text, f):
        d.text((x + (w - d.textlength(text, font=f)) / 2, y), text, fill=INK, font=f)

    # one picture per question, phone-friendly
    T, pad, gap = 520, 18, 26
    for k, (rid, _, title, prompt) in enumerate(ITEMS, 1):
        a, b = pics("forge", rid), pics("blender", rid)
        heights = [T if v != "tiled" else round(T / TILE_ASPECT) for v in views(rid)]
        img = Image.new("RGB", (pad * 2 + T * 2 + gap, 150 + sum(h + 40 for h in heights) + pad), BG)
        d = ImageDraw.Draw(img)
        d.text((pad, 16), "Soru %d/%d: %s" % (k, len(ITEMS), QUESTION), fill=INK, font=font(True, 30))
        d.text((pad, 60), "%s. %s" % (title, prompt), fill=SOFT, font=font(False, 19))
        centred(d, pad, T, 98, "A", font(True, 40))
        centred(d, pad + T + gap, T, 98, "B", font(True, 40))
        y = 150
        for j, (v, h) in enumerate(zip(views(rid), heights)):
            d.text((pad, y + 10), VIEW_NAMES[v], fill=SOFT, font=font(False, 18))
            y += 40
            img.paste(fit(a[j], T, h), (pad, y))
            img.paste(fit(b[j], T, h), (pad + T + gap, y))
            y += h
        img.save(paths[k - 1])
    # all three on one sheet
    t, g = 330, 10
    xa, xb = pad, pad + 3 * t + 2 * g + 50
    img = Image.new("RGB", (xb + 3 * t + 2 * g + pad, 120 + len(ITEMS) * (t + 56) + pad), BG)
    d = ImageDraw.Draw(img)
    d.text((pad, 16), "Her satırda aynı istek, iki model: " + QUESTION[0].lower() + QUESTION[1:], fill=INK, font=font(True, 30))
    centred(d, xa, 3 * t + 2 * g, 62, "A", font(True, 40))
    centred(d, xb, 3 * t + 2 * g, 62, "B", font(True, 40))
    y = 120
    for k, (rid, _, title, prompt) in enumerate(ITEMS, 1):
        d.text((pad, y + 14), "%d. %s. %s" % (k, title, prompt), fill=SOFT, font=font(False, 19))
        y += 50
        for x0, who in ((xa, "forge"), (xb, "blender")):
            for j, im in enumerate(pics(who, rid)):
                img.paste(fit(im, t, t), (x0 + j * (t + g), y))
        y += t + 6
    img.save(paths[-1])


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--blender", default="/Applications/Blender.app/Contents/MacOS/Blender")
    ap.add_argument("--forge", default="target/release/forge")
    ap.add_argument("--set", default="bench/set-v1")
    ap.add_argument("--out", default="vault/Görseller")
    ap.add_argument("--prefix", default=datetime.date.today().isoformat() + " kör test")
    ap.add_argument("--force", action="store_true", help="overwrite pictures and a record that holds no answers yet")
    args = ap.parse_args()
    out = os.path.join(measure.ROOT, args.out)
    paths = [os.path.join(out, "%s %s.png" % (args.prefix, part)) for _, part, *_ in ITEMS] + [os.path.join(out, args.prefix + " hepsi bir arada.png")]
    record_path = os.path.join(measure.ROOT, "bench/results", datetime.date.today().isoformat() + "-blender-baseline-survey.json")
    if os.path.exists(record_path) and any(v is not None for a in json.load(open(record_path))["answers"].values() for v in a.values()):
        sys.exit("%s already holds answers: not touching it" % record_path)
    there = [p for p in paths + [record_path] if os.path.exists(p)]
    if there and not args.force:
        sys.exit("already there (use --force): " + ", ".join(os.path.relpath(p, measure.ROOT) for p in there))
    git = lambda *a: subprocess.run(["git", *a], capture_output=True, text=True, cwd=measure.ROOT).stdout.strip()
    commit = git("rev-parse", "--short", "HEAD") + ("+changes" if git("status", "--porcelain", *BUILDERS) else "")
    os.makedirs(out, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="forge-survey-") as work:
        glb, version = build(args, work)
        render(args, work, glb)
        compose(work, paths)
        models = {rid: {who: sha(glb[who, rid]) for who in ("forge", "blender")} for rid, *_ in ITEMS}
    record = {
        "made": datetime.datetime.now().isoformat(timespec="minutes"),
        "pictures": [os.path.relpath(p, measure.ROOT) for p in paths],
        "sides": {"A": "forge, left", "B": "Blender, right"},
        "sides_note": "fixed by the owner's choice; people tend to favour the left picture a little, which helps A",
        "models": "LOD0 as a game gets it: forge's pack, the Blender baseline's export; same studio, same colours",
        "forge_commit": commit, "blender": version, "models_sha256": models,
        "ask": "people who have not seen forge's models; one answer per question, A or B; nothing said about how they were made",
        "reading_rule": ("per question and over all answers: forge holds up against the hand-tuned Blender answer if A gets at "
                         "least 40 % of the answers (the bar set for the generator-family test); with fewer than 5 people it is a hint only"),
        "guess_before_answers": {
            "by": "Claude, before any answer: an AI's guess (E0), kept only to check calibration",
            "A_share": {"chair": 0.35, "barrel": 0.5, "stone_wall": 0.4},
            "why": {"chair": "B's seat shows its planks and rails under it; A has a solid seat",
                    "barrel": "the two are nearly the same; A adds a bung on the side",
                    "stone_wall": "A has more dry-stone character, but B is neater and its two copies meet without a seam"}},
        "answers": {rid: {"A": None, "B": None} for rid, *_ in ITEMS},
        "people": None,
    }
    json.dump(record, open(record_path, "w"), indent=1, ensure_ascii=False)
    print(json.dumps({"pictures": record["pictures"], "record": os.path.relpath(record_path, measure.ROOT)}, ensure_ascii=False))


if __name__ == "__main__":
    main()
