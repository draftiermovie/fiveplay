"""Glacier: a snowed-in polar station. Modelled in metres at the size of the
box each piece stands for in `net/src/arena.rs`, then fitted to a unit cube."""
from kit import Model


def frozen(low, high):
    """Glacier ice: deep blue at the bottom, pale at the top."""
    def tint(p):
        t = max(0.0, min(1.0, (p.y + 0.5 * high - low) / high))
        return (0.45 + 0.6 * t, 0.62 + 0.42 * t, 0.78 + 0.24 * t)
    return tint


def cabin():
    """A station module along X, 9 x 3.2 x 4.5 m, with a flat snowy roof."""
    m = Model("ice-cabin", ao=0.6)
    m.box("yard-steel", (0, 0.16, 0), (8.7, 0.32, 4.2))
    m.box("station", (0, 1.6, 0), (8.7, 2.6, 4.2), bevel=0.12)
    for x in (-4.42, -1.5, 1.5, 4.42):
        m.box("station", (x, 1.55, 0), (0.16, 2.9, 4.46), bevel=0.04, tint=0.8)
    for z in (-1, 1):
        m.box("station-trim", (0, 0.72, z * 2.1), (8.6, 0.24, 0.1), bevel=0.02)
        for x in (-2.95, 2.95):
            m.box("yard-steel", (x, 1.85, z * 2.1), (1.7, 0.86, 0.14), bevel=0.04)
            m.box("warm-light", (x, 1.85, z * 2.165), (1.46, 0.62, 0.05), bevel=0.02)
            m.box("yard-steel", (x, 1.85, z * 2.185), (0.06, 0.62, 0.04))
        # The door.
        m.box("yard-steel", (0, 1.32, z * 2.11), (1.36, 2.1, 0.14), bevel=0.04)
        m.box("station-trim", (0, 1.3, z * 2.17), (1.12, 1.9, 0.08), bevel=0.03)
        m.box("light", (0, 1.95, z * 2.215), (0.5, 0.16, 0.02))
        m.box("steel", (0.42, 1.2, z * 2.22), (0.05, 0.22, 0.03), bevel=0.01)
    for x in (-1, 1):
        m.box("yard-steel", (x * 4.45, 1.7, 0.9), (0.08, 0.9, 1.1), bevel=0.02)
        for i in range(4):
            m.box("polymer", (x * 4.48, 1.4 + i * 0.2, 0.9), (0.04, 0.05, 0.96))
        m.tube("yard-steel", (x * 4.42, 1.55, -1.1), 0.1, 2.7, axis="y", sides=10)
    # Snow: a slab with a flat top and lumps hanging over the eaves.
    m.box("snow", (0, 3.04, 0), (9, 0.32, 4.5), bevel=0.07, segments=2)
    for i in range(7):
        for z in (-1, 1):
            m.ball("snow", (-3.9 + i * 1.3 + m.rng.uniform(-0.2, 0.2), 2.88, z * 2.12), (1.5, m.rng.uniform(0.25, 0.5), 0.24), detail=1)
    for x in (-1, 1):
        m.ball("snow", (x * 3.2, 0.1, 2.12), (2.2, 0.5, 0.26), detail=1)
        m.ball("snow", (x * 2.4, 0.1, -2.12), (3.0, 0.6, 0.26), detail=1)
    m.fit((1, 1, 1))
    return m


def tank():
    """A fuel tank along X, 5 x 2.2 x 2.2 m."""
    m = Model("ice-tank", ao=0.4)
    m.tube("station", (0, 1.15, 0), 0.98, 4.7, axis="x", sides=20, bevel=0.16)
    for x in (-1.5, 0, 1.5):
        m.tube("station-trim", (x, 1.15, 0), 1.0, 0.16, axis="x", sides=20)
    for x in (-1.6, 1.6):
        m.box("yard-steel", (x, 0.3, 0), (0.4, 0.6, 1.9), top=(1, 0.8), bevel=0.03)
    m.box("yard-steel", (0, 0.06, 0), (5, 0.12, 2.2), bevel=0.02)
    m.tube("yard-steel", (2.42, 1.15, 0), 0.3, 0.16, axis="x", sides=12, bevel=0.03)
    m.tube("station-trim", (2.48, 1.15, 0), 0.16, 0.04, axis="x", sides=8)
    m.tube("yard-steel", (-1.0, 2.06, 0), 0.24, 0.2, axis="y", sides=12)
    m.ball("snow", (0.1, 2.0, 0), (4.6, 0.4, 1.3), detail=2, rough=0.1)
    m.fit((1, 1, 1))
    return m


def pad():
    """The landing pad, 12 x 1 x 8 m, with a flat top."""
    m = Model("ice-pad", ao=0.4)
    m.box("yard-steel", (0, 0.45, 0), (11.6, 0.88, 7.6), tint=0.75)
    for i in range(6):
        for k in range(4):
            m.box("yard-steel", (-4.9 + i * 1.96, 0.94, -2.91 + k * 1.94), (1.9, 0.11, 1.88), bevel=0.02, tint=1.15 if (i + k) % 2 else 1.3)
    for z in (-1, 1):
        m.box("hazard", (0, 0.92, z * 3.93), (11.96, 0.16, 0.14), bevel=0.02)
        for i in range(7):
            m.box("station", (-5.1 + i * 1.7, 0.42, z * 3.86), (1.5, 0.7, 0.16), bevel=0.02)
        for x in (-5.4, -2.7, 2.7, 5.4):
            m.box("light", (x, 0.8, z * 3.955), (0.5, 0.08, 0.06), bevel=0.01)
    for x in (-1, 1):
        m.box("hazard", (x * 5.93, 0.92, 0), (0.14, 0.16, 7.96), bevel=0.02)
        for i in range(5):
            m.box("station", (x * 5.86, 0.42, -3.0 + i * 1.5), (0.16, 0.7, 1.3), bevel=0.02)
    # The painted H, a hair above the plates.
    for x in (-1, 1):
        m.box("armour", (x * 4.0, 0.996, 0), (0.4, 0.008, 3.2))
    m.fit((1, 1, 1))
    return m


