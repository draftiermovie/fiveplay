"""Map pieces, the patrol drone and the supply boxes. Pieces that stand for
a collision box are stretched to exactly the size in `src/models.rs`."""
import math

from kit import Model


# -- Sector 05 --------------------------------------------------------------
def sector_wall():
    """A 5 m wall panel facing +X; the game stands it against the wall."""
    m = Model("sector-corridor-wall", ao=0.6)
    m.box("hull-dark", (-0.045, 2.4, 0), (0.05, 4.8, 5))
    m.box("hull", (0.0, 0.3, 0), (0.14, 0.6, 5), bevel=0.02)
    m.box("hull", (0.0, 4.6, 0), (0.14, 0.4, 5), bevel=0.02)
    for z in (-1, 1):
        m.box("hull", (0.0, 2.45, z * 2.36), (0.14, 3.9, 0.28), bevel=0.02)
        m.box("hull", (-0.01, 3.35, z * 1.12), (0.05, 1.8, 2.06), bevel=0.02)
        m.box("hull-dark", (0.018, 3.35, z * 1.12), (0.02, 1.4, 1.66), bevel=0.01)
        for i in range(5):
            m.box("hull", (0.03, 1.02 + i * 0.22, z * 1.12), (0.05, 0.1, 1.9), rot=(0, 0, 25))
        for y in (0.3, 4.6):
            for dz in (-0.9, 0.9):
                m.tube("hull-dark", (0.062, y, z * 1.12 + dz), 0.05, 0.02, axis="x", sides=6)
    m.box("light", (0.02, 2.33, 0), (0.05, 0.07, 4.2), bevel=0.01)
    m.box("cargo", (0.045, 0.62, 0), (0.05, 0.07, 4.98))
    m.fit((0.1, 0.8, 1))
    return m


def sector_deck():
    """4.4 x 5 m of deck plates. Only the top 6 mm show above the floor, so
    the gaps between the plates show the floor itself."""
    m = Model("sector-platform-large", ao=0.0, strength=0)
    m.box("hull-dark", (0, 0.03, 0), (4.4, 0.06, 5))
    for x in (-1, 1):
        m.box("hazard", (x * 2.12, 0.05, 0), (0.1, 0.1, 4.9))
        for z in (-1, 1):
            m.box("hull-dark", (x * 0.99, 0.05, z * 1.24), (1.9, 0.1, 2.36))
            m.box("hull", (x * 0.99, 0.0502, z * 1.24), (1.5, 0.1004, 0.05))
            for cx, cz in ((-0.8, -1.02), (0.8, -1.02), (-0.8, 1.02), (0.8, 1.02)):
                m.tube("hull", (x * 0.99 + cx, 0.0502, z * 1.24 + cz), 0.05, 0.1004, axis="y", sides=6)
    m.fit((2, 0.1, 2))
    return m


def sector_roof():
    """One metre of the low overpass."""
    m = Model("sector-corridor-roof", ao=0.4)
    m.box("hull", (0, 0.15, 0), (4.96, 0.22, 1))
    for x in (-1, 1):
        m.box("cargo", (x * 2.4, 0.15, 0), (0.2, 0.3, 1), bevel=0.02)
        m.box("light", (x * 1.2, 0.035, 0), (0.12, 0.02, 0.9))
    for x in (-1.55, 0, 1.55):
        m.box("hull-dark", (x, 0.275, 0), (1.3, 0.05, 0.86), bevel=0.015)
    m.box("hull-dark", (0, 0.03, 0), (1.6, 0.06, 0.8), bevel=0.01)
    m.fit((1, 0.24142136, 1))
    return m


def sector_crate():
    """A cargo container, 5 x 3.6 x 5 m."""
    m = Model("sector-crate", ao=0.7)
    m.box("cargo", (0, 1.8, 0), (4.7, 3.3, 4.7))
    for x in (-1, 1):
        for z in (-1, 1):
            m.box("hull", (x * 2.36, 1.8, z * 2.36), (0.28, 3.6, 0.28), bevel=0.04)
            m.box("hull-dark", (x * 2.3, 0.2, z * 2.3), (0.4, 0.4, 0.4), bevel=0.04)
            m.box("hull-dark", (x * 2.3, 3.4, z * 2.3), (0.4, 0.4, 0.4), bevel=0.04)
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        for y in (0.14, 3.46):
            m.box("hull", (0, y, 2.38), (4.5, 0.26, 0.22), bevel=0.03)
        for i in range(9):
            x = -1.84 + i * 0.46
            if turn % 2 == 0 and 2 <= i <= 6:
                continue
            m.box("cargo", (x, 1.8, 2.37), (0.22, 3.05, 0.12))
        if turn % 2 == 0:
            # Doors with lock bars.
            m.box("cargo-blue", (0, 1.8, 2.38), (2.1, 3.0, 0.12), bevel=0.03)
            m.box("hull-dark", (0, 1.8, 2.44), (0.05, 3.0, 0.02))
            for x in (-0.7, -0.28, 0.28, 0.7):
                m.tube("hull", (x, 1.8, 2.455), 0.035, 2.9, axis="y", sides=8)
            for x in (-0.49, 0.49):
                m.box("hazard", (x, 1.5, 2.46), (0.34, 0.12, 0.05), bevel=0.01)
                m.box("hull", (x, 2.5, 2.445), (0.3, 0.42, 0.02))
        m.pop()
    m.fit((0.5, 0.5, 0.5))
    return m


