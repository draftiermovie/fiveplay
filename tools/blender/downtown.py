"""Downtown: a city crossroads at night. Modelled in metres at the size of the
box each piece stands for in `net/src/arena.rs`, then fitted to a unit cube."""
from kit import Model


def windows(m, xs, ys, z, size, lit=0.5, blind="glass"):
    """Rows of windows on a wall facing +-Z, some with the lights on."""
    side = 1 if z > 0 else -1
    w, h = size
    for y in ys:
        for x in xs:
            glow = m.rng.random() < lit
            mat = ("warm-light" if m.rng.random() < 0.7 else "cool-light") if glow else blind
            m.box("city-trim", (x, y, z), (w + 0.18, h + 0.18, 0.1), bevel=0.02)
            m.box(mat, (x, y, z + side * 0.05), (w, h, 0.05))


def shop():
    """A corner shop along X, 9 x 3.2 x 5 m, with a flat roof to stand on."""
    m = Model("city-shop", ao=0.6)
    m.box("brick", (0, 1.55, 0), (8.6, 3.1, 4.6), bevel=0.04)
    m.box("city-trim", (0, 0.14, 0), (8.8, 0.28, 4.8), bevel=0.03)
    # The roof: flat, with a low lip that is part of the 3.2 m.
    m.box("city-trim", (0, 3.07, 0), (9, 0.26, 5), bevel=0.05)
    m.box("asphalt", (0, 3.19, 0), (8.5, 0.02, 4.5))
    for z in (-1, 1):
        # Shop windows either side of the door, lit from inside.
        for x in (-2.6, 2.6):
            m.box("city-trim", (x, 1.25, z * 2.3), (2.9, 1.7, 0.12), bevel=0.03)
            m.box("warm-light", (x, 1.25, z * 2.35), (2.66, 1.46, 0.06))
            for i in (-1, 0, 1):
                m.box("city-trim", (x + i * 0.88, 1.25, z * 2.385), (0.06, 1.46, 0.04))
            m.box("polymer", (x, 0.72, z * 2.39), (2.5, 0.34, 0.03), tint=2)
        m.box("city-trim", (0, 1.15, z * 2.31), (1.3, 2.1, 0.12), bevel=0.03)
        m.box("cool-light", (0, 1.2, z * 2.37), (1.02, 1.86, 0.05))
        m.box("city-trim", (0, 1.2, z * 2.4), (0.06, 1.86, 0.04))
        # A striped awning, and the sign over it.
        for i in range(12):
            m.box("sign-red" if i % 2 else "armour", (-3.96 + i * 0.72, 2.28, z * 2.42), (0.71, 0.07, 0.42), rot=(z * 24, 0, 0))
        m.box("polymer", (0, 2.68, z * 2.36), (5.4, 0.46, 0.14), bevel=0.03)
        sign = "neon-pink" if z > 0 else "neon-blue"
        # Letters of light: OPEN 24.
        glyphs(m, "OPEN 24", (0, 2.68, z * 2.45), 0.27, sign, z)
    for x in (-1, 1):
        m.tube("city-trim", (x * 4.36, 1.6, 1.7), 0.07, 2.7, axis="y", sides=8)
        m.box("steel", (x * 4.36, 2.2, -0.6), (0.2, 0.7, 1.0), bevel=0.04, tint=0.6)
        for i in range(4):
            m.box("polymer", (x * 4.47, 1.98 + i * 0.15, -0.6), (0.03, 0.05, 0.86))
    m.fit((1, 1, 1))
    return m


# Five by three dots, enough for a few signs.
FONT = {
    "O": "111101101101111", "P": "111101111100100", "E": "111100111100111", "N": "101111111111101",
    "2": "111001111100111", "4": "101101111001001", "B": "110101110101110", "U": "101101101101111",
    "S": "111100111001111", "T": "111010010010010", "A": "111101111101101", "X": "101101010101101",
    "I": "111010010010111", "H": "101101111101101", "L": "100100100100111", "F": "111100111100100",
    "V": "101101101101010", "C": "111100100100111", "K": "101101110101101", "5": "111100111001111", " ": "0" * 15,
}


