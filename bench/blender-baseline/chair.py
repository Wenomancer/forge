# "A simple wooden tavern chair with four legs, a plank seat and a slatted back." (bench/set-v1, chair)
# 0.45 m wide and deep, seat top at 0.46 m, back to 0.95 m; front towards -Y.
# Fix round 1: four seat rails (aprons) under the seat; the middle plank had nothing under it.
def build():
    oak = mat("oak", (0.254, 0.122, 0.040), rough=0.75)
    seat = mat("oak_seat", (0.323, 0.162, 0.058), rough=0.7)
    L, W, D = 0.045, 0.45, 0.45
    x, y = W / 2 - L / 2 - 0.01, D / 2 - L / 2 - 0.01
    # front legs up to the seat, back legs go on up as the back posts
    for sx in (-1, 1):
        block("leg_front_%s" % ("L" if sx < 0 else "R"), (L, L, 0.43), (sx * x, -y, 0.215), oak, bevel=0.006)
        block("post_back_%s" % ("L" if sx < 0 else "R"), (L, L, 0.95), (sx * x, y, 0.475), oak, bevel=0.006)
    # seat rails between the legs, right under the seat, 5 mm in from the legs' outer faces: the planks rest on them
    inner, rail = x - L / 2, x + L / 2 - 0.015
    for sy in (-1, 1):
        block("apron_x_%d" % sy, (2 * inner, 0.02, 0.06), (0, sy * rail, 0.40), oak, bevel=0.004)
    for sx in (-1, 1):
        block("apron_y_%d" % sx, (0.02, 2 * inner, 0.06), (sx * rail, 0, 0.40), oak, bevel=0.004)
    # the seat: three planks across, small gaps
    pw = (D - 0.01) / 3
    for i in range(3):
        block("seat_plank_%d" % i, (W, pw - 0.006, 0.03), (0, -D / 2 + 0.005 + pw * (i + 0.5), 0.445), seat, bevel=0.005)
    # stretchers low between the legs
    for sy in (-1, 1):
        block("stretcher_x_%d" % sy, (2 * x - L, 0.025, 0.025), (0, sy * y, 0.14), oak, bevel=0.004)
    for sx in (-1, 1):
        block("stretcher_y_%d" % sx, (0.025, 2 * y - L, 0.025), (sx * x, 0, 0.2), oak, bevel=0.004)
    # the back: two rails between the posts, three slats between the rails
    block("rail_top", (2 * x - L, 0.03, 0.08), (0, y, 0.88), oak, bevel=0.006)
    block("rail_low", (2 * x - L, 0.025, 0.04), (0, y, 0.58), oak, bevel=0.005)
    for i, sx in enumerate((-0.1, 0.0, 0.1)):
        block("slat_%d" % i, (0.05, 0.015, 0.26), (sx, y, 0.73), seat, bevel=0.004)
