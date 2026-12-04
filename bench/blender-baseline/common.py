# Shared by the Blender baseline builders (see README.md). Run inside Blender 4.5 through run.py; plain bmesh,
# no operators, so it works headless. Blender is Z up: the exporter turns it into glTF Y up, and the front of an
# asset faces Blender -Y (glTF +Z, as forge's front).
import bmesh
import bpy
from mathutils import Euler, Matrix, Vector


def srgb(h):
    """'#8a5a32' -> linear RGB, as a Principled BSDF colour wants it."""
    h = h.lstrip("#")
    c = [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c)


def clear():
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for coll in (bpy.data.meshes, bpy.data.materials, bpy.data.cameras, bpy.data.lights):
        for x in list(coll):
            coll.remove(x)


_MATS = {}


def mat(name, linear_rgb, rough=0.8, metal=0.0):
    """A material by name (made once): base colour in linear RGB."""
    if name in _MATS:
        return _MATS[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*linear_rgb, 1.0)
    bsdf.inputs["Roughness"].default_value = rough
    bsdf.inputs["Metallic"].default_value = metal
    _MATS[name] = m
    return m


def box_uv(bm, per_metre=1.0):
    """Box projection in world metres (each face along its main axis), so wood and stone tile at one scale."""
    uv = bm.loops.layers.uv.verify()
    for f in bm.faces:
        n = f.normal
        ax = max(range(3), key=lambda i: abs(n[i]))
        a, b = [(1, 2), (0, 2), (0, 1)][ax]
        for lp in f.loops:
            co = lp.vert.co
            lp[uv].uv = (co[a] * per_metre, co[b] * per_metre)


def to_object(name, bm, material, smooth=None, material_of=None):
    """Mesh object from a bmesh in world space. `material` is one material or a list; material_of(polygon) -> index
    into it. smooth(polygon) -> bool picks smooth faces (default: all flat, the low-poly look)."""
    bm.normal_update()
    box_uv(bm)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    for m in (material if isinstance(material, (list, tuple)) else [material]):
        me.materials.append(m)
    for p in me.polygons:
        p.use_smooth = bool(smooth and smooth(p))
        if material_of:
            p.material_index = material_of(p)
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    return o


def block(name, size, at, material, bevel=0.01, rot=(0.0, 0.0, 0.0), sharp_axis=None):
    """A box of `size` (x, y, z metres) centred at `at`, turned by `rot` (radians), edges chamfered by `bevel`;
    edges along `sharp_axis` (0 x, 1 y, 2 z) stay sharp (a wall's stones: no tunnel through the wall where joints meet)."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    if bevel > 0:
        edges = [e for e in bm.edges if sharp_axis is None or abs((e.verts[1].co - e.verts[0].co).normalized()[sharp_axis]) < 0.5]
        bmesh.ops.bevel(bm, geom=edges, offset=bevel, segments=1, profile=0.5, affect="EDGES", clamp_overlap=True)
    m = Matrix.Translation(Vector(at)) @ Euler(rot).to_matrix().to_4x4()
    bmesh.ops.transform(bm, matrix=m, verts=bm.verts)
    return to_object(name, bm, material)


def lathe(bm, rings, segments, cap_bottom=False, cap_top=False):
    """Surface of revolution around Z from (radius, z) rings, bottom to top; returns the ring vertex lists."""
    import math
    loops = []
    for r, z in rings:
        loops.append([bm.verts.new((r * math.cos(2 * math.pi * i / segments), r * math.sin(2 * math.pi * i / segments), z)) for i in range(segments)])
    for a, b in zip(loops, loops[1:]):
        for i in range(segments):
            j = (i + 1) % segments
            bm.faces.new((a[i], a[j], b[j], b[i]))
    if cap_bottom:
        bm.faces.new(list(reversed(loops[0])))
    if cap_top:
        bm.faces.new(loops[-1])
    return loops


def stats():
    """Triangles, objects, materials and the bounding box of every mesh in the scene (world space)."""
    tris, lo, hi = 0, Vector((1e9, 1e9, 1e9)), Vector((-1e9, -1e9, -1e9))
    objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    for o in objs:
        tris += sum(len(p.vertices) - 2 for p in o.data.polygons)
        for v in o.data.vertices:
            w = o.matrix_world @ v.co
            lo = Vector(map(min, lo, w))
            hi = Vector(map(max, hi, w))
    mats = sorted({m.name for o in objs for m in o.data.materials if m})
    # glTF axes: x, z (up), y (depth)
    size = hi - lo
    return {"tris": tris, "objects": len(objs), "materials": mats, "size_m_xyz_gltf": [round(size.x, 3), round(size.z, 3), round(size.y, 3)]}


def checks(eps=0.003):
    """forge's support rule on the Blender scene, plus open edges. Parts closer than `eps` (3 mm, as forge) or
    overlapping touch; every part must connect through touching parts to one whose lowest point is on the
    ground (z = 0). Points tested: vertices, triangle centres and edge midpoints, against the other part's surface."""
    from mathutils.bvhtree import BVHTree
    objs = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    parts = {}
    for o in objs:
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bm.transform(o.matrix_world)
        open_edges = sum(1 for e in bm.edges if len(e.link_faces) != 2)
        bmesh.ops.triangulate(bm, faces=bm.faces[:])
        pts = [v.co.copy() for v in bm.verts] + [f.calc_center_median() for f in bm.faces] + \
              [(e.verts[0].co + e.verts[1].co) / 2 for e in bm.edges]
        lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
        hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
        parts[o.name] = {"tree": BVHTree.FromBMesh(bm), "pts": pts, "lo": lo, "hi": hi, "open": open_edges}
        bm.free()
    names = sorted(parts)
    touch = {n: set() for n in names}
    for i, a in enumerate(names):
        A = parts[a]
        for b in names[i + 1:]:
            B = parts[b]
            if any(A["lo"][k] > B["hi"][k] + eps or B["lo"][k] > A["hi"][k] + eps for k in range(3)):
                continue
            hit = bool(A["tree"].overlap(B["tree"]))
            if not hit:
                hit = any((B["tree"].find_nearest(p, eps)[3] is not None) for p in A["pts"]) or \
                      any((A["tree"].find_nearest(p, eps)[3] is not None) for p in B["pts"])
            if hit:
                touch[a].add(b)
                touch[b].add(a)
    ground = [n for n in names if parts[n]["lo"].z < eps]
    seen, stack = set(ground), list(ground)
    while stack:
        for m in touch[stack.pop()]:
            if m not in seen:
                seen.add(m)
                stack.append(m)
    floating = [n for n in names if n not in seen]
    gap = {}
    for n in floating:
        # how far it hangs: its lowest point above the nearest surface of any other part, or the ground
        lo = parts[n]["lo"].z
        best = lo
        for m in names:
            if m == n:
                continue
            for p in parts[n]["pts"]:
                if abs(p.z - lo) < 0.03:
                    hit = parts[m]["tree"].find_nearest(p, best)
                    if hit[3] is not None:
                        best = min(best, hit[3])
        gap[n] = round(best * 1000, 1)
    return {"parts": len(names), "reach_ground": len(seen), "floating": floating, "floating_gap_mm": gap,
            "open_edges": sum(parts[n]["open"] for n in names), "parts_with_open_edges": [n for n in names if parts[n]["open"]]}
