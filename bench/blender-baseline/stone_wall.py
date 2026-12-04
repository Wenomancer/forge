# "A section of dry stone wall a little over a metre high that can be repeated." (bench/set-v1, stone_wall)
# A coursed dry stone wall, 3 m a section along X (front towards -Y), battered from 0.55 m deep at the foot to
# 0.42 m under the cope, cope stones on edge on top, the biggest courses at the bottom.
# Repeats: every course is laid on a 3 m loop from its own start (alternate courses stick out at one end and stop
# short at the other), so section after section the courses run on and no straight joint runs up the wall; no
# joint sits within 10 cm of one in the course below.
# Fix round 1 (from the first version): stones touch end to end, the bevels make the joints (the 12 mm gaps went
# right through the wall); every course is level and the next one rests on it (55 of 65 stones hung 0.2-14 mm in
# the air); some places hold two thin stones one on the other; stones tip a little front to back and turn a
# little in plan, which opens a joint on one face only.
# Fix round 2: the edges that run through the wall stay sharp (their chamfers left a small tunnel at both ends of
# every upright joint: 2.2 % of the wall's body let light through).
import random


def build():
    stones = [mat("light_stone", (0.366, 0.342, 0.292), rough=0.95), mat("stone", (0.266, 0.254, 0.223), rough=0.95),
              mat("dark_stone", (0.156, 0.147, 0.130), rough=0.95)]
    rnd = random.Random(7)
    LEN, D0, D1, TOP = 3.0, 0.55, 0.42, 0.96

    def depth(zc):
        return D0 + (D1 - D0) * min(1.0, zc / TOP)

    def near(x, joints):
        return any(min((x - j) % LEN, (j - x) % LEN) < 0.10 for j in joints)

    k, z, below = 0, 0.0, []

    def stone(a, b, z0, h, bevel):
        nonlocal k
        d = depth(z0 + h / 2) * rnd.uniform(0.97, 1.0)
        block("stone_%02d" % k, (b - a, d, h), ((a + b) / 2, rnd.uniform(-0.012, 0.012), z0 + h / 2), rnd.choice(stones),
              bevel=min(bevel, h / 3), rot=(rnd.uniform(-0.02, 0.02), 0.0, rnd.uniform(-0.02, 0.02)), sharp_axis=1)
        k += 1

    for c, h0 in enumerate((0.24, 0.21, 0.19, 0.17, 0.15)):
        h = h0 * rnd.uniform(0.95, 1.05)
        for _ in range(30):
            start = -LEN / 2 + (1 if c % 2 == 0 else -1) * rnd.uniform(0.1, 0.2)
            if not near(start, below):
                break
        slots, x = [], start
        while True:
            for _ in range(30):
                w = rnd.uniform(0.25, 0.6)
                if not near(x + w, below):
                    break
            if start + LEN - (x + w) < 0.25:
                break
            slots.append((x, x + w))
            x += w
        slots.append((x, start + LEN))
        for a, b in slots:
            bevel = rnd.uniform(0.015, 0.03)
            if h > 0.17 and rnd.random() < 0.25:
                h1 = h * rnd.uniform(0.4, 0.6)
                stone(a, b, z, h1, bevel)
                stone(a, b, z + h1, h - h1, bevel)
            else:
                stone(a, b, z, h, bevel)
        below = [a % LEN for a, _ in slots]
        z += h
    # cope: stones on edge across the top on their own 3 m loop, leaning a little, a hair apart
    start = -LEN / 2 + rnd.uniform(-0.1, 0.1)
    x = start
    while start + LEN - x > 0.001:
        w = rnd.uniform(0.12, 0.2)
        if start + LEN - (x + w) < 0.08:
            w = start + LEN - x
        hh = rnd.uniform(0.15, 0.22)
        block("cope_%02d" % k, (w - 0.004, D1 * rnd.uniform(0.9, 0.96), hh), (x + w / 2, 0.0, z + hh / 2), rnd.choice(stones),
              bevel=0.02, rot=(rnd.uniform(-0.03, 0.03), rnd.uniform(-0.025, 0.025), 0.0))
        k += 1
        x += w
