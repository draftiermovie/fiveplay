"""HAVEN, the battle royale island: houses and barns one can walk into, farm
things, the hill's steps, the glider and the armour plate. The buildings are
at their real size and follow `walls` in `net/src/haven.rs`."""
import math

from kit import Model

T = 0.3


def building(m, size, door, door_top, wall, trim, roof):
    """Walls, doors front and back (+Z and -Z), windows left and right."""
    w, top, d = size
    h = top - T
    m.box(roof, (0, h + T / 2, 0), (w, T, d), tint=1.0)
    m.box("cut-wood", (0, 0.02, 0), (w - 0.5, 0.04, d - 0.5), tint=0.75)
    for x in range(int(w - 1)):
        m.box("bark", (-w / 2 + 1 + x, 0.041, 0), (0.03, 0.006, d - 0.7), tint=0.8)
    for s in (-1, 1):
        z = s * (d - T) / 2
        out = s * d / 2
        part = (w - door) / 2
        for e in (-1, 1):
            x = e * (door + part) / 2
            m.box(wall, (x, h / 2, z), (part, h, T))
            # Boards.
            for y in range(1, int(h / 0.32) + 1):
                m.box(wall, (x, y * 0.32 - 0.02, out), (part, 0.035, 0.05), tint=0.72)
            m.box(trim, (e * (door / 2 + 0.07), door_top / 2, out), (0.16, door_top, 0.1), bevel=0.02)
            m.box(trim, (e * (w / 2 - 0.02), h / 2, out), (0.2, h, 0.12), bevel=0.02)
        m.box(wall, (0, (h + door_top) / 2, z), (door, h - door_top, T))
        m.box(trim, (0, door_top + 0.08, out), (door + 0.5, 0.18, 0.14), bevel=0.02)
        m.box(trim, (0, top - 0.1, out), (w + 0.16, 0.22, 0.14), bevel=0.03)
        x, long, side = s * (w - T) / 2, d - 2 * T, s * w / 2
        m.box(wall, (x, 0.5, 0), (T, 1, long))
        m.box(wall, (x, (h + 2.2) / 2, 0), (T, h - 2.2, long))
        part = (long - 2) / 2
        for e in (-1, 1):
            m.box(wall, (x, 1.6, e * (2 + part) / 2), (T, 1.2, part))
            m.box(trim, (side, 1.6, e * 1.05), (0.1, 1.2, 0.12), bevel=0.02)
            for y in range(1, int(h / 0.32) + 1):
                if y * 0.32 < 1 or y * 0.32 > 2.25:
                    continue
                m.box(wall, (side, y * 0.32 - 0.02, e * (1.1 + part / 2)), (0.05, 0.035, part), tint=0.72)
        for y in range(1, int(h / 0.32) + 1):
            if not 1 <= y * 0.32 <= 2.25:
                m.box(wall, (side, y * 0.32 - 0.02, 0), (0.05, 0.035, long), tint=0.72)
        m.box(trim, (side, 0.97, 0), (0.2, 0.1, 2.3), bevel=0.02)
        m.box(trim, (side, 2.25, 0), (0.12, 0.12, 2.3), bevel=0.02)
        m.box(trim, (side, top - 0.1, 0), (0.14, 0.22, d + 0.16), bevel=0.03)


def house(name, wall, trim, roof, seed):
    m = Model(name, ao=1.0, strength=0.6, seed=seed)
    size = (8, 3.5, 7)
    building(m, size, 2, 2.4, wall, trim, roof)
    # Lights over the doors and under the ceiling.
    for s in (-1, 1):
        m.box("city-trim", (1.35, 2.15, s * 3.56), (0.12, 0.26, 0.12), bevel=0.02)
        m.box("warm-light", (1.35, 2.12, s * 3.6), (0.08, 0.16, 0.1))
    m.box("warm-light", (0, 3.17, 0), (1.1, 0.05, 0.3))
    # Pictures and a shelf on the walls.
    for x, z, mat in ((-3.0, -1, "cargo-blue"), (3.0, 1, "sign-red"), (2.9, -1, "yard-teal")):
        m.box("bark", (x, 1.75, z * 3.18), (0.8, 0.6, 0.04), bevel=0.01)
        m.box(mat, (x, 1.75, z * 3.155), (0.68, 0.48, 0.03), tint=0.8)
    m.box("bark", (-3.0, 1.7, 3.1), (1.2, 0.05, 0.22), bevel=0.01)
    for i in range(5):
        mat = m.rng.choice(("taxi", "bus", "car", "brick", "leaf"))
        m.box(mat, (-3.45 + i * 0.13, 1.86, 3.1), (0.07, m.rng.uniform(0.2, 0.28), 0.16))
    # Roof: seams and a vent.
    for i in range(5):
        m.box(roof, (-3.2 + i * 1.6, 3.505, 0), (0.05, 0.03, 6.8), tint=0.6)
    return m


def barn():
    m = Model("haven-barn", ao=1.4, strength=0.6, seed=5)
    building(m, (14, 5.3, 9), 3, 3.2, "barn-red", "barn-white", "shingle")
    for s in (-1, 1):
        for e in (-1, 1):
            # Crosses either side of the doors.
            m.push((e * 4.3, 1.75, s * 4.55))
            for a in (-1, 1):
                m.box("barn-white", (0, 0, 0), (0.16, 3.6, 0.06), rot=(0, 0, a * 42))
            for y in (-1.35, 1.35):
                m.box("barn-white", (0, y, 0), (2.6, 0.16, 0.08))
            for x in (-1.25, 1.25):
                m.box("barn-white", (x, 0, 0), (0.16, 2.8, 0.08))
            m.pop()
        m.box("bark", (0, 4.3, s * 4.55), (1.5, 0.9, 0.06), tint=0.6)
        m.box("barn-white", (0, 4.3, s * 4.58), (1.7, 0.1, 0.06))
    for x in (-4.5, 0, 4.5):
        m.box("bark", (x, 4.85, 0), (0.25, 0.3, 8.4))
        m.box("warm-light", (x, 4.67, 0), (0.5, 0.06, 0.2))
    return m