def glyphs(m, text, at, height, mat, side=1):
    """Writes `text` in small lit tiles, readable from the `side` Z side."""
    d = height / 5
    x0 = -(len(text) * 4 - 1) * d / 2 + d / 2
    for n, letter in enumerate(text):
        for row in range(5):
            line = FONT[letter][row * 3:row * 3 + 3]
            col = 0
            while col < 3:
                run = 0
                while col + run < 3 and line[col + run] == "1":
                    run += 1
                if run:
                    x = x0 + (n * 4 + col + (run - 1) / 2) * d
                    m.box(mat, (at[0] + side * x, at[1] + (2 - row) * d, at[2]), (d * run, d, 0.04))
                col += max(run, 1)


def tower():
    """The foot of an apartment block, 7 x 9 x 7 m."""
    m = Model("city-tower", ao=0.7, seed=4)
    m.box("facade", (0, 4.4, 0), (6.6, 8.8, 6.6), bevel=0.05)
    m.box("city-trim", (0, 0.3, 0), (6.9, 0.6, 6.9), bevel=0.05)
    m.box("city-trim", (0, 3.0, 0), (6.95, 0.24, 6.95), bevel=0.04)
    m.box("city-trim", (0, 8.8, 0), (7, 0.4, 7), bevel=0.06)
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        for x in (-3.2, 3.2):
            m.box("city-trim", (x, 4.5, 3.28), (0.36, 8.6, 0.24), bevel=0.04)
        windows(m, (-2, 0, 2), (4.3, 5.9, 7.5), 3.3, (1.1, 1.0), lit=0.45)
        for y in (3.72, 5.32, 6.92):
            for x in (-2, 0, 2):
                m.box("city-trim", (x, y, 3.38), (1.5, 0.08, 0.2), bevel=0.02)
        if turn % 2:
            # A shutter with a tag sprayed on.
            m.box("steel", (0, 1.5, 3.32), (4.4, 2.2, 0.1), tint=0.5)
            for i in range(9):
                m.box("steel", (0, 0.6 + i * 0.24, 3.38), (4.3, 0.17, 0.04), bevel=0.02, tint=0.62)
            glyphs(m, "FIVE", (0.2, 1.45, 3.4), 0.95, "tag-paint")
        else:
            m.box("city-trim", (0, 1.5, 3.32), (2.2, 2.3, 0.12), bevel=0.04)
            m.box("warm-light", (0, 1.4, 3.38), (1.8, 1.9, 0.06))
            m.box("city-trim", (0, 1.4, 3.42), (0.1, 1.9, 0.06))
            m.box("city-trim", (0, 2.74, 3.34), (3, 0.14, 0.3), bevel=0.03)
            for x in (-2.1, 2.1):
                m.box("cool-light", (x, 1.8, 3.36), (0.16, 0.7, 0.14), bevel=0.03)
        m.pop()
    m.fit((1, 1, 1))
    return m


