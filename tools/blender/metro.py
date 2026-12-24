"""Metro: the subway station under Downtown. Modelled in metres at the size of
the box each piece stands for in `net/src/arena.rs`, then fitted to a unit
cube."""
from downtown import glyphs
from kit import Model


def train():
    """A subway car along X, 12 x 3.4 x 2.8 m."""
    m = Model("metro-train", ao=0.5, seed=3)
    m.box("train", (0, 1.95, 0), (11.8, 2.5, 2.7), bevel=0.16, segments=2)
    m.box("steel", (0, 3.24, 0), (11.2, 0.3, 2.3), bevel=0.08, tint=0.7)
    m.box("polymer", (0, 0.62, 0), (11.4, 0.3, 2.4), bevel=0.04)
    for x in (-3.4, 0, 3.4):
        m.box("steel", (x, 3.36, 0), (1.9, 0.08, 1.4), bevel=0.02, tint=0.55)
    for z in (-1, 1):
        m.box("metro-line", (0, 1.16, z * 1.345), (11.6, 0.26, 0.04))
        m.box("armour", (0, 0.98, z * 1.345), (11.6, 0.08, 0.04))
        for x in (-4, 0, 4):
            # Double doors with windows.
            for k in (-1, 1):
                m.box("steel", (x + k * 0.42, 1.85, z * 1.35), (0.8, 2.1, 0.06), bevel=0.02, tint=0.85)
                m.box("warm-light", (x + k * 0.42, 2.3, z * 1.375), (0.5, 0.85, 0.04))
            m.box("polymer", (x, 1.85, z * 1.375), (0.05, 2.1, 0.04))
        for x in (-2, 2):
            m.box("city-trim", (x, 2.3, z * 1.345), (2.1, 1.02, 0.05), bevel=0.03)
            for k in (-1, 1):
                m.box("warm-light", (x + k * 0.51, 2.3, z * 1.365), (0.94, 0.86, 0.05))
        m.box("cool-light", (5.35, 2.3, z * 1.36), (0.5, 0.7, 0.04))
        # Bogies.
        for x in (-4.2, 4.2):
            m.box("yard-steel", (x, 0.36, z * 1.02), (2.3, 0.26, 0.24), bevel=0.04)
            for k in (-0.75, 0.75):
                m.tube("gunmetal", (x + k, 0.34, z * 0.86), 0.34, 0.16, sides=16, bevel=0.03)
        for x in (-1.5, 1.5):
            m.box("yard-steel", (x, 0.4, z * 0.8), (1.6, 0.5, 0.7), bevel=0.05, tint=0.8)
    for s in (-1, 1):
        m.box("city-trim", (s * 5.9, 2.25, 0), (0.1, 1.2, 2.1), bevel=0.03)
        for k in (-1, 1):
            m.box("glass", (s * 5.94, 2.3, k * 0.52), (0.08, 0.95, 0.9))
            m.box("warm-light" if s > 0 else "sign-red", (s * 5.94, 1.2, k * 0.95), (0.08, 0.2, 0.36), bevel=0.02)
        m.box("polymer", (s * 5.94, 0.6, 0), (0.12, 0.3, 0.6), bevel=0.04)
        m.push((s * 5.97, 3.0, 0), (0, s * 90, 0))
        glyphs(m, "5 EAST", (0, 0, 0.01), 0.17, "ammo-glow")
        m.pop()
    m.fit((1, 1, 1))
    return m


def platform():
    """A platform along X, 12 x 1 x 4 m: tiles, and a yellow edge."""
    m = Model("metro-platform", ao=0.4, seed=5)
    m.box("concrete", (0, 0.44, 0), (11.9, 0.88, 3.86), tint=0.75)
    m.box("concrete", (0, 0.93, 0), (12, 0.14, 4), bevel=0.02)
    for i in range(12):
        for k in range(4):
            m.box("metro-tile", (-5.5 + i, 0.975, -1.5 + k), (0.97, 0.05, 0.97), bevel=0.008, tint=m.rng.uniform(0.5, 0.62))
    for z in (-1, 1):
        m.box("hazard", (0, 0.99, z * 1.84), (12, 0.02, 0.2))
        for i in range(6):
            m.box("concrete", (-5 + i * 2, 0.4, z * 1.92), (0.3, 0.8, 0.1), bevel=0.02, tint=0.6)
    m.fit((1, 1, 1))
    return m


