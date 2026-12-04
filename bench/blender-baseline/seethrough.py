# How much of a wall's body you can see through, the same way for any glb: rays straight through it front to
# back (glTF -Z to +Z, Blender +Y) on a 4 mm grid over x in [x0, x1], height in [z0, z1] (metres, glTF axes);
# the share that hits nothing. With "tile", a second copy sits `tile` metres along X, the grid covering the
# meeting of the two, to see whether repeating it opens a gap.
# usage: Blender -b --factory-startup --python bench/blender-baseline/seethrough.py -- <jobs.json>
#   jobs.json: [{"glb": "/abs/x.glb", "x": [-1.4, 1.4], "z": [0.03, 0.75], "tile": 0}, ...]
import json
import sys

import bpy
from mathutils import Vector

out = {}
for job in json.load(open(sys.argv[sys.argv.index("--") + 1])):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=job["glb"])
    sc = bpy.context.scene
    if job.get("tile"):
        for o in [o for o in sc.objects if o.type == "MESH"]:
            c = o.copy()
            c.matrix_world = o.matrix_world.copy()
            c.matrix_world.translation.x += job["tile"]
            sc.collection.objects.link(c)
    dg = bpy.context.evaluated_depsgraph_get()
    dg.update()
    step = 0.004
    (x0, x1), (z0, z1) = job["x"], job["z"]
    n = through = 0
    x = x0
    while x <= x1:
        z = z0
        while z <= z1:
            hit = sc.ray_cast(dg, Vector((x, -5.0, z)), Vector((0.0, 1.0, 0.0)), distance=10.0)[0]
            n += 1
            through += 0 if hit else 1
            z += step
        x += step
    out[job.get("name", job["glb"])] = {"rays": n, "through": through, "share": round(through / n, 5)}
print("SEETHROUGH " + json.dumps(out))