def ice_rock():
    """A block of glacier ice with snow on top: a 1 m cube."""
    m = Model("ice-rock", ao=0.5, seed=5)
    m.rock("ice", (0, 0.48, 0), (0.96, 0.96, 0.96), cuts=4, rough=0.3, freq=1.8, square=0.72, tint=frozen(0, 0.96))
    m.ball("snow", (0, 0.93, 0), (0.78, 0.14, 0.78), detail=2, rough=0.12)
    for x, z in ((-0.36, 0.3), (0.34, -0.34), (0.3, 0.36)):
        m.ball("snow", (x, 0.03, z), (0.36, 0.16, 0.3), detail=1)
    m.fit((1, 1, 1))
    return m


def ridge():
    """A bank of packed snow, 14 x 1 x 4 m, with a flat top."""
    m = Model("snow-ridge", ao=0.5, seed=9)

    def flat(p):
        return p.y > 0.49

    m.rock("snow", (0, 0.5, 0), (14, 1, 4), cuts=7, rough=0.05, square=0.96, keep=flat, flat=False)
    for i in range(6):
        for z in (-1, 1):
            m.rock("ice", (-5.8 + i * 2.32, 0.4, z * 1.86), (1.7, 0.72, 0.28), cuts=1, rough=0.16, square=0.9)
    m.fit((1, 1, 1))
    return m


def mast():
    """An aerial, 9 m tall, on a 1 m base."""
    m = Model("ice-mast", ao=0.4)
    m.box("yard-steel", (0, 0.6, 0), (0.98, 1.2, 0.98), top=(0.8, 0.8), bevel=0.05)
    m.box("station-trim", (0, 1.24, 0), (0.7, 0.12, 0.7), bevel=0.02)
    for x in (-1, 1):
        for z in (-1, 1):
            m.tube("yard-steel", (x * 0.2, 4.9, z * 0.2), 0.035, 7.4, axis="y", sides=6)
    for i in range(9):
        y = 1.6 + i * 0.82
        for turn in range(4):
            m.push(rot=(0, 90 * turn, 0))
            m.box("yard-steel", (0, y, 0.2), (0.44, 0.04, 0.03))
            m.box("yard-steel", (0, y + 0.41, 0.2), (0.9, 0.03, 0.02), rot=(0, 0, 63))
            m.pop()
    m.tube("station", (0, 6.6, 0.42), 0.62, 0.22, r2=0.3, sides=18, rot=(-20, 180, 0))
    m.tube("polymer", (0, 6.72, 0.7), 0.03, 0.5, sides=6, rot=(-20, 0, 0))
    m.tube("station-trim", (0, 8.65, 0), 0.14, 0.2, axis="y", sides=10)
    m.tube("warm-light", (0, 8.85, 0), 0.12, 0.26, axis="y", sides=10, bevel=0.04)
    return m


def cliff():
    """A face of the glacier, 1 m each way with its front at -Z."""
    m = Model("ice-cliff", ao=0.4, seed=12)

    def edge(p):
        return abs(p.x) > 0.49

    m.rock("ice", (0, 0.45, 0.02), (1.0, 0.9, 0.96), cuts=6, rough=0.3, freq=2.4, square=0.97, keep=edge, tint=frozen(0, 0.9))
    m.box("snow", (0, 0.94, 0.02), (1.0, 0.12, 0.98), bevel=0.03)
    m.fit((1, 1, 1))
    return m


def pine():
    """A pine under snow, about 1.7 m; the game shows it larger."""
    m = Model("snow-pine", ao=0.3, seed=3)
    m.tube("bark", (0, 0.2, 0), 0.075, 0.4, axis="y", r2=0.06, sides=7)
    for i, (y, r, h) in enumerate(((0.52, 0.5, 0.56), (0.86, 0.4, 0.5), (1.17, 0.3, 0.44), (1.45, 0.19, 0.42))):
        m.tube("needle", (0, y, 0), r, h, axis="y", r2=0.03, sides=9, rot=(0, i * 23, 0), flat=True)
        m.tube("snow", (0, y + h * 0.13, 0), r * 0.8, h * 0.8, axis="y", r2=0.028, sides=9, rot=(0, i * 23 + 14, 0), flat=True)
    return m


def dome():
    """The station's radar dome, 12 m, outside the arena."""
    m = Model("radar-dome", ao=1.5)
    m.tube("station", (0, 2, 0), 4.6, 4, axis="y", sides=20, bevel=0.2)
    m.tube("station-trim", (0, 3.4, 0), 4.7, 0.4, axis="y", sides=20)
    for turn in range(10):
        m.push(rot=(0, 36 * turn, 0))
        m.box("warm-light", (0, 2.1, 4.6), (1.1, 0.7, 0.12))
        m.pop()
    m.ball("station", (0, 6.6, 0), (10.6, 10.6, 10.6), detail=2, floor=-0.27, flat=True)
    m.tube("warm-light", (0, 12.4, 0), 0.16, 0.5, axis="y", sides=8)
    return m


def all_models():
    return [cabin(), tank(), pad(), ice_rock(), ridge(), mast(), cliff(), pine(), dome()]