def steps():
    """A big step to jump onto, 3 x 1 x 2 m: ribbed sides, a yellow edge."""
    m = Model("metro-steps", ao=0.35)
    m.box("concrete", (0, 0.47, 0), (2.9, 0.94, 1.9), tint=0.8)
    m.box("concrete", (0, 0.94, 0), (3, 0.12, 2), bevel=0.02)
    for z in (-1, 1):
        m.box("hazard", (0, 0.985, z * 0.88), (2.96, 0.03, 0.2))
        for i in range(8):
            m.box("concrete", (-1.33 + i * 0.38, 0.44, z * 0.96), (0.2, 0.86, 0.06), bevel=0.01, tint=0.6)
    for x in (-1, 1):
        for i in range(5):
            m.box("concrete", (x * 1.46, 0.44, -0.76 + i * 0.38), (0.06, 0.86, 0.2), bevel=0.01, tint=0.6)
    m.fit((1, 1, 1))
    return m


def pillar():
    """A tiled column, 0.8 x 7 x 0.8 m, with the station's name."""
    m = Model("metro-pillar", ao=0.4)
    m.box("metro-tile", (0, 3.5, 0), (0.7, 7, 0.7), bevel=0.05)
    m.box("city-trim", (0, 0.15, 0), (0.8, 0.3, 0.8), bevel=0.03)
    m.box("city-trim", (0, 6.8, 0), (0.8, 0.4, 0.8), bevel=0.05)
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        m.box("metro-line", (0, 2.9, 0.352), (0.7, 0.5, 0.02))
        glyphs(m, "FIVE", (0, 2.9, 0.37), 0.17, "cool-light")
        for y in (1.2, 2.2, 3.6, 4.6, 5.6):
            m.box("city-trim", (0, y, 0.351), (0.7, 0.02, 0.01), tint=1.5)
        m.pop()
    m.fit((1, 1, 1))
    return m


def bench():
    """A bench along X, 2.2 x 0.5 x 0.7 m."""
    m = Model("metro-bench", ao=0.3)
    for k in range(4):
        m.box("cut-wood", (0, 0.465, -0.255 + k * 0.17), (2.2, 0.07, 0.14), bevel=0.02, tint=0.75)
    for x in (-0.85, 0.85):
        m.box("steel", (x, 0.22, 0), (0.09, 0.44, 0.6), bevel=0.02, tint=0.6)
    m.fit((1, 1, 1))
    return m


def office():
    """The ticket office, 5 x 3.2 x 5 m, with a flat roof to stand on."""
    m = Model("metro-office", ao=0.5, seed=7)
    m.box("metro-tile", (0, 1.55, 0), (4.8, 3.1, 4.8), bevel=0.04)
    m.box("city-trim", (0, 0.15, 0), (4.95, 0.3, 4.95), bevel=0.03)
    m.box("city-trim", (0, 3.08, 0), (5, 0.24, 5), bevel=0.05)
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        m.box("metro-line", (0, 2.62, 2.41), (4.8, 0.5, 0.04))
        glyphs(m, "TICKETS" if turn % 2 == 0 else "EXIT", (0, 2.62, 2.45), 0.28, "warm-light")
        if turn % 2 == 0:
            for x in (-1.25, 1.25):
                m.box("city-trim", (x, 1.55, 2.41), (1.9, 1.2, 0.08), bevel=0.03)
                m.box("warm-light", (x, 1.55, 2.44), (1.7, 1.0, 0.05))
                m.box("city-trim", (x, 1.02, 2.47), (1.9, 0.1, 0.12), bevel=0.02)
                m.box("polymer", (x, 1.25, 2.475), (0.5, 0.36, 0.03))
        else:
            m.box("steel", (0, 1.15, 2.41), (1.1, 2.1, 0.08), bevel=0.02, tint=0.6)
            for x in (-1.6, 1.6):
                m.box("city-trim", (x, 1.4, 2.41), (1.0, 1.4, 0.06), bevel=0.02)
                m.box(m.rng.choice(("tag-paint", "bus", "sign-red")), (x, 1.4, 2.44), (0.86, 1.26, 0.03))
                m.box("armour", (x, 1.12, 2.46), (0.6, 0.14, 0.02))
                m.ball("taxi", (x, 1.62, 2.45), (0.4, 0.4, 0.04), detail=2)
        m.pop()
    m.fit((1, 1, 1))
    return m


