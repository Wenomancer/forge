# Blender baseline (guide section 7)

The guide asks to compare the engine with a Blender baseline on the same prompts. These are three of the
`bench/set-v1` prompts (chair, barrel, stone wall) answered in Blender by a Python script, the way Claude would
answer them through Blender MCP: the same bpy API, run headless (`Blender -b`), so nobody's open Blender is touched.

| file | what it does |
|---|---|
| `chair.py`, `barrel.py`, `stone_wall.py` | the answers: `build()` makes the asset in an empty scene |
| `common.py` | shared helpers: materials, bevelled boxes, a lathe, box UVs, `stats()`, and `checks()`: forge's support rule (parts closer than 3 mm touch; every part must connect to the ground) and open edges |
| `run.py` | `Blender -b --factory-startup --python run.py -- <id> <out.glb>`: builds, checks, exports glb, prints `BASELINE {json}` |
| `shots.py` | renders glb files in one fixed studio (EEVEE, same light and camera rule for every file; optional second copy along X) |
| `seethrough.py` | how much light passes straight through a wall's body, and where two copies meet |
| `measure.py` | the whole comparison in one command, both sides measured the same way, plus the blind A/B sheet and its key |
| `survey.py` | pictures for asking people (forge left = A, Blender right = B, no names, Turkish) and a record of the models shown, the reading rule, a guess made before any answer, and the answers |
| `fixes.json` | every fix round after the first export, written when it was made: what found the problem, what changed, what was left alone |

Run (about a minute, one heavy step at a time, Blender 4.5):

```
python3 -I bench/blender-baseline/measure.py
```

It writes `bench/results/<date>-blender-baseline.{json,md}`, the blind sheet `...-ab.png` and its key
`...-ab-key.json` (open the key only after choosing A or B for each row). Nothing is filled in by hand except
`fixes.json`; what was not measured is listed as such.