def sector_generator():
    """A power plant outside the walls. The game shows it 18 times larger."""
    m = Model("sector-machine-generator", ao=2.5)
    m.box("hull-dark", (0, 0.5, 0), (12.6, 1, 6.8), bevel=0.1)
    m.box("hull", (-1.4, 4, 0), (7.6, 6.2, 5.4), bevel=0.25)
    m.box("hull-dark", (-1.4, 7.3, 0), (6.4, 0.7, 4.2), bevel=0.15)
    for z in (-1, 1):
        for i in range(4):
            m.box("hull-dark", (-4 + i * 1.75, 5.2, z * 2.72), (1.2, 2.4, 0.2), bevel=0.05)
            m.box("light", (-4 + i * 1.75, 6.75, z * 2.72), (1.2, 0.16, 0.12))
        m.box("cargo", (-1.4, 2.9, z * 2.74), (7.0, 0.5, 0.16), bevel=0.05)
    for x in (-3.6, -1.4, 0.8):
        m.tube("hull", (x, 9.8, 0), 0.8, 5, axis="y", r2=0.62, sides=12, hole=0.45)
        m.tube("cargo", (x, 11.3, 0), 0.76, 0.5, axis="y", sides=12)
        m.tube("warm-light", (x, 12.25, 0), 0.68, 0.14, axis="y", sides=12)
    m.tube("hull", (4.4, 4.4, 0), 1.5, 6.8, axis="y", sides=16, bevel=0.35)
    for y in (2.2, 4.4, 6.6):
        m.tube("hull-dark", (4.4, y, 0), 1.6, 0.3, axis="y", sides=16)
    m.tube("light", (4.4, 7.95, 0), 0.5, 0.4, axis="y", sides=12)
    for y in (3.2, 5.4):
        m.tube("cargo", (2.7, y, 0.9), 0.3, 2.2, axis="x", sides=10)
    m.fit((0.7, 0.72, 0.378))
    return m


# -- Foundry and the range --------------------------------------------------
def container(name, mat):
    """A shipping container along X, 6.5 x 2.8 x 2.6 m, doors at +X."""
    m = Model(name, ao=0.5)
    m.box(mat, (0, 1.4, 0), (6.3, 2.6, 2.4))
    for x in (-1, 1):
        for z in (-1, 1):
            m.box(mat, (x * 3.17, 1.4, z * 1.22), (0.16, 2.8, 0.16), bevel=0.02, tint=0.85)
            for y in (0.09, 2.71):
                m.box("yard-steel", (x * 3.15, y, z * 1.2), (0.2, 0.18, 0.2), bevel=0.02)
    for z in (-1, 1):
        for y in (0.08, 2.72):
            m.box(mat, (0, y, z * 1.23), (6.2, 0.16, 0.14), bevel=0.02, tint=0.85)
        for i in range(17):
            m.box(mat, (-2.88 + i * 0.36, 1.4, z * 1.2), (0.17, 2.5, 0.12))
    for y in (0.08, 2.72):
        m.box(mat, (-3.18, y, 0), (0.14, 0.16, 2.3), bevel=0.02, tint=0.85)
        m.box(mat, (3.18, y, 0), (0.14, 0.16, 2.3), bevel=0.02, tint=0.85)
    for i in range(6):
        m.box(mat, (-3.15, 1.4, -0.95 + i * 0.38), (0.12, 2.5, 0.18))
    for i in range(9):
        m.box(mat, (-2.8 + i * 0.7, 2.745, 0), (0.32, 0.06, 2.2))
    for z in (-1, 1):
        m.box(mat, (3.17, 1.4, z * 0.56), (0.1, 2.44, 1.06), bevel=0.02)
        for dz in (0.26, 0.82):
            m.tube("yard-steel", (3.235, 1.4, z * dz), 0.022, 2.4, axis="y", sides=8)
        m.box("steel", (3.24, 1.15, z * 0.44), (0.03, 0.05, 0.4), bevel=0.008)
        m.box("armour", (3.225, 2.0, z * 0.54), (0.01, 0.3, 0.36))
    m.fit((1, 1, 1))
    return m


