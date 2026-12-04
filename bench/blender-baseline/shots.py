# Renders .glb files in one fixed studio (same camera rule, lights, ground and engine for every file), for the
# blind A/B sheet and for looking at an asset from every side.
# usage: Blender -b --factory-startup --python bench/blender-baseline/shots.py -- <jobs.json>
#   jobs.json: [{"glb": "/abs/a.glb", "png": "/abs/a_front.png", "view": "front|right|back|top|iso|iso_back", "px": 800,
#                "tile": 3.0 (optional: a second copy this far along X), "aspect": 2.5 (optional: width / height)}, ...]
# The front of an asset faces glTF +Z, which the importer turns into Blender -Y.
import json
import math
import sys

import bpy
from mathutils import Vector

VIEWS = {"front": (0.0, -1.0, 0.2), "right": (1.0, 0.0, 0.2), "back": (0.0, 1.0, 0.2), "top": (0.0, -0.02, 1.0),
         "iso": (0.75, -0.75, 0.5), "iso_back": (-0.75, 0.75, 0.5)}


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    for engine in ("BLENDER_EEVEE_NEXT", "BLENDER_EEVEE", "BLENDER_WORKBENCH"):
        try:
            sc.render.engine = engine
            break
        except TypeError:
            continue
    try:
        sc.view_settings.view_transform = "Standard"
    except TypeError:
        pass
    if hasattr(sc, "eevee"):
        sc.eevee.taa_render_samples = 32
    world = bpy.data.worlds.new("studio")
    world.use_nodes = True
    bg = next(n for n in world.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs["Color"].default_value = (0.62, 0.64, 0.68, 1.0)
    bg.inputs["Strength"].default_value = 0.9
    sc.world = world
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.2
    sun.data.angle = math.radians(6)
    sun.rotation_euler = (math.radians(48), 0.0, math.radians(-32))
    sc.collection.objects.link(sun)
    return sc


def shoot(job):
    sc = reset()
    bpy.ops.import_scene.gltf(filepath=job["glb"])
    if job.get("tile"):
        # a second copy `tile` metres along X: does the section repeat without a seam?
        for o in [o for o in sc.objects if o.type == "MESH"]:
            c = o.copy()
            c.matrix_world = o.matrix_world.copy()
            c.matrix_world.translation.x += job["tile"]
            sc.collection.objects.link(c)
    meshes = [o for o in sc.objects if o.type == "MESH"]
    lo = Vector((1e9, 1e9, 1e9))
    hi = -lo
    for o in meshes:
        for c in o.bound_box:
            w = o.matrix_world @ Vector(c)
            lo = Vector(map(min, lo, w))
            hi = Vector(map(max, hi, w))
    centre, radius = (lo + hi) / 2, (hi - lo).length / 2
    ground = bpy.data.meshes.new("ground")
    s = radius * 8
    ground.from_pydata([(-s, -s, lo.z), (s, -s, lo.z), (s, s, lo.z), (-s, s, lo.z)], [], [(0, 1, 2, 3)])
    gm = bpy.data.materials.new("ground")
    gm.use_nodes = True
    next(n for n in gm.node_tree.nodes if n.type == "BSDF_PRINCIPLED").inputs["Base Color"].default_value = (0.55, 0.55, 0.53, 1.0)
    ground.materials.append(gm)
    g = bpy.data.objects.new("ground", ground)
    sc.collection.objects.link(g)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.lens = 50
    sc.collection.objects.link(cam)
    sc.camera = cam
    d = Vector(VIEWS[job["view"]]).normalized()
    fov = 2 * math.atan(cam.data.sensor_width / (2 * cam.data.lens))
    cam.location = centre + d * (radius / math.sin(fov / 2) * 1.08)
    cam.rotation_euler = (centre - cam.location).to_track_quat("-Z", "Y").to_euler()
    cam.data.clip_end = radius * 40
    px = job.get("px", 800)
    sc.render.resolution_x = px
    sc.render.resolution_y = int(round(px / job.get("aspect", 1.0)))
    sc.render.filepath = job["png"]
    bpy.ops.render.render(write_still=True)


for job in json.load(open(sys.argv[sys.argv.index("--") + 1])):
    shoot(job)
    print("SHOT", job["png"])
