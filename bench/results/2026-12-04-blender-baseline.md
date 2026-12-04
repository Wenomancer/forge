# Blender baseline vs forge, 2026-12-04 (forge-bench/1: chair, barrel, stone wall)

Same prompts, same author: Claude Code wrote both answers by hand from the prompt (forge: the bench answer in Luau; Blender: a bpy script per asset plus shared helpers). Blender ran headless with bpy, the Python API Blender MCP drives; the owner's Blender was closed and nothing was opened in it. The material colours are the same on both sides. The Blender answers went through one critic round (a fresh agent saw five renders of each) and the same support, open-edge and see-through measures as forge; the forge answers were made earlier with forge's own look/check loop and got no critic round here.

Blender 4.5.12 LTS; forge d360a22. Times are wall-clock on this Mac (Darwin arm64) and include starting the program; forge's build is LOD0 only, its pack adds the lower levels, collision, pictures and metadata.

| asset | tool | valid glb | check | LOD0 tris / budget | size (m) | scale | draw calls | UV | levels | collision | build s | pack s | peak MB | code lines | fix rounds |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| chair | forge | yes | yes | 500 / 1000 yes | 0.44 x 0.95 x 0.42 | yes | 2 | yes | 2 | 1 piece | 0.07 | 0.14 | 47 | 29 | not counted |
| chair | blender | yes | yes | 880 / 1000 yes | 0.45 x 0.95 x 0.434 | yes | 20 | yes | 1 | none | 0.52 | - | 201 | 24 | 1 |
| barrel | forge | yes | yes | 748 / 1500 yes | 0.625 x 0.9 x 0.622 | yes | 4 | yes | 2 | 1 piece | 0.07 | 0.2 | 58 | 34 | not counted |
| barrel | blender | yes | yes | 824 / 1500 yes | 0.623 x 0.9 x 0.623 | yes | 7 | yes | 1 | none | 0.53 | - | 204 | 23 | 1 |
| stone_wall | forge | yes | yes | 1882 / 3000 yes | 3.004 x 1.251 x 0.597 | yes | 3 | yes | 2 | 3 pieces | 0.07 | 0.39 | 48 | 83 | not counted |
| stone_wall | blender | yes | yes | 2096 / 3000 yes | 3.32 x 1.185 x 0.555 | yes | 64 | yes | 1 | none | 0.59 | - | 208 | 55 | 2 |

Check: forge's own report (every part reaches the ground, relations hold, no warning but lod_levels); Blender: the same support rule (parts closer than 3 mm touch; every part connects to the ground) and no open edges.

Stone wall, light straight through it front to back on a 4 mm grid: forge 10.00 % of the body (x -1.25..1.25 m, height 0.03..0.75 m), 20.70 % where two copies 3 m apart meet (x 1.2..1.8 m); Blender 0.00 % and 0.00 %.

Code lines leave out blank lines and comments. The Blender answers also use 151 lines of shared helpers (bevelled boxes, a lathe, box UVs, materials, the check) written once in common.py; forge has these built in. Blender writes one draw call per object because the scripts do not join parts by material; forge's pack does.

Fix rounds on the Blender answers after their first export:

- chair, round 1: the middle seat plank hung in the air; no seat rails. Found by: support check (seat_plank_1 touched nothing: 6 mm from its neighbours, nothing under it) and critic ('nothing holds the seat up'). Change: four seat rails (aprons) under the seat between the legs; every plank rests on them. Left alone: critic: upright back, square stock everywhere (style; the forge chair is the same).
- barrel, round 1: smooth shading hid the staves; the body was open under the lid. Found by: critic ('no staves: reads as a turned tub') and open-edge check (16 open edges where the body met a separate lid). Change: flat-shaded staves (the set's low-poly style); the head closes the body (one mesh, two materials). Left alone: critic: proportions (ends 87 % of the belly, 1.45:1; the forge barrel is the same), boards across the lid.
- stone_wall, round 1: stones hung in the air; 12 mm joints went right through the wall (10.2 % of its body let light through); every course had a joint at the section's ends (14.9 % through where two copies meet). Found by: support check (55 of 65 stones 0.2-14 mm in the air: stones were shorter than their course) and critic (light through the joints, a seam when repeated, 'reads as breeze blocks'). Change: stones touch end to end (the bevels make the joints); every course level, the next resting on it; each course on its own 3 m loop with toothed ends, no joint within 10 cm of one below; some places two thin stones; stones tip and turn a little (a joint opens on one face only); courses 0.24 m at the foot to 0.15 m. Left alone: critic: batter (top 0.76 of the base), capstone look.
- stone_wall, round 2: chamfers on the edges that run through the wall left a small tunnel at both ends of every upright joint. Found by: see-through measure (0.8 % of the body still let light through). Change: edges along the wall's depth stay sharp; 0 % of the body and 0 % where two copies meet.

Blind A/B sheet: `2026-12-04-blender-baseline-ab.png` (LOD0 renders, same studio; the wall's third picture is two copies side by side). The key is in `2026-12-04-blender-baseline-ab-key.json`: open it after choosing.

Not measured: forge_fix_rounds: the forge answers were made over earlier sessions and their fixes were not counted; human_preference: the blind A/B sheet waits for people; the owner has seen forge's versions before, so for them it is not fully blind; blender_lods_and_collision: the baseline makes LOD0 only: Blender can make levels (Decimate) and hulls, with more code that was not written; authoring_time: how long writing each answer took was not timed on either side.