def yard_crate(name, mat):
    """A reinforced crate, 1.6 x 1.1 x 1.6 m."""
    m = Model(name, ao=0.25)
    m.box(mat, (0, 0.55, 0), (1.46, 1.0, 1.46))
    for x in (-1, 1):
        for z in (-1, 1):
            m.box("yard-steel", (x * 0.74, 0.55, z * 0.74), (0.12, 1.1, 0.12), bevel=0.015)
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        for y in (0.06, 1.04):
            m.box("yard-steel", (0, y, 0.75), (1.4, 0.12, 0.1), bevel=0.015)
        m.box(mat, (0, 0.55, 0.735), (1.0, 0.62, 0.05), bevel=0.02)
        m.box("yard-steel", (0, 0.55, 0.745), (0.1, 0.9, 0.06), bevel=0.01)
        if turn % 2 == 0:
            m.box("polymer", (0, 0.72, 0.775), (0.34, 0.05, 0.05), bevel=0.012)
        m.pop()
    m.box(mat, (0, 1.06, 0), (1.3, 0.06, 1.3), bevel=0.02)
    m.fit((1, 1, 1))
    return m


def pillar():
    m = Model("yard-pillar", ao=0.5)
    m.box("concrete", (0, 1.95, 0), (1.3, 3.8, 1.3), bevel=0.09)
    m.box("concrete", (0, 0.2, 0), (1.5, 0.4, 1.5), bevel=0.05, tint=0.85)
    m.box("concrete", (0, 3.85, 0), (1.5, 0.3, 1.5), bevel=0.05, tint=0.9)
    m.box("hazard", (0, 1.2, 0), (1.34, 0.22, 1.34), bevel=0.05)
    m.box("hazard", (0, 0.75, 0), (1.34, 0.22, 1.34), bevel=0.05)
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        m.box("yard-steel", (0, 2.6, 0.66), (0.5, 0.7, 0.06), bevel=0.02)
        m.box("warm-light", (0, 2.6, 0.695), (0.3, 0.08, 0.02))
        m.pop()
    m.fit((1, 1, 1))
    return m


def barricade():
    """Chest-high plating, 4 x 1.1 x 0.4 m."""
    m = Model("yard-barricade", ao=0.25)
    m.box("yard-steel", (0, 0.06, 0), (4, 0.12, 0.4), bevel=0.02)
    for i in range(4):
        x = -1.5 + i
        m.box("hazard", (x, 0.6, 0), (0.96, 0.96, 0.18), bevel=0.03)
        for s in (-1, 1):
            m.box("polymer", (x, 0.6, s * 0.095), (0.17, 0.9, 0.012), rot=(0, 0, 28))
    for i in range(5):
        x = min(1.93, max(-1.93, -2 + i))
        m.box("yard-steel", (x, 0.55, 0), (0.12, 1.1, 0.28), bevel=0.02)
    m.tube("yard-steel", (0, 1.05, 0), 0.05, 3.9, axis="x", sides=8)
    m.fit((1, 1, 1))
    return m


def yard_deck():
    """A raised steel deck, 10 x 1 x 10 m, with a flat top."""
    m = Model("yard-deck", ao=0.4)
    m.box("yard-steel", (0, 0.48, 0), (9.7, 0.94, 9.7), tint=0.7)
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        m.box("hazard", (0, 0.93, 4.93), (9.98, 0.14, 0.14), bevel=0.02)
        for i in range(8):
            m.box("yard-steel", (-4.37 + i * 1.25, 0.45, 4.88), (1.1, 0.72, 0.14))
            m.tube("polymer", (-4.37 + i * 1.25, 0.45, 4.955), 0.05, 0.04, sides=6)
        m.pop()
    for i in range(4):
        for k in range(4):
            m.box("yard-steel", (-3.63 + i * 2.42, 0.95, -3.63 + k * 2.42), (2.36, 0.1, 2.36), bevel=0.02, tint=0.92 if (i + k) % 2 else 1.0)
    m.fit((1, 1, 1))
    return m


