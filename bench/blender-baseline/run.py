# Builds one baseline asset in a fresh Blender and exports it as .glb, then prints one line "BASELINE {json}".
# usage: Blender -b --factory-startup --python bench/blender-baseline/run.py -- <chair|barrel|stone_wall> <out.glb>
import json
import os
import sys
import time

import bpy

t0 = time.time()
asset, out = sys.argv[sys.argv.index("--") + 1:][:2]
here = os.path.dirname(os.path.abspath(__file__))
exec(open(os.path.join(here, "common.py")).read())
clear()
exec(open(os.path.join(here, asset + ".py")).read())
build()
built = stats()
built["check"] = checks()
bpy.ops.export_scene.gltf(
    filepath=out, export_format="GLB", export_apply=True, export_yup=True, export_texcoords=True, export_normals=True,
    export_materials="EXPORT", export_cameras=False, export_lights=False,
)
print("BASELINE " + json.dumps({"asset": asset, "file": out, "seconds_in_blender": round(time.time() - t0, 2), "blender": bpy.app.version_string, **built}))
