# "A wooden barrel with iron hoops and a lid." (bench/set-v1, barrel)
# 0.9 m high, bulging from 0.27 m radius at the ends to 0.31 m in the middle; the staves stand 2.5 cm above the head.
# Fix round 1: flat-shaded staves (smooth shading hid them: "a turned tub"), and the head closes the body (the
# body had 16 open edges under a separate lid).
def build():
    oak = mat("oak", (0.254, 0.122, 0.040), rough=0.75)
    head = mat("oak_head", (0.181, 0.084, 0.028), rough=0.8)
    iron = mat("iron", (0.109, 0.117, 0.133), rough=0.45, metal=0.8)
    dark = mat("dark_wood", (0.068, 0.032, 0.016), rough=0.8)
    H, R0, R1, SEG = 0.9, 0.27, 0.31, 16

    def r(z):
        t = (z - H / 2) / (H / 2)
        return R0 + (R1 - R0) * (1 - t * t)

    # body: 16 staves bulging up the side, the chime falling inside to the head, which closes it; a flat bottom
    bm = bmesh.new()
    zs = [0.0, 0.12, 0.27, 0.45, 0.63, 0.78, H]
    lathe(bm, [(r(z), z) for z in zs] + [(R0 - 0.025, H), (R0 - 0.025, H - 0.025)], SEG, cap_bottom=True, cap_top=True)
    to_object("staves", bm, [oak, head], material_of=lambda p: 1 if p.normal.z > 0.99 and p.center.z < H - 0.01 else 0)
    # the bung, bedded 1 mm in the head
    bm = bmesh.new()
    lathe(bm, [(0.035, H - 0.026), (0.035, H - 0.005)], 8, cap_bottom=True, cap_top=True)
    bmesh.ops.translate(bm, vec=Vector((0.12, 0.0, 0.0)), verts=bm.verts)
    to_object("bung", bm, dark)
    # four iron hoops, each a closed band standing 8 mm off the staves (bedded 4 mm in them)
    for i, z in enumerate((0.07, 0.25, 0.65, 0.83)):
        bm = bmesh.new()
        lo, hi = z - 0.022, z + 0.022
        lathe(bm, [(r(lo) - 0.004, lo), (r(lo) + 0.008, lo), (r(hi) + 0.008, hi), (r(hi) - 0.004, hi), (r(lo) - 0.004, lo)], SEG)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
        to_object("hoop_%d" % i, bm, iron)