def smokestack():
    """26 m tall, standing outside the yard."""
    m = Model("yard-smokestack", ao=2)
    m.tube("concrete", (0, 1, 0), 3.1, 2, axis="y", r2=2.8, sides=20, bevel=0.15)
    m.tube("yard-steel", (0, 13, 0), 2.5, 24, axis="y", r2=1.9, sides=20)
    for y, r, mat in ((6, 2.45, "concrete"), (12, 2.28, "concrete"), (18, 2.15, "yard-rust"), (20, 2.1, "concrete"), (22, 2.05, "yard-rust")):
        m.tube(mat, (0, y, 0), r, 1.0, axis="y", sides=20, bevel=0.1)
    m.tube("yard-steel", (0, 25.2, 0), 2.35, 1.4, axis="y", sides=20, hole=1.8, bevel=0.1)
    m.tube("warm-light", (0, 24.6, 0), 2.4, 0.25, axis="y", sides=20)
    for turn in (0, 90, 180, 270):
        m.push(rot=(0, turn, 0))
        for x in (-0.3, 0.3):
            m.box("polymer", (x, 12.5, 2.4), (0.08, 23, 0.1), rot=(-1.4, 0, 0))
        m.pop()
    return m


# -- Skyreach and Timberline ------------------------------------------------
def grass_block(name, size, layers):
    """A stone block with a turf cap whose top is flat, for walking on."""
    m = Model(name, ao=0.5, strength=0.6, seed=4)
    w, h = size
    for y, dh, mat, inset in layers:
        n = max(2, round(w / 1.75))
        step = (w - inset * 2) / n
        for i in range(n):
            for side in range(4):
                m.push(rot=(0, 90 * side, 0))
                x = -w / 2 + inset + step * (i + 0.5)
                out = m.rng.uniform(0, 0.05)
                m.box(mat, (x, y + dh / 2, w / 2 - inset - 0.2 - out), (step * 0.985, dh * 0.97, 0.4), bevel=0.035, tint=m.rng.uniform(0.82, 1.06))
                m.pop()
    m.box("stone-dark", (0, h * 0.4, 0), (w - 0.35, h * 0.8, w - 0.35))
    return m


def turf(m, w, y, thick, cells):
    """The grass on top: exactly flat, with patches of lighter and darker."""
    from mathutils import Vector, noise
    half = w / 2 - 0.05
    pts, faces = [], []
    for j in range(cells + 1):
        for i in range(cells + 1):
            pts.append((-half + 2 * half * i / cells, y, -half + 2 * half * j / cells))
    n = cells + 1
    for j in range(cells):
        for i in range(cells):
            a = j * n + i
            faces.append((a, a + n, a + n + 1, a + 1))
    edge = [i for i in range(n)] + [n * k + cells for k in range(1, n)] + [n * cells + i for i in range(cells - 1, -1, -1)] + [n * k for k in range(cells - 1, 0, -1)]
    rim, low = [], []
    for k, i in enumerate(edge):
        x, _, z = pts[i]
        o = (0.05 / half) + 1
        rim.append(len(pts))
        pts.append((x * o, y - 0.05, z * o))
        low.append(len(pts))
        pts.append((x * o, y - thick * (0.65 + 0.35 * ((k * 7) % 5) / 4), z * o))
    for k in range(len(edge)):
        q = (k + 1) % len(edge)
        faces.append((edge[k], edge[q], rim[q], rim[k]))
        faces.append((rim[k], rim[q], low[q], low[k]))

    def tint(p):
        v = 1 - 0.2 * max(0, noise.noise(Vector((p.x * 0.55, 3.1, p.z * 0.55)))) - 0.1 * abs(noise.noise(Vector((p.x * 2, 9, p.z * 2))))
        return (v, v, v * 0.92)

    import bmesh
    bm = bmesh.new()
    vs = [bm.verts.new(p) for p in pts]
    for f in faces:
        bm.faces.new([vs[i] for i in f])
    m._add(bm, "grass", tint=tint)


def platform_large():
    m = grass_block("platform-large-grass", (10.4, 1.0), [(0, 0.45, "stone-dark", 0.05), (0.45, 0.4, "stone", 0.09)])
    turf(m, 10.4, 1.0, 0.24, 9)
    m.fit((5.2, 0.5, 5.2))
    return m


def ground():
    """The arena floor: the turf of `platform_large` alone, since nobody sees
    the rest of it and there are 36."""
    m = Model("ground-tile", ao=0, strength=0)
    turf(m, 10.4, 1.0, 0.24, 6)
    m.box("grass", (0, 0.4, 0), (10, 0.8, 10))
    m.fit((5.2, 0.5, 5.2))
    return m