def gates():
    """A row of ticket gates along X, 3.6 x 1.1 x 0.6 m."""
    m = Model("metro-gates", ao=0.3)
    for i in range(4):
        x = -1.62 + i * 1.08
        m.box("steel", (x, 0.53, 0), (0.34, 1.06, 0.6), bevel=0.05, tint=0.75)
        m.box("polymer", (x, 1.07, 0), (0.3, 0.05, 0.54), bevel=0.02)
        for z in (-1, 1):
            m.box("med-green" if i % 2 else "sign-red", (x, 0.86, z * 0.3), (0.16, 0.1, 0.03))
    for i in range(3):
        x = -1.08 + i * 1.08
        for y in (0.45, 0.78):
            m.tube("steel", (x, y, 0), 0.03, 0.76, axis="x", sides=8)
    m.fit((1, 1, 1))
    return m


def vending():
    """Two machines side by side along X, 2.6 x 2.1 x 1.1 m."""
    m = Model("metro-vending", ao=0.4, seed=9)
    for i, paint in enumerate(("sign-red", "bus")):
        x = -0.65 + i * 1.3
        m.box("car" if i == 0 else paint, (x, 1.05, 0), (1.24, 2.1, 1.0), bevel=0.05)
        for z in (-1, 1):
            m.box("cool-light", (x - 0.14, 1.2, z * 0.51), (0.8, 1.36, 0.04))
            for r in range(4):
                m.box("city-trim", (x - 0.14, 0.7 + r * 0.33, z * 0.54), (0.8, 0.03, 0.03))
                for c in range(5):
                    mat = m.rng.choice(("sign-red", "taxi", "med-green", "neon-blue", "armour"))
                    m.tube(mat, (x - 0.44 + c * 0.15, 0.82 + r * 0.33, z * 0.535), 0.05, 0.2, axis="y", sides=8)
            m.box("polymer", (x + 0.43, 1.25, z * 0.51), (0.2, 0.5, 0.04), bevel=0.01)
            m.box("ammo-glow", (x + 0.43, 1.4, z * 0.535), (0.14, 0.08, 0.02))
            m.box("polymer", (x - 0.1, 0.3, z * 0.51), (0.7, 0.22, 0.04), bevel=0.02)
    m.fit((1, 1, 1))
    return m