def car(name, paint, taxi=False):
    """A saloon car along X, 4.4 x 1.5 x 2 m, nose at +X."""
    m = Model(name, ao=0.35)
    m.box(paint, (0, 0.62, 0), (4.3, 0.5, 1.84), bevel=0.13, segments=2)
    m.box(paint, (1.35, 0.82, 0), (1.5, 0.2, 1.7), bevel=0.08, segments=2)
    m.box(paint, (-1.6, 0.86, 0), (1.0, 0.22, 1.7), bevel=0.08, segments=2)
    # The cabin: glass, with a painted roof on pillars.
    m.box("glass", (-0.25, 1.1, 0), (2.3, 0.52, 1.6), top=(0.68, 0.86), bevel=0.05)
    m.box(paint, (-0.25, 1.37, 0), (1.62, 0.1, 1.42), bevel=0.04, segments=2)
    for z in (-1, 1):
        m.box(paint, (-0.2, 1.1, z * 0.745), (0.1, 0.52, 0.06), rot=(z * -12, 0, 0))
        m.box("polymer", (0, 0.42, z * 0.9), (2.0, 0.14, 0.08), bevel=0.02)
        m.box("polymer", (0.72, 1.0, z * 0.96), (0.16, 0.12, 0.14), bevel=0.03)
        for x in (-0.75, 0.25):
            m.box("steel", (x, 0.76, z * 0.93), (0.2, 0.035, 0.03), bevel=0.008)
        for x in (-1.38, 1.38):
            m.tube("polymer", (x, 0.34, z * 0.84), 0.34, 0.24, axis="x", sides=16, rot=(0, 90, 0), bevel=0.03)
            m.tube("steel", (x, 0.34, z * 0.955), 0.2, 0.03, axis="x", sides=10, rot=(0, 90, 0))
        m.box("warm-light", (2.12, 0.68, z * 0.62), (0.1, 0.17, 0.42), bevel=0.03)
        m.box("sign-red", (-2.12, 0.7, z * 0.62), (0.1, 0.16, 0.42), bevel=0.03)
    m.box("polymer", (2.13, 0.45, 0), (0.1, 0.22, 1.2), bevel=0.03)
    m.box("armour", (-2.14, 0.5, 0), (0.05, 0.14, 0.46))
    if taxi:
        for z in (-1, 1):
            for i in range(10):
                m.box("polymer" if i % 2 else "armour", (-0.9 + i * 0.2, 0.6, z * 0.925), (0.2, 0.09, 0.02))
        m.box("warm-light", (-0.25, 1.46, 0), (0.3, 0.12, 0.66), bevel=0.03)
    m.fit((1, 1, 1))
    return m


def bus():
    """A city bus along X, 9 x 2.8 x 2.6 m."""
    m = Model("city-bus", ao=0.5, seed=2)
    m.box("bus", (0, 1.52, 0), (8.96, 2.4, 2.46), bevel=0.14, segments=2)
    m.box("armour", (0, 2.72, 0), (8.5, 0.16, 2.3), bevel=0.05)
    m.box("steel", (-2.2, 2.74, 0), (2.4, 0.12, 1.4), bevel=0.03, tint=0.6)
    for z in (-1, 1):
        m.box("armour", (0, 0.95, z * 1.235), (8.7, 0.16, 0.04))
        for i in range(6):
            x = -3.6 + i * 1.32
            m.box("city-trim", (x, 1.9, z * 1.23), (1.22, 1.0, 0.05), bevel=0.03)
            m.box("cool-light" if i in (1, 2, 4) else "glass", (x, 1.9, z * 1.25), (1.08, 0.86, 0.05))
        m.box("city-trim", (3.95, 1.48, z * 1.23), (0.8, 2.0, 0.05), bevel=0.03)
        m.box("glass", (3.95, 1.5, z * 1.25), (0.66, 1.8, 0.05))
        for x in (-2.7, 2.7):
            m.tube("polymer", (x, 0.46, z * 1.08), 0.46, 0.3, axis="x", sides=18, rot=(0, 90, 0), bevel=0.04)
            m.tube("steel", (x, 0.46, z * 1.235), 0.26, 0.03, axis="x", sides=10, rot=(0, 90, 0))
        for x, mat in ((4.45, "warm-light"), (-4.45, "sign-red")):
            m.box(mat, (x, 0.75, z * 0.9), (0.08, 0.22, 0.4), bevel=0.03)
    m.box("glass", (4.46, 1.75, 0), (0.06, 1.2, 2.1), bevel=0.02)
    m.box("glass", (-4.46, 1.95, 0), (0.06, 0.8, 1.9), bevel=0.02)
    m.box("polymer", (4.46, 2.52, 0), (0.06, 0.3, 1.7))
    m.push((4.47, 2.52, 0), (0, 90, 0))
    glyphs(m, "5 EAST", (0, 0, 0.02), 0.2, "ammo-glow")
    m.pop()
    m.fit((1, 1, 1))
    return m