def platform():
    m = grass_block("platform", (4.4, 1.0), [(0, 0.45, "stone", 0.04), (0.45, 0.37, "stone", 0.1)])
    m.box("stone", (0, 0.91, 0), (4.4, 0.18, 4.4), bevel=0.04)
    turf(m, 3.9, 1.03, 0.1, 5)
    m.fit((2.2, 0.5, 2.2))
    return m


def bricks(m, w, d, base, h, rows, per_row):
    """Courses of rough stone blocks, offset like real brickwork."""
    row = h / rows
    for r in range(rows):
        shift = 0.5 if r % 2 else 0
        xs = [0] + [(i + 1 - shift) / per_row for i in range(per_row)]
        xs = sorted({min(1, max(0, x)) for x in xs} | {1})
        for a, b in zip(xs, xs[1:]):
            if b - a < 0.02:
                continue
            inset = m.rng.uniform(0, 0.05)
            m.box(
                "stone" if m.rng.random() < 0.8 else "stone-dark",
                (((a + b) / 2 - 0.5) * w, base + row * (r + 0.5), 0),
                ((b - a) * w - 0.02, row - 0.02, d - inset * 2),
                bevel=0.03, tint=m.rng.uniform(0.84, 1.05),
            )
    m.box("stone-dark", (0, base + h / 2, 0), (w - 0.12, h - 0.02, d - 0.16), tint=0.55)


def wall_high():
    m = Model("wall-high", ao=0.45, seed=11)
    m.box("stone-dark", (0, 0.2, 0), (3.0, 0.4, 1.4), bevel=0.05)
    bricks(m, 2.96, 1.16, 0.4, 2.6, 5, 3)
    m.box("stone", (0, 3.12, 0), (3.0, 0.26, 1.4), bevel=0.06)
    for x in (-1, 0, 1):
        m.box("stone", (x * 1.12, 3.32, 0), (0.62, 0.16, 1.2), bevel=0.05, tint=0.93)
    m.fit((1.5, 1.7, 0.7))
    return m


def wall_low():
    m = Model("wall-low", ao=0.4, seed=21)
    m.box("stone-dark", (0, 0.13, 0), (4.4, 0.26, 1.4), bevel=0.04)
    bricks(m, 4.3, 1.14, 0.26, 1.06, 3, 5)
    m.box("stone", (-1.1, 1.46, 0), (2.18, 0.28, 1.36), bevel=0.05)
    m.box("stone", (1.1, 1.455, 0), (2.18, 0.27, 1.34), bevel=0.05, tint=0.92)
    m.fit((2.2, 0.8, 0.7))
    return m


def tuft(name, blades, height, spread, seed):
    m = Model(name, ao=0.1, strength=0.5, seed=seed)
    for i in range(blades):
        a = i * 2.4 + m.rng.uniform(-0.3, 0.3)
        r = spread * math.sqrt((i + 0.5) / blades)
        h = height * m.rng.uniform(0.6, 1)
        w = m.rng.uniform(0.014, 0.02)
        lean = m.rng.uniform(0.05, 0.13)
        x, z = math.cos(a) * r * 0.5, math.sin(a) * r * 0.5
        dx, dz = math.cos(a), math.sin(a)
        px, pz = -dz * w, dx * w
        pts = [(x - px, 0, z - pz), (x + px, 0, z + pz),
               (x + dx * lean * 0.35 + px * 0.8, h * 0.55, z + dz * lean * 0.35 + pz * 0.8),
               (x + dx * lean * 0.35 - px * 0.8, h * 0.55, z + dz * lean * 0.35 - pz * 0.8),
               (x + dx * lean, h, z + dz * lean)]
        m.mesh("blade", pts, [(0, 1, 2, 3), (3, 2, 4)], flat=True, tint=lambda p, h=h: 0.62 + 0.38 * min(1, p.y / h))
    return m


def cloud():
    m = Model("cloud", ao=1.5, strength=0.12, seed=8)
    for x, y, z, s in [(0, 1.3, 0, 4.6), (-2.6, 1.0, 0.5, 3.4), (2.7, 1.1, -0.3, 3.7), (-4.1, 0.7, -0.2, 2.1), (4.3, 0.75, 0.4, 2.2), (0.9, 1.0, 1.7, 3.2), (-1.0, 1.0, -1.7, 3.2)]:
        m.ball("cloud", (x, y, z), (s, s * 0.8, s * 0.85), detail=2, floor=-0.3)
    m.fit((1, 1, 1))
    return m


