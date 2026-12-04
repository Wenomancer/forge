# forge scene API (Luau)

A scene is a `.luau` file that **returns a node** (usually `group{ ... }`). Everything is plain data;
forge builds the geometry, renders it on the GPU and exports glTF.

Conventions: meters, **Y up**, the asset's **front faces +Z**, ground is y = 0. Rotations are degrees
`rot = {x, y, z}` applied X, then Y, then Z (world axes). Vectors are `{x, y, z}` or a single number.

## Workflow (for the AI)
0. For a building, start from an IR file instead (see "IR files and generators"): `forge new house.json`.
1. Write/edit `name.luau`.
2. `forge look name.luau` → contact sheet PNG (front / side / top / 3-4) + check report. Read the PNG.
3. Fix what is wrong (proportions, floating parts, holes), repeat.
4. `forge build name.luau` → `out/name.glb` for Unity/Godot/web. `forge render` / `forge turntable` for presentation.
5. `forge pack name.luau` → `out/name/`: the game-ready folder (merged LOD0, lower LODs, collision proxy, thumbnail,
   metadata, license). Look at its `preview.png` and read `asset.json`'s `lods` and `notes`.

## Common parameters (every node)
| key | meaning |
|---|---|
| `name` | node name (exported; `_L`/`_R` suffixes are swapped by `mirror`) |
| `at` | position in the parent's space |
| `rot` | rotation in degrees `{x, y, z}` |
| `scale` | number or `{x, y, z}` |
| `align` | direction: the node's local +Y axis is turned to point this way (before `rot`) |
| `mat` | material from `mat{}` or a color (`"#aa7744"`, `"wood"`, `{r,g,b}`) — inherited by children |
| `pivot` | `"center"` (default), `"bottom"` (bottom centre at the origin: easy stacking), `"top"`, `"bbox"` |
| `flat` | `true` = faceted low-poly shading |
| `collide` | `false` = this node and everything under it gets no collision piece in `forge pack` (leaves, cloth, small trim) |
| `uv` | texture coordinates: `"auto"` (default: the primitive's own UVs; sculpts get `"box"`), `"box"`, `"cyl"` (around local Y, seam at the back), `"sphere"`, `"none"` |
| `uvscale` | metres per texture repeat (1): same value on every part = same texel density |
| children | any node can hold child nodes in its list part: `box{ size = 1, sphere{ r = 0.1, at = {0, 0.6, 0} } }` |

## Materials
```lua
local wood  = mat{ color = "#9a6a3a", rough = 0.8 }
local steel = mat{ color = "steel", metal = 1, rough = 0.3 }
local lamp  = mat{ color = "#ffe9b0", emit = "#ffd27a", glow = 3 }
```
Style presets (the same palette as IR files, so a set of assets matches): `mat{ preset = "oak" }`, with any of
`color`, `rough`, `metal` overriding it (`mat{ preset = "stone", color = "#9a958c" }`); the material is named after
the preset unless `name` is given. Presets: aged_plaster, white_plaster, stone, dark_stone, sandstone, brick,
red_tiles, slate, thatch, dark_wood, oak, pine, painted_green, painted_blue, glass, iron.
Color names: white black grey gray darkgrey red darkred green darkgreen blue navy yellow orange brown tan
wood darkwood gold silver iron steel copper bronze stone sand skin fur leaf grass water pink purple cyan cream bone.
Textured, alpha-cut materials (for cards, below): `mat{ color = "#c48b42", tex = { kind = "hair", strands = 110,
width = 0.018, wave = 0.012, short = 0.5, clump = 0.35, vary = 0.4, seed = 5 } }`. The texture is generated (256×512,
strands from the root at the top to the tip at the bottom, light grey tinted by `color`); `alpha` (default 0.5) is the
cutoff below which it is a hole, `double` (default true with `tex`) shows both sides. glb: baseColorTexture,
alphaMode MASK, doubleSided.

## Primitives (all centred on their origin unless `pivot` says otherwise)
| constructor | parameters (defaults) |
|---|---|
| `box{}` | `size` (1), `bevel` (0, rounded edge radius), `bseg` (3), or `chamfer` (0: one flat 45° cut this wide on every edge, 44 triangles, the low-poly edge; `forge pack`'s lower levels drop it: 12 triangles) |
| `cyl{}` | `r`, `h`, `r2` (= r, top radius), `seg` (32), `bevel`, `bseg`; or `a`, `b` endpoints instead of `h`/`at` |
| `cone{}` | `r`, `h`, `r2` (0), `seg`; or `a`, `b` |
| `sphere{}` | `r` (0.5), `seg` (32) |
| `capsule{}` | `r`, `h` (distance between the two sphere centres), `seg` (24); or `a`, `b` |
| `torus{}` | `R` (ring radius), `r` (tube radius), `seg` (48), `rseg` (16); lies in the XZ plane |
| `lathe{}` | `pts` = list of `{radius, y}` revolved around Y, `seg` (32), `smooth` (30° crease angle), `closed` |
| `extrude{}` | `pts` = 2D outline `{x, y}` in the XY plane, `depth` (0.1, along Z), `bevel`, `bseg`, `smooth` |
| `tube{}` | `path` = list of `{x,y,z}`, `r` or `radii` (one per point, 0 = pointed), `seg` (12), `caps` (true), `smooth` (0 = straight segments, n = n extra points per segment) |
| `plane{}` | `size` = `{w, d}` on XZ facing +Y, `div` (1) |
| `group{}` | only children |
| `strut{}` | a beam between two anchor points: `a`, `b`, `size` (0.1, or `{width, thickness}`), `na`, `nb` = the outward normals of the surfaces it joins at `a` / `b`: each end then reaches just into its surface, flush, never short; `face` = the direction `thickness` is measured along (a facade's normal), for beams lying in a facade |

## Sculpt (organic shapes: creatures, rocks, blobs)
```lua
sculpt{ voxel = 0.01, tris = 12000, mat = fur,
  S.ellipsoid{ at = {0, 0.7, 0}, r = {0.25, 0.22, 0.45} },
  S.sphere{ at = {0, 0.9, 0.5}, r = 0.18, blend = 0.08 },                 -- smooth union
  S.cone{ a = {0.15, 0.6, 0.3}, b = {0.15, 0.05, 0.32}, r = 0.07, r2 = 0.05, blend = 0.04, mirror = "x" },
  S.sphere{ at = {0.08, 0.95, 0.66}, r = 0.03, op = "sub", blend = 0.01 }, -- carve
  S.sphere{ at = {0, 0.9, 0.7}, r = 0.05, mat = "black", blend = 0.02 },   -- per-part color
}
```
Shapes: `S.sphere{r}`, `S.ellipsoid{r = {x,y,z}}`, `S.box{size, round}`, `S.capsule{a, b, r}`,
`S.cone{a, b, r, r2}` (rounded cone: limbs, tails, horns), `S.cyl{a, b, r, round}`, `S.torus{R, r}`.
Part options: `at`, `rot`, `op` = `"add"` | `"sub"` | `"inter"` | `"paint"`, `blend` (smooth radius, m), `mat`,
`mirror` = `"x"`, `noise`. A `paint` part does not change the shape: it colours the surface inside it (moss, patches,
stripes, eye whites); give it `noise` for a ragged edge.
Parts apply in order; the first must be `add`. `voxel` sets detail (smaller = finer, slower, more triangles).
`tris` (0 = off) reduces the mesh to about that many triangles (quadric decimation, surface re-projected,
colour borders kept): use 3000-15000 for game assets. `refine` (3) = surface projection steps.
Per-part colours: `paint` parts first, then a `sub` part with `mat` paints its cut, then the nearest `add` part.
Soft colour: give a `paint` part a `blend` (m) and its edge fades over ±blend (vertex colours; good for bellies,
backs, face masks, mane roots). Then the colours of the shape parts also fade over their own `blend`. Paint without
`blend` stays crisp and keeps its own material (eyes, nose, stripes); soft paint changes colour only, roughness and
metal come from the surface under it.
Baked shading: `ao = 0.6` or `ao = { strength = 0.6, reach = 0.1 }` darkens creases, the undersides of manes, the
insides of ears and the spaces between parts (ambient occlusion from the shape itself, multiplied into the vertex
colours, so it ships in the glb and shows in any engine). `reach` (m) is how far it looks out from the surface:
about the size of the gaps you want shaded. 0.5-0.7 for creatures.
Many parts are cheap: a part only costs time near its own bounding box, so procedural detail (hundreds of mane
locks, scales, rocks) made with Luau loops builds in seconds.

Surface noise (`noise = 0.01` or a table): `amp` (m, how far the surface moves), `size` (m, feature size, default 4×amp),
`kind` = `"bumps"` (lumps: skin, rock, dough), `"ridged"` (crests and cracks: rock, bark), `"strands"` (tufts pointing
out from the part's centre: mane, fur collar, hair, bushes; part noise only), `octaves` (3), `seed`.
- On a part: displaces that part. On the sculpt (`sculpt{ noise = ... }`): displaces the final shape.
- `S.noise{ amp, size, kind, octaves, seed }` as a list entry displaces everything listed before it; cuts after it stay
  clean (e.g. ridged noise, then a flat bottom cut).
- Keep `size` ≥ 3 voxels; very steep noise (amp close to size) makes folds.

Cards (hair, fur tufts, leaves): thin textured ribbons that a sculpt carries, `sculpt{ ..., cards = { card{...}, ... } }`.
`card{ pts = { root, ..., tip }, w = { root width, tip width } | w, face = {x,y,z}, mat = hair, shade = 0.5,
tint = {r,g,b} | k, mirror = "x" }`: the ribbon runs through `pts` (2+ points; 3-4 give a droop), turns about its
length to face `face` (point it outwards from the surface under the root), u across, v from root to tip. `shade`
darkens the root (depth), `tint` multiplies the colour per card (one material, many shades: no seams between
colour patches). Each card follows the bone under its root. Cards are open: the closed-surface checks skip them
(`check` counts them as `card_tris`). Lay them like shingles over a smaller sculpted volume of a darker colour, so
gaps read as depth; strand noise on big volumes reads as clay. Lists of cards can be nested.

Fur (a short coat, grass on a mound, moss): `sculpt{ ..., fur = { mat = furcard, count = 10000, len = { 0.03, 0.06 },
w = { 0.012, 0.005 }, comb = {0, -0.4, -1}, lift = 0.3, twist = 0.3, on = { coat, belly }, seed = 0, shade = 0.75 } }`
grows `count` cards (a draft a sixth) spread evenly by area over the surface of the materials in `on` (all if left
out), each leaning along `comb` laid into the surface (`lift` 0 lies flat, 1 stands straight out), bending towards
it at the tip, standing across the surface and turned by up to `twist` radians. A card takes the colour under its
root (paints and baked `ao` included; its tint divides out the card material's colour) and shades with the skin's
normal, so it blends with the surface and shows as fuzz along the outline, where real fur shows. No card reaches
below the surface's lowest point (feet stay on the ground; the walk check judges the ground without cards).

## Helpers
- `mirror(node, "x")` → `{node, mirroredCopy}` (put it in a group). `leg_L` becomes `leg_R`.
- `array(node, {count = 5, step = {0.3, 0, 0}})` → list of copies.
- `radial(node, {count = 8, axis = "y", start = 0, span = 360})` → copies rotated around the parent's axis.
- `copy(node, {at =, rot =, scale =, name =, mat =})` → deep copy.
- 2D outlines: `shape.circle(r, n)`, `shape.rect(w, h)`, `shape.rrect(w, h, r, seg)`, `shape.star(points, r_out, r_in)`, `shape.ngon(n, r)`.
- Standard Luau: `math`, `string`, `table`, loops, functions. `print()` writes to stderr.
- `building{ name =, seed =, structure = {...}, parts = {...}, materials = {...}, at =, rot = }` → a whole building
  (the generator of IR files, same sections and checks, see below); it declares its own relations.
- `constraints{ max_triangles = 5000, generate_uv = true }`: requirements on the result, at most once per scene
  (see "IR files and generators").

## Animation
Put clips before `return`. A track moves one named node (usually a `group` placed at the pivot: hinge, joint,
wheel axle). Values are absolute local `pos` / `rot` (degrees) / `scale`, like `at`, `rot`, `scale`.
```lua
clip{ name = "open", length = 1.5,                       -- seconds; loop = true for cycles; fps (30)
  { node = "lid", rot = { {0, {0,0,0}}, {1.2, {-108,0,0}, "out"}, {1.5, {-102,0,0}} } },   -- {time, value [, ease]}
}
clip{ name = "idle", length = 2, loop = true,
  { node = "tail", rot = function(t) return {0, 20 * math.sin(t * math.pi), 0} end },     -- any Luau math
}
```
Ease per track (`ease = "inout"`, the default) or per key: linear, in, out, inout, back (overshoot), bounce, step.
Keys and functions are sampled at `fps` and exported as glTF animations (one per clip).
Check motion with `forge anim` (film strip + video). `forge anim` and `forge check` test every clip and warn when
a pose goes below the ground, when a moving part sinks deeper into another part than it does at rest (e.g. a lid
whose bands dip into the body: put the hinge pivot on the outermost back edge), when a still part rests only on
moving parts (it was left out of the moving group), and when a part ends up hanging in the air.

## Skeletons and walking (creatures that bend)
A sculpt can be skinned: its surface follows a skeleton of `bone{}` nodes instead of moving in one piece.
```lua
local rig = quadruped{                                    -- world positions (m) of the joints, left legs (+X)
  hips = {0, 0.91, -0.46}, spine = {0, 0.91, -0.08}, chest = {0, 0.93, 0.30}, neck = {0, 1.07, 0.52}, head = {0, 1.27, 0.86},
  tail = { {0, 1.01, -0.64}, {0, 0.896, -0.766}, {0, 0.77, -0.865}, {0, 0.64, -0.94}, {0, 0.525, -1.001},
           {0, 0.443, -1.075}, {0, 0.412, -1.16} },       -- base to tip: one smooth curve, 6-7 bones bend like a chain
  front = { {0.18, 0.85, 0.36}, {0.19, 0.55, 0.30}, {0.18, 0.14, 0.45}, {0.18, 0, 0.67} },  -- shoulder, elbow, wrist, toe pads
  blade = {0.14, 1.03, 0.33},                             -- top of the shoulder blade
  hind  = { {0.17, 0.85, -0.48}, {0.19, 0.51, -0.44}, {0.19, 0.33, -0.66}, {0.19, 0, -0.54} }, -- hip, knee, hock, toe pads
}  -- a high hock over a near-upright metatarsus stands; a low hock far behind the paw reads as a crouch/stalk
walk{ rig = rig, stride = 0.75, center = {front = 0.7, hind = 0.5}, offset = {hind = -0.1}, track = {front = 0.14, hind = 0.15},
      lift = {front = 0.13, hind = 0.12}, roll = {front = 30, hind = 35}, bob = 0.02, blade = 0.05, head = 10,
      tail = {sway = 30, lag = 0.05, bounce = 4} }
return group{ name = "lion", rig,                          -- the rig sits in the top group, no offset
  sculpt{ name = "body", skin = "hips", bone = "spine", voxel = 0.01, tris = 18000,
    S.ellipsoid{ bone = "scapula_L", at = ..., r = ..., mirror = "x" },   -- each part says which bone carries it
    S.cone{ bone = "forearm_L", a = ..., b = ..., mirror = "x" },        -- mirrored parts use forearm_R
  },
}
```
- `quadruped{}` makes the bones hips (root), spine, chest, neck, head, tail1..n, scapula_L/R, upperarm/forearm/paw_L/R,
  thigh/shin/foot_L/R and the contact markers contact_front_L/R, contact_hind_L/R (at the toe pads). Put the toe
  point at the front-bottom of the toes (the paw turns about it when the heel lifts) and let the toe pads touch y = 0.
  Tag the shoulder-blade parts `scapula_L`.
- By hand: `bone{ name =, at = (from the parent bone), children }` and `contact{ name =, at = }` (a foot touching the
  ground). A bone holds only bones and contacts.
- Sculpt `skin = "<root bone>"`, part `bone = "<name>"` (default: the sculpt's `bone`, else the root). Each vertex
  follows up to 4 bones, weighted by how close it is to their parts and their `blend` (overlap and blend the parts
  at joints: elbows, hocks, the neck; a bigger blend = a softer bend). Exported as a glTF skin.
- `walk{ rig, name = "walk", length = 1.2, stride = 0.35, duty = 0.62, center, offset, track, lift, roll, curl, bob,
  body_roll, yaw, shift, blade, blade_swing, head, head_bob, head_sway, nod, tail = {sway, lag, bounce}, rise, phase,
  fps }`: an in-place walk. `rise` (m, or `{front =, hind =}`) carries the body higher than at rest (straighter planted
  legs) or lower (a crouch); too much for the stride is an error with the longest stride that still works.
  - Paws: each is planted for `duty` of the cycle and slides back `stride` m under the body. `center` places the
    stance (0 = around the rest paw, 1 = under the shoulder/hip), `offset` moves it forward (m), `track` = the paws'
    distance from the middle. At toe-off the heel lifts `roll`° about the toe pads (35-40). In the swing the
    toe pads follow their own path: forward on an ease-in-out in the ground's frame (still over the ground at
    lift-off and touch-down, fastest mid-swing at 1.5x the mean, about 4x the walking speed), up `lift` m on a
    flat-topped arc (up by 35%, held to 55%, settling at the end; the hind arc 5% later, so its top passes under
    the hip). The paw flexes `curl`° against the forearm/shin by 30% (front 90-100, hind 35-45: toes trailing),
    stays folded to 50% and opens by 85%; the wrist/hock goes wherever puts the toes on the path (Newton steps
    on two-bone IK in 3D). Move the hind stance back (`offset = {hind = -0.15..-0.2}`) so the hind paws push off
    behind the hip instead of being tucked under the belly.
  - Body: withers and hips each rise `bob` m as their legs pass under them (the back pitches), roll `body_roll`°
    towards the swinging legs, the spine bends `yaw`°, the body shifts `shift` m over the supporting side, the chest
    sinks `blade` m between the shoulder blades in the stance (the blade top stands out) and each blade swings
    `blade_swing`° with its leg. The head is steadied: `head` lowers its carriage (deg of neck bend at rest), its
    joint follows `head_bob` (0.3) of the withers' rise and fall (0.5-0.6 reads as a heavy animal's head bobbing),
    `head_sway`° swings it towards the leading front paw (2-4), `nod` dips it 0.4 cm per degree just after each front
    footfall, and the neck bends to put it there while the head keeps one downward look (55% of `head`). Visible
    at sprite size: bob 0.02, blade 0.05, body_roll 4-5, shift 0.025 (bob is checked: under 5% of the hip height).
  - Tail: a chain. `sway`° in total, split over the bones with more towards the tip, each bone `lag` seconds behind
    the one before (0.04-0.06); every bone swings about the axis across its own segment, so a hanging tail swings
    sideways instead of twisting. sway 30 on a 0.85 m lion tail moves the tip about ±9 cm. It also bounces
    `bounce`° against the hips' rise and fall (a quarter beat late).
  - Numbers per leg can be `{front =, hind =}`. `phase` = touch-down of each paw (fraction of the cycle); the default
    is a lateral-sequence walk (hind_L 0, front_L 0.25, hind_R 0.5, front_R 0.75).
  - A stride the planted legs cannot reach is an error that says the longest one that works.
- A clip's `speed = {x, y, z}` (m/s) is the ground speed of an in-place cycle (walk sets it to stride / (duty × length)):
  the game moves the object at this speed. It is in the glTF animation `extras.speed` and the sprite atlas.
- Motion checks for skeletons: a contact marker that slides more than 5 mm while planted (in the ground's frame, so
  speed counts), goes more than 3 mm below y = 0, stands still above it (floating) or never touches it; limbs that
  pass through each other (leg vs leg, tail or head vs leg: capsules around the bones find candidates, then points of
  one limb's skin found inside the body next to the other limb's skin confirm it, with the depth); the root bone
  bobbing more than 5% of its height. Swings, in the ground's frame: a foot that covers over 40% of its swing
  distance low (below half its lift, at least 5% of the root height: skimming), darts forward faster than 5x the
  ground speed, moves fastest below half its lift, or comes down faster than 0.5 m/s (stamping). The report
  lists each foot (planted share, slide, lowest point, `lift_m`, `low_share`, `peak_x`, `land_mps`) and `bob_m`.
  Judge sprites from 12 frames a cycle: 8 frames alias a 1.2 s walk (paws jump, the bob toggles).

## Knobs (families)
`local P = params{ leg = { 1.0, 0.8, 1.2, "leg length" }, hue = { default = 0.5, min = 0, max = 1 } }` declares
numbers with a default, a range and a short description, and returns their values (`P.leg`). Call it once, at the top.
Values come from the command line: `--param leg=1.1` (repeatable) or `--params values.json` (`{"leg": 1.1}`), on
every command. A value outside its range or an undeclared name is an error, never clamped; reading an undeclared
`P.x` is an error. Write every knob so the defaults are the finished asset and every value in range still builds a
sound one (colours: make each adjustment the identity at its default). `forge params <scene>` prints the knobs as
JSON (default, min, max, value, describe) for tools such as fitting and training-data generation.

## Commands
```
forge look <scene> [--size 512] [--views front,side,top,iso] [--mode lit|clay|normals|uv] [--wire]
forge build <scene>          # out/<name>.glb + check report (JSON)
forge pack <scene> [--lods 3] [--ratios 0.5,0.25,0.125] [--collision true|false] [--license text] [-o dir]
                             # game-ready folder out/<name>/: LODs, collision proxy, thumbnail, metadata (see below)
forge check <scene>          # check report only
forge render <scene> [--size 1600x1200] [--view iso|front|...] [--yaw 35 --pitch 20] [--zoom 1] [--mode] [--wire]
forge render <scene> --clip open --time 0.8   # one pose of a clip
forge turntable <scene> [--frames 72] [--size 640] [--fps 30] [--gif]
forge anim <scene> [--clip walk] [--frames 8] [--size 240] [--views side,iso | --yaw 60 --pitch 15] [--video | --gif]
forge sprites <scene> [--clip walk] [--frames 8] [--dirs 8] [--size 128] [--pitch 30] [--start 0] [--shadow 0.35]
forge sprites <scene> --pixel [--size 48] [--colors 16] [--outline shade|dark|none]   # pixel art
forge params <scene>         # declared knobs as JSON
forge batch <scene> --jobs jobs.jsonl [--cams side=-90:5,front=0:5,q34=-40:20] [--size 224] [--par 4] [-o dir]
                             # many knob settings in one process: each line {"id": "a1", "params": {...}} writes
                             # <dir>/<id>.<cam>.png (transparent background, alpha = silhouette), one JSON line per job;
                             # --clip walk poses each job at its "phase" (0..1 of the clip)
--param name=value | --params file.json   # knob values (any command)
--draft [3]                  # draft quality: sculpt voxels 3x coarser, no triangle reduction or baked occlusion
                             # (lion: 12 s -> ~0.5 s); for previews and data, never for delivery
forge new <file.luau>        # template scene; a .json name writes the guide's house as an IR file
forge ir <file.json>         # validate an IR file, print it normalized + the expanded node tree + its relations
forge api                    # this text
```
`forge pack` writes what a game takes as it is (a scene or an IR file; hard relation or constraint failures stop it
like `build`), into `<out>/<name>/`:
- `<name>_LOD0.glb`: the parts merged by material, one node with one primitive per material, so draw calls =
  materials (the guide's house: 127 parts, 6 draw calls). An animated asset keeps one node per moving part, each
  merged by material with what moves with it; its clips stay. A skinned asset is written as built, LOD0 only.
  Faces that a closed part of the same node covers are left out (a post's back against a wall, the faces where
  two stacked crates meet): nothing a camera can see changes, and `covered_faces_left_out`
  counts them (the guide's house: 550 of 1520 triangles). Parts that move apart in a clip never cover each other.
- `<name>_LOD1.glb`, `_LOD2`, ...: each aims at `--ratios` of LOD0's triangles. The asset is made again with
  sculpts, fur and round primitives at that share of their detail (so UVs stay exact). While a level is still
  over its target, thin parts lying on a thick one (timber on a wall, bands on a chest; at most 0.1 m proud of
  it) become cards, their outer faces only, thinnest first; then the thinnest details are dropped, a whole
  thickness class at a time (facades stay symmetric), and a card goes with the part it lies on. What one level
  drew as a card or dropped stays so in every level below. A level that would lose silhouette (under 0.9 overlap
  with LOD0 in front, side and 3/4 masks) gets details back. A level that would keep more than 75 % of the
  triangles of the level above is not made, and neither is any after it: `notes` says so, and when the scene's
  `lod_levels` asked for more, the check report says how many were made and why (a soft warning). `asset.json`
  says `levels_asked` and per level: `tris`, `target`, `met`, `draw_calls`, `silhouette`, `picture_diff` (mean
  colour change, 0..1), `parts_as_cards`, `covered_faces_left_out` and what was dropped; a level that cannot
  reach its target says why in `notes`.
- `<name>_collision.glb`: convex pieces, one node each named `<name>_col_NN-convcolonly` (Godot imports each as a
  static convex shape; in Unity give each a convex MeshCollider: every piece has at most 250 triangles). A part
  0.25 m thick or more gets its own pieces: a convex part is its own piece, any other the hull of its extreme
  points (at most 124 triangles), cut along its longest side while it fills under 60 % of its hull (a trunk with
  branches). A thinner part lying all along on those pieces (frames, timber, sills) gets none; other thin parts
  that touch share one hull (a table, a fence, a railing). Neighbouring pieces then merge while the hull of the
  two holds both (to 5 cm) and only fills gaps shallower than 0.15 m (the stones of a wall become a block; the
  space under a balcony stays open); pieces that move differently never merge, and a piece inside another is left
  out. Parts under
  `collide = false` get none. Rest pose; a piece of a moving part says `moves_with` (the node that carries it in
  the clips, same name in every level): `tools/unity/ForgePack.cs` hangs it there. `asset.json` lists each piece
  and counts what happened.
- `thumbnail.png` (512, 3/4 view, transparent), `preview.png` (every level and the collision side by side),
  the source (`<name>.ir.json` normalized, or the `.luau`), `asset.json` (units, axes, size, materials, levels,
  clips, collision, check summary, source hash, license; textures are embedded in the .glb files), `quality.json` (the
  full check report) and `LICENSE.txt` (`--license`, else all rights reserved by the asset's owner).
Defaults come from the scene's `constraints{}` (`lod_levels`, `generate_collision`), else 3 levels and collision on.
Not with `--draft`. Engine checks: `tools/godot_check.sh out/<name>` imports the pack into a throwaway Godot 4
project and compares triangles, surfaces, collision shapes and animation tracks with `asset.json`;
`tools/unity_check.sh out/<name> ...` does the same in a throwaway Unity 6 project with glTFast (levels,
materials, UVs, colliders that cook and are hit by a ray, clips with their loop flags, levels that follow the
clips). In a Unity project with glTFast, copy `tools/unity/ForgePack.cs` into `Assets/Editor/`, the pack folder
under `Assets/`, select it and pick Assets > Forge > Make Prefab From Pack: a prefab with a LODGroup, convex
MeshColliders (a moving piece
under the node that carries it) and, for an animated asset, an Animator controller whose start state `rest`
holds still (`animator.Play("open")` opens a chest once).

`forge sprites` writes a 2D sprite sheet: transparent frames, one row per facing (S = towards the viewer, E = screen
right; 2 dirs = E, W), one column per clip frame, an orthographic camera at `--pitch` (0 side view, 30 isometric, 90
top-down) and the model turned about its origin, so the light is the same in every row and the origin (feet) stays at
`pivot_px` in every frame. The frame fits every pose in every facing, and the ground shadow (`--shadow` opacity,
cast short from a steep light), so nothing is cut at the cell edge. Next to it: `.sprites.json` (frame size, pivot,
fps, facing per row) and a `.sprites.preview.png` on a checkerboard to look at.
`--pixel` makes pixel art: each pixel is a 4×4 block of the render that is either the model (if it covers half the
block: its mean colour), a flat shadow pixel or empty (no anti-aliasing, alpha only 0, 255 or the shadow), a one-pixel
outline (`shade` = a darker shade of the colour it borders) and one palette of `--colors` shared by every frame and
direction (k-means in Oklab, listed in the atlas JSON), so colours do not flicker. Use `--size 24..96`; scale it in the
game by whole numbers with nearest-neighbour filtering. The preview is enlarged without smoothing.
`forge anim` draws one row per view (default side + 3/4); flat views get a red ground line, and contact markers are
dots (green = planted, orange = lifted). Read the side row first: paws must sit on the line while green.
`python3 -I tools/glb_pose.py out/x.glb --clip walk` replays the exported file on its own (skin + animation) and
prints the lowest point and the contact positions over time: use it to confirm the glb moves like the strip.
Views: front, back, side (+X), otherside (-X), top, bottom, iso, isoback.
Clay mode shows back faces in magenta (inside-out or open geometry). UV mode shows a checker (8 squares per
repeat): squares should look square and the same size everywhere; parts without UVs are flat magenta.
The check report says which parts have no UVs (`"uv"`).

## Relations (checked on the built geometry)
Declare what must hold between parts; `check`/`look` measure it on the real surfaces (not bounding boxes) and
`build` refuses to export when a hard one fails (`E_CONSTRAINT`). Touching means closer than 3 mm.
```lua
rel.contact("lamp", "table")              -- they touch
rel.supports("leg_FL", "seat")            -- touches the seat and reaches lower: the seat rests on it
rel.connects("brace_L", "wall", "deck")   -- a member: one end touches the wall, the other the deck
rel.contact("sign", "post", { hard = false })  -- only a warning
```
Names are a part or group name, a path, or the end of a path (`"balcony/brace_L"`); a group stands for all
its parts; a name that could mean two different parts is an error. `connects` finds the member's two ends
along its longest axis, so a strut turned the wrong way (one end in the air) fails with the gap of each end.
`check` also reports `support`: every part must reach the asset's lowest point through parts it touches;
a part or a group of touching parts that does not is reported as floating.

## IR files and generators
An IR file (`.json`) describes an asset by meaning instead of geometry; a generator turns it into parts and the
relations between them. `look`, `check`, `build`, `render`, ... take it like a scene (no `--param`, no `batch`).
```json
{
  "schema_version": 1,
  "asset": "medieval_house",
  "seed": 42,
  "generator": "building",
  "structure": { "floors": 2, "width": 6, "depth": 8, "roof": "gable" },
  "parts": { "windows": 6, "chimney": true, "balcony": true, "timber_frame": true },
  "materials": { "walls": "aged_plaster", "roof": "red_tiles", "frame": "dark_wood" },
  "constraints": { "max_triangles": 5000, "generate_uv": true, "generate_collision": true, "lod_levels": 3 }
}
```
Top level: `schema_version` (1, required), `asset` (name: letters, digits, `_`, `-`), `generator` (`building`,
required), `seed` (0), `description`, `style` (`stylized_low_poly`), `units` (`meters`). Unknown fields, duplicate
keys and wrong types are errors that name the JSON path (`$.structure.flors: unknown field (did you mean 'floors'?)`).
`forge ir` prints the file with every default filled in.

`building` sections (defaults in brackets):
- `structure`: `floors` 1..4 (2), `width` 3..20 (6) and `depth` 3..20 (8) of the ground floor in m, `floor_height`
  2.4..4 (2.8), `roof` `gable` | `flat`, `roof_pitch` 15..60° (40), `overhang` 0..1 (0.4), `jetty` 0..0.6 (0.1: each
  floor sticks out this much over the one below on every side).
- `parts`: `windows` 0..64 (6), `door` (true), `chimney` (true), `balcony` (false: floor 2, over the middle of the
  front), `timber_frame` (false: posts, beams, braces on the plaster floors), `stone_base` (true: the ground floor
  is stone).
- `materials`, by role: `walls`, `base` (stone ground floor), `plinth`, `roof`, `frame` (timber, doors, window
  frames), `glass`, `chimney`. A preset name, or `{ "preset": "oak", "color": "#rrggbb", "rough": 0..1, "metal": 0..1 }`
  (a preset with overrides, or plain values with `color`). Presets: aged_plaster, white_plaster, stone, dark_stone,
  sandstone, brick, red_tiles, slate, thatch, dark_wood, oak, pine, painted_green, painted_blue, glass, iron.

How it builds: plinth, stacked floors, gable (with two roof slabs and a ridge) or flat roof (slab and parapet),
chimney. Each facade is split into bays of about 2 m, the same count on every floor: windows (symmetric pairs
first: front, sides, back), the door and the balcony door take bay centres; timber posts stand on bay boundaries,
braces fill empty end bays and rails the other empty bays. Braces and balcony brackets are `strut`s, flush with
both surfaces they join. The seed picks the chimney's corner and the braces' lean; the same IR gives the same bytes.
Requests that contradict each other fail with `E_CONSTRAINT` and say what to change (a balcony needs 2 floors;
more windows than free bays; a timber frame needs a plaster floor; a door and balcony brackets that do not fit).

`constraints` (also `constraints{}` in a scene): `max_triangles` (hard: `build` refuses over it), `generate_uv`
(true; hard: every part needs texture coordinates), `generate_collision` (false), `lod_levels` 1..4 (1). The last
two are met by `forge pack` (it makes the levels and the collision proxy and says so in its report; a level that
would be a near copy of the one above is not made, which its report counts as a soft warning); `build` and
`check` only warn (soft) that a plain export lacks them. `check` lists every constraint with its result under
`"constraints"`.

## Errors and limits
Every failure prints `error[E_CODE]: message` on stderr and exits with 1; `forge batch` puts `"code"` in the job's
JSON line. Script errors carry the file and line. Fix by code:
| code | meaning |
|---|---|
| `E_PARAM` | a constructor got an unknown, missing, wrong-typed, non-finite or out-of-range parameter (the message lists what is allowed) |
| `E_SCHEMA` | an IR file does not match its schema: the message names the JSON path (`$.structure.floors: must be 1..4, got 9`) |
| `E_BUDGET` | a resource limit (below): lower `seg`/`count`/`fps`, use fewer copies, or let `tris` reduce a sculpt |
| `E_GEOMETRY` | geometry that cannot be built right: an `extrude` outline that crosses itself or has no area (collinear or repeated points), a card whose points coincide, ... |
| `E_CONSTRAINT` | `forge build`, `forge pack`: a hard relation (`rel.*`) or constraint (`max_triangles`, `generate_uv`) failed on the built asset, so nothing was exported (the message lists each failure, relations with their gap in mm); a generator: requests that contradict each other |
| `E_SCRIPT` | the script's own run-time error (nil index, arithmetic on a string, ...) |
| `E_SYNTAX` | the script does not parse |
| `E_TIMEOUT` | the script ran over 30 s (an endless loop) |
| `E_MEMORY` | the script used over 1 GB (a runaway table) |
| `E_IO` | a file could not be read or written |
| `E_OTHER` | anything else (command-line usage, renderer) |

Limits (a scene is checked against them before any geometry is made, so a typo cannot exhaust the machine's memory):
`seg` ≤ 512, torus `rseg` ≤ 256, `bseg` ≤ 16, plane `div` ≤ 512, tube `smooth` ≤ 32, `fur.count` ≤ 200 000,
`array`/`radial` `count` ≤ 10 000, clip `fps` ≤ 240 and ≤ 10 000 frames per clip, ≤ 100 000 nodes, and about
≤ 2 000 000 triangles in the whole scene (estimated from the parameters; the error names the heaviest nodes).
Sizes must not be negative (mirror with `scale` or `mirror()`).