def dumpster():
    """A rubbish container along X, 2.2 x 1.1 x 1.4 m, closed."""
    m = Model("city-dumpster", ao=0.3)
    m.box("yard-teal", (0, 0.54, 0), (2.06, 0.84, 1.22), top=(1.04, 1.06), bevel=0.03)
    for i in range(5):
        for z in (-1, 1):
            m.box("yard-teal", (-0.8 + i * 0.4, 0.54, z * 0.64), (0.09, 0.78, 0.06), bevel=0.015, tint=0.8)
    m.box("polymer", (0, 1.02, 0), (2.18, 0.12, 1.36), bevel=0.03, tint=1.5)
    m.box("polymer", (0, 1.085, 0), (0.05, 0.03, 1.36))
    for x in (-1, 1):
        m.box("steel", (x * 1.06, 0.74, 0), (0.08, 0.1, 1.0), bevel=0.02, tint=0.7)
        for z in (-0.5, 0.5):
            m.tube("polymer", (x * 0.85, 0.09, z), 0.09, 0.08, axis="x", sides=10)
    m.fit((1, 1, 1))
    return m


def barrier():
    """A concrete road barrier along X, 3.4 x 1.1 x 0.8 m."""
    m = Model("city-barrier", ao=0.3)
    m.box("concrete", (0, 0.16, 0), (3.36, 0.32, 0.78), bevel=0.03)
    m.box("concrete", (0, 0.68, 0), (3.36, 0.8, 0.62), top=(1, 0.5), bevel=0.03, tint=1.1)
    for z in (-1, 1):
        for i in range(5):
            m.box("hazard", (-1.35 + i * 0.68, 0.17, z * 0.392), (0.34, 0.2, 0.012))
    for x in (-1.4, 1.4):
        m.tube("ammo-glow", (x, 1.08, 0), 0.07, 0.1, axis="y", sides=8)
    m.fit((1, 1, 1))
    return m


def planter():
    """A stone planter with a hedge: 2 x 1 x 2 m."""
    m = Model("city-planter", ao=0.4, seed=6)
    m.box("paving", (0, 0.24, 0), (1.94, 0.48, 1.94), bevel=0.05, tint=1.2)
    m.box("paving", (0, 0.46, 0), (2, 0.1, 2), bevel=0.03, tint=1.4)
    m.rock("leaf", (0, 0.72, 0), (1.76, 0.54, 1.76), cuts=5, rough=0.12, square=0.9, flat=True)
    m.fit((1, 1, 1))
    return m


def kiosk():
    """A news stand along X, 2.6 x 2.6 x 2 m."""
    m = Model("city-kiosk", ao=0.4, seed=8)
    m.box("yard-teal", (0, 1.15, 0), (2.4, 2.3, 1.7), bevel=0.04)
    m.box("yard-teal", (0, 2.42, 0), (2.6, 0.2, 2), bevel=0.05, tint=0.8)
    m.box("yard-teal", (0, 2.55, 0), (1.9, 0.1, 1.3), bevel=0.03, tint=0.8)
    for z in (-1, 1):
        m.box("warm-light", (0, 1.62, z * 0.86), (2.0, 0.7, 0.04))
        m.box("city-trim", (0, 1.2, z * 0.92), (2.2, 0.08, 0.16), bevel=0.02)
        for i in range(7):
            for y in (0.42, 0.85):
                mat = m.rng.choice(("sign-red", "taxi", "bus", "armour", "neon-blue"))
                m.box(mat, (-0.9 + i * 0.3, y, z * 0.875), (0.23, 0.32, 0.03))
        glyphs(m, "NEXT", (0, 2.13, z * 0.9), 0.22, "neon-blue", z)
    m.fit((1, 1, 1))
    return m