def trunk(m, r, top, height, lean=0.0, sides=9):
    """A trunk that flares into roots at the ground."""
    m.tube("bark", (0, height / 2, 0), r, height, axis="y", r2=top, sides=sides, flat=True, rot=(lean, 0, 0))
    for i in range(5):
        a = i * 72 + 20
        m.push(rot=(0, a, 0))
        m.tube("bark", (0, r * 0.45, r * 0.95), r * 0.42, r * 2.1, r2=r * 0.12, sides=6, rot=(28, 0, 0), flat=True)
        m.pop()


def tree():
    m = Model("skyreach-tree", ao=0.5, strength=0.65, seed=5)
    trunk(m, 0.12, 0.07, 1.0)
    for a, tilt, l in ((30, 48, 0.5), (160, 42, 0.55), (275, 52, 0.45)):
        m.push((0, 0.72, 0), (0, a, 0))
        m.tube("bark", (0, l * 0.33, l * 0.3), 0.042, l, axis="y", r2=0.02, sides=6, rot=(tilt, 0, 0), flat=True)
        m.pop()
    for x, y, z, s in [(0, 1.5, 0, 0.86), (0.27, 1.2, 0.18, 0.62), (-0.28, 1.24, 0.12, 0.6), (0.02, 1.2, -0.3, 0.62), (0.12, 1.72, -0.06, 0.55)]:
        t = m.rng.uniform(0.86, 1.05)
        m.ball("leaf", (x, y, z), (s, s * 0.86, s), detail=2, rough=0.3, freq=2.2, flat=True, tint=lambda p, t=t: t * (0.86 + 0.3 * p.y))
    return m


def pine():
    m = Model("skyreach-pine", ao=0.45, strength=0.75, seed=6)
    trunk(m, 0.1, 0.05, 1.2)
    # Skirts of drooping branches, each a jagged cone.
    tiers = [(0.5, 0.5, 0.55), (0.78, 0.43, 0.52), (1.05, 0.35, 0.48), (1.3, 0.27, 0.42), (1.53, 0.18, 0.46)]
    for k, (y, r, h) in enumerate(tiers):
        n = 14
        pts = [(0, y + h, 0)]
        for i in range(n):
            a = math.tau * i / n + k * 0.7
            jag = 1.0 if i % 2 else 0.74
            rr = r * jag * m.rng.uniform(0.93, 1.05)
            pts.append((math.cos(a) * rr, y + (0 if i % 2 else 0.07), math.sin(a) * rr))
        pts.append((0, y + h * 0.25, 0))
        faces = [(0, 1 + i, 1 + (i + 1) % n) for i in range(n)] + [(n + 1, 1 + (i + 1) % n, 1 + i) for i in range(n)]
        m.mesh("needle", pts, faces, flat=True, tint=lambda p, y=y, k=k: 0.78 + 0.05 * k + 0.25 * max(0, min(1, (p.x * p.x + p.z * p.z) * 6)))
    return m


def rocks():
    """A boulder filling its collision box, with smaller ones leaning on it."""
    m = Model("skyreach-rocks", ao=0.8, seed=13)
    m.rock("rock", (0, 1.0, 0), (2.95, 2.0, 2.4), cuts=3, rough=0.3, freq=1.5, square=0.6)
    m.rock("rock", (1.05, 0.42, 0.8), (0.9, 0.86, 0.84), cuts=1, rough=0.3, freq=1.8, square=0.5, tint=0.88)
    m.rock("rock", (-1.05, 0.36, 0.86), (0.8, 0.74, 0.68), cuts=1, rough=0.3, freq=1.8, square=0.5, tint=0.94)
    m.rock("rock", (-0.95, 0.5, -0.84), (0.92, 1.02, 0.7), cuts=1, rough=0.3, freq=1.8, square=0.5, tint=0.9)
    m.fit((0.654, 0.4, 0.661))
    return m