def hay():
    m = Model("haven-hay", ao=0.4, seed=9)
    m.rock("hay", (0, 0.75, 0), (2, 1.5, 1.5), cuts=5, rough=0.07, freq=3, square=0.93, flat=True)
    for x in (-0.55, 0.55):
        m.box("bark", (x, 0.75, 0), (0.05, 1.49, 1.49), tint=0.8)
    m.fit((1, 1, 1))
    return m


def fence():
    m = Model("haven-fence", ao=0.25, seed=2)
    for i in range(5):
        lean = m.rng.uniform(-2, 2)
        m.box("bark", (-1.92 + i * 0.96, 0.5, 0), (0.14, 1.0, 0.14), bevel=0.02, rot=(0, 0, lean), tint=1.3)
    for y in (0.4, 0.8):
        m.box("bark", (0, y, 0.09), (4, 0.15, 0.06), bevel=0.01, tint=m.rng.uniform(1.4, 1.7))
    m.fit((1, 1, 0.55))
    return m


def step():
    """One step of the radar hill, stretched to each step's size."""
    m = Model("haven-step", ao=0.6, seed=4)
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        for i in range(8):
            deep = m.rng.uniform(0.5, 0.62)
            m.box("rock", (-7 + i * 2, 0.45, 8 - deep / 2), (1.96, 0.9, deep), bevel=0.08, tint=m.rng.uniform(0.75, 1.1))
        m.pop()
    m.box("soil", (0, 0.45, 0), (15.2, 0.9, 15.2))
    m.box("grass", (0, 0.92, 0), (16, 0.16, 16), bevel=0.05)
    m.fit((1, 1, 1))
    return m


def strut(m, mat, a, b, r):
    d = [q - p for p, q in zip(a, b)]
    long = math.sqrt(sum(c * c for c in d))
    rot = (-math.degrees(math.asin(d[1] / long)), math.degrees(math.atan2(d[0], d[2])), 0)
    m.tube(mat, [(p + q) / 2 for p, q in zip(a, b)], r, long, sides=8, rot=rot)


def glider():
    """The glider everyone drops with: its wing around the origin, the bar to
    hold below it."""
    m = Model("glider", ao=0.3, strength=0.4, seed=3)
    nose, tail = (0, 0.3, 1.05), (0, 0.22, -0.55)
    for s in (-1, 1):
        tip, mid = (s * 2.1, 0.0, -0.75), (s * 0.95, 0.3, -0.52)
        half = (s * 1.05, 0.2, 0.15)
        for cloth, panels in (("glider", [(nose, half, mid, tail)]), ("glider-trim", [(half, tip, mid)])):
            for points in panels:
                n = len(points)
                up = [(x, y + 0.02, z) for x, y, z in points] + [(x, y - 0.02, z) for x, y, z in points]
                sides = [[i, (i + 1) % n, n + (i + 1) % n, n + i] for i in range(n)]
                m.mesh(cloth, up, [list(range(n)), list(range(n, 2 * n))] + sides, flat=True)
        strut(m, "steel", nose, tip, 0.03)
        strut(m, "steel", (0, 0.24, 0.1), (s * 1.3, 0.12, -0.15), 0.02)
        strut(m, "gunmetal", (0, 0.24, 0.1), (s * 0.5, -1.05, 0.2), 0.022)
        m.tube("glove", (s * 0.3, -1.05, 0.2), 0.032, 0.22, axis="x", sides=8)
        strut(m, "gunmetal", (s * 0.5, -1.05, 0.2), (s * 1.3, 0.12, -0.15), 0.006)
    strut(m, "steel", nose, tail, 0.03)
    strut(m, "gunmetal", (-0.52, -1.05, 0.2), (0.52, -1.05, 0.2), 0.022)
    return m


def plates():
    """An armour plate to pick up, 0.5 m, standing."""
    m = Model("armour-plate", ao=0.1, seed=6)
    for z, scale in ((-0.05, 1.0), (0.05, 0.9)):
        m.push((0, 0, z), scale=scale)
        m.box("armour", (0, 0.02, 0), (0.42, 0.34, 0.06), bevel=0.02)
        m.box("armour", (0, 0.24, 0), (0.42, 0.12, 0.06), bevel=0.02, top=(0.62, 1))
        m.box("armour", (0, -0.2, 0), (0.42, 0.12, 0.06), bevel=0.02, rot=(0, 0, 180), top=(0.7, 1))
        for s in (-1, 1):
            for i, wide in enumerate((0.24, 0.17, 0.1)):
                m.box("neon-blue", (0, 0.11 - i * 0.08, s * 0.034), (wide, 0.035, 0.012))
        m.pop()
    return m


def all_models():
    return [
        house("haven-house", "barn-white", "city-trim", "shingle", 1),
        house("haven-house-red", "barn-red", "barn-white", "shingle", 2),
        house("haven-house-blue", "clap-blue", "barn-white", "shingle", 3),
        barn(), hay(), fence(), step(), glider(), plates(),
    ]