def plaza():
    """The square in the middle, 12 x 0.4 x 12 m: one step up."""
    m = Model("city-plaza", ao=0.4, seed=3)
    m.box("paving", (0, 0.18, 0), (11.8, 0.36, 11.8), tint=0.8)
    for i in range(6):
        for k in range(6):
            m.box("paving", (-4.95 + i * 1.98, 0.35, -4.95 + k * 1.98), (1.94, 0.1, 1.94), bevel=0.015, tint=m.rng.uniform(1.0, 1.35))
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        m.box("city-trim", (0, 0.33, 5.94), (12, 0.14, 0.12), bevel=0.02, tint=1.6)
        for x in (-4.4, -2.2, 0, 2.2, 4.4):
            m.box("cool-light", (x, 0.2, 5.92), (0.7, 0.06, 0.06))
        m.pop()
    m.fit((1, 1, 1))
    return m


def fountain():
    """The fountain, 2.8 x 1.3 x 2.8 m."""
    m = Model("city-fountain", ao=0.4)
    m.tube("paving", (0, 0.3, 0), 1.4, 0.6, axis="y", sides=8, bevel=0.05, rot=(0, 22.5, 0), tint=1.35)
    m.tube("water", (0, 0.6, 0), 1.2, 0.02, axis="y", sides=8, rot=(0, 22.5, 0))
    m.tube("paving", (0, 0.72, 0), 0.24, 0.6, axis="y", sides=10, r2=0.18, tint=1.35)
    m.tube("paving", (0, 1.04, 0), 0.3, 0.16, axis="y", sides=12, r2=0.78, tint=1.5)
    m.tube("water", (0, 1.125, 0), 0.72, 0.02, axis="y", sides=12)
    m.ball("neon-blue", (0, 1.18, 0), (0.24, 0.24, 0.24), detail=2)
    for i in range(8):
        m.push(rot=(0, 45 * i, 0))
        m.box("water", (0, 0.86, 0.84), (0.1, 0.54, 0.03), rot=(-10, 0, 0))
        m.pop()
    m.fit((1, 1, 1))
    return m


def lamp():
    """A street lamp, 6 m, its arm along +X."""
    m = Model("city-lamp", ao=0.2)
    m.tube("city-trim", (0, 0.3, 0), 0.15, 0.6, axis="y", r2=0.11, sides=10)
    m.tube("city-trim", (0, 3.1, 0), 0.07, 5.6, axis="y", r2=0.05, sides=8)
    m.box("city-trim", (0.6, 5.86, 0), (1.3, 0.07, 0.07), bevel=0.02)
    m.box("city-trim", (1.2, 5.84, 0), (0.8, 0.12, 0.3), bevel=0.04)
    m.box("warm-light", (1.2, 5.77, 0), (0.66, 0.05, 0.22))
    return m


def lights():
    """A traffic light, 3.6 m, facing +Z."""
    m = Model("city-lights", ao=0.2)
    m.tube("city-trim", (0, 1.5, 0), 0.07, 3, axis="y", sides=8)
    m.tube("city-trim", (0, 0.12, 0), 0.15, 0.24, axis="y", sides=8)
    m.box("polymer", (0, 3.1, 0.05), (0.36, 1.0, 0.26), bevel=0.05)
    for y, mat in ((3.4, "sign-red"), (3.1, "polymer"), (2.8, "polymer")):
        m.tube(mat, (0, y, 0.19), 0.11, 0.04, sides=12, tint=1.8)
        m.box("polymer", (0, y + 0.12, 0.24), (0.26, 0.03, 0.14))
    return m