def cliff():
    """A 9 m stretch of cliff: grass on top, layered rock below."""
    m = Model("skyreach-cliff", ao=1.6, seed=17)
    layers = [(0, 2.6, 0.0), (2.5, 2.2, 0.25), (4.6, 2.0, 0.1), (6.4, 1.3, 0.4)]
    for y, h, inset in layers:
        m.rock("cliff", (0, y + h / 2, 0), (9.0, h, 6 - inset * 2), cuts=2, rough=0.16, freq=2.2, square=1.0,
               keep=lambda c: abs(c.x) > 0.49, tint=m.rng.uniform(0.86, 1.04))
    # Tall buttresses, and scree at the foot so no gap shows there. Only on
    # the side the arenas see (-Z).
    for z in (-1,):
        x = -4.6
        while x < 4.2:
            w, h = m.rng.uniform(1.7, 3.2), m.rng.uniform(1.6, 7.0)
            m.rock("cliff", (x + w / 2, h / 2 - 0.1, z * 2.45), (w, h, 1.3), cuts=2, rough=0.24, freq=1.1, square=0.7, rot=(0, 0, m.rng.uniform(-4, 4)), tint=m.rng.uniform(0.78, 1.04))
            x += w * m.rng.uniform(0.6, 0.85)
        for i in range(8):
            s = m.rng.uniform(0.5, 1.0)
            m.rock("cliff", (-4 + i * 1.14, s * 0.3, z * 2.85), (s * 1.3, s, 0.5), cuts=1, rough=0.3, square=0.5, tint=m.rng.uniform(0.7, 0.95))
    m.box("soil", (0, 0.12, 0), (9, 0.24, 6.3))
    # Nothing past the sides, or neighbouring cliffs would not meet.
    for v in m.verts:
        v.x, v.y, v.z = max(-4.5, min(4.5, v.x)), max(0, v.y), max(-3.15, min(3.15, v.z))
    m.box("soil", (0, 7.55, 0), (9, 0.35, 5.7), bevel=0.05)
    m.box("grass", (0, 7.84, 0), (9, 0.32, 6), bevel=0.1)
    for i in range(9):
        for z in (-1, 1):
            m.box("grass", (-4 + i, 7.66, z * 2.93), (0.98, m.rng.uniform(0.3, 0.75), 0.14), bevel=0.04, tint=0.92)
    m.fit((1, 1, 1))
    return m


def log():
    """A fallen trunk along X, filling a 6 x 0.8 x 1 m box."""
    m = Model("log", ao=0.3, seed=3)
    m.tube("bark", (0, 0.4, 0), 0.42, 5.94, axis="x", sides=12, flat=True)
    for i in range(12):
        a = math.tau * (i + 0.5) / 12
        m.box("bark", (m.rng.uniform(-0.3, 0.3), 0.4 + math.sin(a) * 0.405, math.cos(a) * 0.405), (5.2, 0.05, 0.1), rot=(-math.degrees(a) + 90, 0, 0), bevel=0.015, tint=0.75)
    for s in (-1, 1):
        m.tube("cut-wood", (s * 2.96, 0.4, 0), 0.37, 0.08, axis="x", sides=12)
        m.tube("bark", (s * 2.995, 0.4, 0), 0.2, 0.02, axis="x", sides=12, tint=1.3)
        m.tube("cut-wood", (s * 2.999, 0.4, 0), 0.16, 0.022, axis="x", sides=12)
    m.tube("bark", (1.1, 0.62, 0.32), 0.09, 0.4, axis="y", r2=0.07, sides=7, rot=(55, 0, 0), flat=True)
    m.tube("bark", (-1.6, 0.6, -0.32), 0.08, 0.4, axis="y", r2=0.06, sides=7, rot=(-55, 0, 0), flat=True)
    m.fit((1, 1, 1))
    return m


def stone_block():
    """Rough stone whose top is flat, for the ridges and the outcrop."""
    m = Model("stone-block", ao=0.6, seed=9)
    m.rock("rock", (0, 0.5, 0), (4, 1, 4), cuts=5, rough=0.13, freq=3.2, square=1.0, keep=lambda c: c.y > 0.49 and max(abs(c.x), abs(c.z)) < 0.45)
    m.fit((1, 1, 1))
    return m


# -- Things that float ------------------------------------------------------
def drone():
    m = Model("enemy-flying", ao=0.12)
    m.ball("armour", (0, 0.28, 0), (0.3, 0.2, 0.36), detail=3)
    m.tube("armour-dark", (0, 0.285, 0), 0.158, 0.03, axis="y", sides=18, bevel=0.005)
    m.ball("polymer", (0, 0.24, 0.13), (0.15, 0.13, 0.13), detail=2)
    m.tube("visor", (0, 0.24, 0.193), 0.034, 0.012, sides=14, bevel=0.002)
    for x in (-1, 1):
        for z in (-1, 1):
            m.box("armour-dark", (x * 0.15, 0.3, z * 0.13), (0.17, 0.024, 0.036), rot=(0, x * z * -38, 0), bevel=0.005)
            c = (x * 0.225, 0.31, z * 0.2)
            m.tube("gunmetal", c, 0.024, 0.05, axis="y", sides=10, bevel=0.003)
            for k in range(16):
                a = math.tau * k / 16
                m.box("accent" if k % 4 == 0 else "armour", (c[0] + math.cos(a) * 0.095, c[1] + 0.012, c[2] + math.sin(a) * 0.095), (0.012, 0.03, 0.041), rot=(0, -math.degrees(a), 0))
            m.box("polymer", (c[0], c[1] + 0.03, c[2]), (0.17, 0.004, 0.018), rot=(0, 35 * x * z, 0))
            m.box("polymer", (c[0], c[1] + 0.03, c[2]), (0.17, 0.004, 0.018), rot=(0, 35 * x * z + 90, 0))
    for x in (-1, 1):
        m.tube("gunmetal", (x * 0.05, 0.165, 0.1), 0.013, 0.2, sides=8, hole=0.007)
        m.box("armour-dark", (x * 0.05, 0.19, 0.03), (0.034, 0.05, 0.09), bevel=0.006)
    m.tube("polymer", (0, 0.43, -0.07), 0.004, 0.12, axis="y", sides=6)
    m.ball("warm-light", (0, 0.495, -0.07), (0.022, 0.022, 0.022), detail=1)
    return m