def cart():
    """A track workers' cart along X, 3.4 x 1.2 x 2 m."""
    m = Model("metro-cart", ao=0.3, seed=11)
    m.box("hazard", (0, 0.5, 0), (3.4, 0.2, 1.9), bevel=0.04)
    for x in (-1.1, 1.1):
        for z in (-1, 1):
            m.tube("gunmetal", (x, 0.24, z * 0.72), 0.24, 0.12, sides=14, bevel=0.02)
    m.box("yard-teal", (-0.95, 0.88, -0.1), (1.2, 0.6, 1.3), bevel=0.04)
    m.box("yard-steel", (0.35, 0.8, 0.3), (1.0, 0.42, 0.9), bevel=0.04)
    for k in range(4):
        m.box("steel", (0.75, 0.66 + 0.1 * (k // 2), -0.55 + 0.16 * (k % 2)), (1.7, 0.08, 0.1), tint=0.7)
    m.tube("polymer", (1.3, 1.0, 0.45), 0.24, 0.4, axis="y", sides=14, bevel=0.03)
    m.ball("ammo-glow", (1.3, 1.17, 0.45), (0.2, 0.1, 0.2), detail=2)
    m.fit((1, 1, 1))
    return m


def wall(name, seed, sign=None):
    """A stretch of tiled wall, 10 x 7 x 0.4 m, facing -Z."""
    m = Model(name, ao=0.6, seed=seed)
    m.box("metro-tile", (0, 3.5, 0), (10, 7, 0.2))
    m.box("city-trim", (0, 0.2, -0.12), (10, 0.4, 0.12), bevel=0.02)
    m.box("metro-line", (0, 4.3, -0.11), (10, 0.7, 0.04))
    m.box("city-trim", (0, 6.7, -0.12), (10, 0.6, 0.14), bevel=0.03)
    for i in range(5):
        for k in range(12):
            if m.rng.random() < 0.35:
                m.box("metro-tile", (-4.5 + i * 2 + m.rng.uniform(-0.4, 0.4), 0.7 + (k % 6) * 0.56, -0.105), (0.96, 0.5, 0.012), tint=m.rng.uniform(0.75, 0.9))
    for y in (1.0, 1.9, 2.8, 5.3):
        m.box("city-trim", (0, y, -0.101), (10, 0.02, 0.01), tint=1.6)
    for x in (-5, 5):
        m.box("city-trim", (x, 3.5, -0.1), (0.3, 7, 0.2), bevel=0.03)
    if sign:
        glyphs(m, sign, (0, 4.3, -0.15), 0.42, "cool-light", -1)
        for x, mat in ((-3.2, "tag-paint"), (3.2, "bus")):
            m.box("city-trim", (x, 2.2, -0.12), (1.9, 2.5, 0.08), bevel=0.02)
            m.box(mat, (x, 2.2, -0.16), (1.7, 2.3, 0.04))
            m.box("armour", (x, 1.4, -0.185), (1.3, 0.24, 0.02))
            m.ball("taxi" if x < 0 else "neon-pink", (x, 2.5, -0.17), (0.9, 0.9, 0.06), detail=2)
    m.fit((1, 1, 1))
    return m


def tunnel():
    """The mouth of a track tunnel, 5 x 7 x 0.6 m, facing -Z: darkness with a
    signal beside it."""
    m = Model("metro-tunnel", ao=0.5)
    for x in (-1, 1):
        m.box("concrete", (x * 2.15, 2.4, 0), (0.7, 4.8, 0.6), bevel=0.04)
    m.box("concrete", (0, 5.9, 0), (5, 2.2, 0.6), bevel=0.04)
    m.box("hazard", (0, 4.88, -0.31), (3.6, 0.16, 0.03))
    m.box("void", (0, 2.4, 0.1), (3.6, 4.8, 0.2))
    for d in range(3):
        # Lamps going away into the dark.
        s = 1 - d * 0.28
        for x in (-1, 1):
            m.box("ammo-glow", (x * 1.5 * s, 2.5 + 1.2 * s, -0.01), (0.16 * s, 0.1 * s, 0.02))
    m.box("polymer", (2.15, 2.9, -0.34), (0.3, 0.8, 0.12), bevel=0.03)
    m.tube("med-green", (2.15, 3.1, -0.41), 0.09, 0.03, sides=12)
    m.tube("polymer", (2.15, 2.72, -0.41), 0.09, 0.03, sides=12, tint=2)
    m.fit((1, 1, 1))
    return m


def track():
    """Rails on sleepers along X, 4 x 0.14 x 2.6 m."""
    m = Model("metro-track", ao=0.3, seed=13)
    for i in range(6):
        m.box("bark", (-1.67 + i * 0.667, 0.04, 0), (0.26, 0.08, 2.4), bevel=0.01, tint=m.rng.uniform(0.5, 0.75))
    for z in (-0.72, 0.72):
        m.box("steel", (0, 0.11, z), (4, 0.06, 0.08), tint=0.8)
        m.box("yard-rust", (0, 0.075, z), (4, 0.03, 0.16), tint=0.6)
    m.fit((1, 1, 1))
    return m


def ceiling():
    """A stretch of ceiling, 10 x 0.6 x 10 m: ribs, pipes and strip lights."""
    m = Model("metro-ceiling", ao=0.4)
    m.box("concrete", (0, 0.5, 0), (10, 0.2, 10), tint=0.5)
    for x in (-5, 0, 5):
        m.box("concrete", (x * 0.97, 0.3, 0), (0.5, 0.5, 10), bevel=0.03, tint=0.65)
    for x in (-2.5, 2.5):
        m.box("city-trim", (x, 0.3, 0), (0.5, 0.12, 6.4), bevel=0.03)
        m.box("station-light", (x, 0.23, 0), (0.34, 0.05, 6.1))
    m.tube("yard-teal", (1.0, 0.26, 0), 0.09, 10, sides=8)
    m.tube("steel", (1.3, 0.28, 0), 0.06, 10, sides=8, tint=0.7)
    m.fit((1, 1, 1))
    return m


def all_models():
    return [
        train(), platform(), steps(), pillar(), bench(), office(), gates(), vending(), cart(),
        wall("metro-wall", 2), wall("metro-wall-sign", 4, "FIVE POINTS"), tunnel(), track(), ceiling(),
    ]