def row(name, wall, seed, sign, mat):
    """A stretch of street front for the arena's edge, 10 x 12 x 3 m, its
    front at -Z."""
    m = Model(name, ao=0.8, seed=seed)
    m.box(wall, (0, 6, 0.2), (10, 12, 2.6))
    m.box("city-trim", (0, 0.3, -1.12), (10, 0.6, 0.2), bevel=0.02)
    m.box("city-trim", (0, 3.5, -1.2), (10, 0.3, 0.5), bevel=0.05)
    m.box("city-trim", (0, 11.8, -1.15), (10, 0.4, 0.6), bevel=0.06)
    windows(m, (-3.75, -1.25, 1.25, 3.75), (4.9, 6.9, 8.9, 10.7), -1.13, (1.3, 1.2), lit=0.4)
    for y in (4.2, 6.2, 8.2):
        for x in (-3.75, -1.25, 1.25, 3.75):
            m.box("city-trim", (x, y - 0.02, -1.26), (1.7, 0.1, 0.24), bevel=0.02)
    # The ground floor: shutters and a lit window.
    for i, x in enumerate((-3.3, 0, 3.3)):
        if i == seed % 3:
            m.box("warm-light", (x, 1.7, -1.14), (2.6, 2.0, 0.06))
            for k in (-1, 0, 1):
                m.box("city-trim", (x + k * 0.86, 1.7, -1.2), (0.08, 2.0, 0.06))
        else:
            for k in range(9):
                m.box("steel", (x, 0.72 + k * 0.25, -1.14), (2.6, 0.2, 0.08), bevel=0.02, tint=0.5)
    m.box("polymer", (0, 2.98, -1.28), (4.8, 0.62, 0.16), bevel=0.04)
    glyphs(m, sign, (0, 2.98, -1.38), 0.42, mat, -1)
    # A fire escape.
    for y in (5.9, 7.9):
        m.box("yard-steel", (-2.5, y, -1.45), (4.2, 0.07, 0.55))
        m.box("yard-steel", (-2.5, y + 0.8, -1.46), (4.2, 0.05, 0.05))
        for k in range(9):
            m.box("yard-steel", (-4.55 + k * 0.51, y + 0.4, -1.46), (0.04, 0.8, 0.04))
    m.box("yard-steel", (-2.5, 6.9, -1.42), (0.4, 0.05, 2.6), rot=(0, 90, 0))
    m.fit((1, 1, 1))
    return m


def skyscraper(name, seed, sides):
    """A tower beyond the arena, 1 x 3 x 1; the game shows it far larger."""
    m = Model(name, ao=0.3, seed=seed)
    m.box("night-glass", (0, 1.4, 0), (0.94, 2.8, 0.94), bevel=0.01)
    m.box("night-glass", (0, 2.88, 0), (0.6, 0.24, 0.6), bevel=0.01)
    m.tube("city-trim", (0, 3.15, 0), 0.012, 0.35, axis="y", sides=6)
    m.ball("sign-red", (0, 3.33, 0), (0.035, 0.035, 0.035), detail=1)
    for turn in range(4):
        m.push(rot=(0, 90 * turn, 0))
        for i in range(sides + 1):
            m.box("city-trim", (-0.47 + i * 0.94 / sides, 1.4, 0.47), (0.02, 2.8, 0.03))
        for r in range(17):
            c = 0
            while c < sides:
                run = 1 + int(m.rng.random() * 2)
                if m.rng.random() < 0.42 and c + run <= sides:
                    w = 0.94 / sides
                    x = -0.47 + (c + run / 2) * w
                    m.box("warm-light" if m.rng.random() < 0.6 else "cool-light", (x, 0.14 + r * 0.16, 0.472), (w * run - 0.035, 0.075, 0.012))
                c += run
        m.pop()
    return m


def all_models():
    return [
        shop(), tower(), car("city-car", "car"), car("city-taxi", "taxi", True), bus(), dumpster(), barrier(),
        planter(), kiosk(), plaza(), fountain(), lamp(), lights(),
        row("city-row-a", "brick", 1, "HOTEL", "neon-pink"), row("city-row-b", "facade", 2, "HOUSE", "neon-blue"),
        skyscraper("city-skyscraper-a", 5, 7), skyscraper("city-skyscraper-b", 9, 5),
    ]