def supply(kind):
    """0.62 x 0.42 x 0.62 m, centred on the origin."""
    m = Model(f"supply-{kind}", ao=0.1)
    if kind == "health":
        m.box("med", (0, 0, 0), (0.6, 0.36, 0.52), bevel=0.04, segments=2)
        m.box("med-green", (0, 0.03, 0), (0.612, 0.05, 0.532), bevel=0.01)
        for x in (-0.31, 0.31):
            m.box("armour-dark", (x, 0.03, 0), (0.02, 0.12, 0.16), bevel=0.006)
        for size in ((0.3, 0.03, 0.1), (0.1, 0.0302, 0.3)):
            m.box("med-green", (0, 0.182, 0), size, bevel=0.005)
        for s in (-1, 1):
            for size in ((0.2, 0.066, 0.02), (0.066, 0.2, 0.0202)):
                m.box("med-green", (0, -0.03, s * 0.263), size, bevel=0.003)
            m.box("steel", (0, 0.05, s * 0.272), (0.08, 0.05, 0.02), bevel=0.004)
        m.tube("armour-dark", (0, 0.2, 0.2), 0.012, 0.2, axis="x", sides=8)
        for x in (-0.1, 0.1):
            m.box("armour-dark", (x, 0.188, 0.2), (0.022, 0.036, 0.03), bevel=0.003)
    else:
        m.box("ammo", (0, -0.03, 0), (0.6, 0.34, 0.5), bevel=0.02)
        m.box("ammo", (0, 0.15, 0), (0.62, 0.06, 0.53), bevel=0.015, tint=0.85)
        for x in (-0.2, 0.2):
            m.box("gunmetal", (x, 0.0, 0), (0.05, 0.38, 0.54), bevel=0.008)
        for s in (-1, 1):
            m.box("ammo-glow", (0, -0.03, s * 0.252), (0.24, 0.05, 0.012), bevel=0.003)
            m.box("steel", (0, 0.11, s * 0.268), (0.07, 0.09, 0.02), bevel=0.004)
            for i in range(3):
                m.tube("ammo-glow", (-0.06 + i * 0.06, -0.11, s * 0.252), 0.014, 0.05, axis="y", sides=8)
                m.tube("ammo-glow", (-0.06 + i * 0.06, -0.075, s * 0.252), 0.014, 0.025, r2=0.003, axis="y", sides=8)
            m.box("gunmetal", (s * 0.315, 0.0, 0), (0.02, 0.05, 0.2), bevel=0.005)
        # Rounds standing in the lid.
        for i in range(5):
            m.tube("brass", (-0.12 + i * 0.06, 0.19, 0), 0.02, 0.05, axis="y", sides=10)
            m.tube("ammo-glow", (-0.12 + i * 0.06, 0.225, 0), 0.019, 0.03, axis="y", r2=0.005, sides=10)
    return m


def all_models():
    return [
        sector_wall(), sector_deck(), sector_roof(), sector_crate(), sector_generator(),
        container("container-rust", "yard-rust"), container("container-teal", "yard-teal"),
        yard_crate("crate-rust", "yard-rust"), yard_crate("crate-teal", "yard-teal"), yard_crate("crate-hazard", "hazard"),
        pillar(), barricade(), yard_deck(), smokestack(),
        platform_large(), ground(), platform(), wall_high(), wall_low(),
        tuft("grass", 16, 0.31, 0.3, 2), tuft("grass-small", 9, 0.24, 0.16, 7),
        cloud(), tree(), pine(), rocks(), cliff(), log(), stone_block(),
        drone(), supply("health"), supply("ammo"),
    ]
