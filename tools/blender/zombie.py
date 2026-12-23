"""The zombies: one body, with parts for each kind (0 walker, 1 runner,
2 brute). In metres, facing +Z, about 1.8 m tall and stooping; the game makes
the brute bigger. The game shows the `kind-N-...` parts of a zombie's own kind
and plays the clips; the file has them in the order shamble, run, crawl, claw
(a test in `src/horde.rs` checks that)."""
import math

from mathutils import Vector

from kit import Model, to_blender
from sentinel import bake, empty, rounded, swing

SHOULDER = (0.21, 1.36, 0.02)


def torso():
    m = Model("torso", ao=0.16)
    m.box("rags", (0, 0.98, 0), (0.3, 0.2, 0.2), top=(0.95, 1), bevel=0.045, segments=2)
    # A thin waist under a caved-in chest.
    m.box("undead", (0, 1.1, 0.0), (0.24, 0.16, 0.16), bevel=0.05, segments=2)
    m.box("rags", (0, 1.27, 0.005), (0.32, 0.27, 0.21), top=(1.12, 0.9), bevel=0.055, segments=2)
    # Ribs showing through a tear on one side.
    m.box("gore", (0.075, 1.2, 0.098), (0.13, 0.15, 0.03), rot=(4, 0, -6), bevel=0.012)
    for i in range(3):
        m.box("bone", (0.078, 1.16 + i * 0.043, 0.112), (0.115 - i * 0.012, 0.014, 0.016), rot=(0, 0, -9), bevel=0.005)
    # The shirt's torn hem.
    for x, y, w, turn in ((-0.1, 1.11, 0.09, 8), (-0.01, 1.125, 0.07, -12), (0.12, 1.1, 0.06, 14)):
        m.plate("rags", [(0.1, y + 0.05), (0.112, y - 0.04), (0.105, y - 0.05), (0.092, y + 0.05)], w, x=x)
    m.box("bone", (0, 1.29, -0.112), (0.028, 0.24, 0.025), top=(0.8, 1), bevel=0.008)
    m.tube("undead", (0, 1.455, 0.035), 0.062, 0.13, axis="y", sides=10, rot=(22, 0, 0))
    return m


def head():
    m = Model("head", ao=0.1)
    m.ball("undead", (0, 1.64, 0.045), (0.2, 0.25, 0.225), detail=2)
    # Brow, sunken glowing eyes, a hanging jaw with teeth.
    m.box("undead", (0, 1.688, 0.135), (0.165, 0.035, 0.05), rot=(14, 0, 0), bevel=0.012)
    for s in (-1, 1):
        m.ball("polymer", (s * 0.046, 1.652, 0.134), (0.062, 0.05, 0.03), detail=1)
        m.ball("undead-eye", (s * 0.046, 1.652, 0.147), (0.03, 0.026, 0.018), detail=1)
        m.box("undead", (s * 0.104, 1.635, 0.03), (0.02, 0.055, 0.035), rot=(0, 0, s * -10), bevel=0.007)
    m.box("gore", (0, 1.572, 0.12), (0.09, 0.04, 0.05), bevel=0.01)
    m.box("bone", (0, 1.588, 0.142), (0.075, 0.014, 0.012), bevel=0.003)
    m.box("undead", (0.006, 1.533, 0.105), (0.115, 0.04, 0.095), top=(1.05, 1), rot=(16, 0, 4), bevel=0.014)
    m.box("bone", (0.006, 1.553, 0.143), (0.07, 0.012, 0.012), rot=(16, 0, 4), bevel=0.003)
    return m


def arm(s, name):
    """An arm held out in front, hand hanging open."""
    m = Model(name, ao=0.1)
    shoulder = Vector((s * SHOULDER[0], SHOULDER[1], SHOULDER[2]))
    elbow = shoulder + Vector((s * 0.045, -0.11, 0.24))
    wrist = elbow + Vector((s * -0.03, 0.02, 0.27))
    m.ball("rags", shoulder, (0.135, 0.14, 0.14), detail=2)
    rounded(m, "rags", shoulder, shoulder.lerp(elbow, 0.75), 0.06, 0.066, sides=10)
    rounded(m, "undead", shoulder.lerp(elbow, 0.6), elbow, 0.045, 0.043, sides=8)
    m.ball("undead", elbow, (0.092, 0.092, 0.092), detail=1)
    rounded(m, "undead", elbow, wrist, 0.043, 0.032, sides=8)
    if s > 0:
        m.box("gore", elbow.lerp(wrist, 0.5) + Vector((0, 0.03, 0)), (0.045, 0.02, 0.12), rot=(-4, 0, 0), bevel=0.008)
        m.tube("bone", elbow.lerp(wrist, 0.5) + Vector((0, 0.034, 0)), 0.012, 0.09, sides=6)
    m.box("undead", wrist + Vector((0, -0.006, 0.05)), (0.078, 0.036, 0.09), rot=(14, 0, 0), bevel=0.012)
    for i in range(4):
        base = wrist + Vector((-0.03 + i * 0.02, -0.018, 0.09))
        tip = base + Vector((-0.004 + i * 0.003, -0.05, 0.048))
        rounded(m, "undead", base, tip, 0.0105, 0.007, sides=5)
        rounded(m, "bone", tip, tip + Vector((0, -0.024, 0.006)), 0.006, 0.0015, sides=4)
    thumb = wrist + Vector((-s * 0.04, -0.01, 0.045))
    rounded(m, "undead", thumb, thumb + Vector((-s * 0.02, -0.035, 0.03)), 0.011, 0.007, sides=5)
    return m


def thigh(s, name):
    m = Model(name, ao=0.12)
    rounded(m, "rags", (s * 0.09, 0.94, 0), (s * 0.1, 0.5, 0.012), 0.088, 0.062, sides=10)
    return m


def shin(s, name):
    m = Model(name, ao=0.12)
    if s > 0:
        rounded(m, "rags", (s * 0.1, 0.52, 0.01), (s * 0.1, 0.13, -0.004), 0.066, 0.062, sides=10)
        m.box("polymer", (s * 0.1, 0.055, 0.04), (0.108, 0.105, 0.25), top=(0.85, 0.7), bevel=0.025)
    else:
        # This leg lost its shoe, and half its trousers.
        rounded(m, "rags", (s * 0.1, 0.52, 0.01), (s * 0.1, 0.35, 0.002), 0.066, 0.074, sides=10)
        rounded(m, "undead", (s * 0.1, 0.42, 0.005), (s * 0.1, 0.07, -0.004), 0.05, 0.036, sides=8)
        m.box("undead", (s * 0.1, 0.035, 0.045), (0.088, 0.065, 0.22), top=(0.8, 0.6), bevel=0.018)
        m.box("gore", (s * 0.1, 0.33, 0.045), (0.05, 0.08, 0.02), bevel=0.008)
    return m


def walker_head():
    """Thin hair hanging over one side."""
    m = Model("kind-0-head", ao=0.08)
    m.ball("rags", (0.012, 1.69, 0.018), (0.212, 0.2, 0.225), detail=2, floor=0.0)
    for x, z, y in ((0.1, 0.03, 1.66), (0.095, -0.03, 1.64), (0.06, -0.08, 1.63), (-0.06, -0.085, 1.65)):
        m.box("rags", (x, y, z), (0.03, 0.12, 0.05), bevel=0.01)
    return m


def walker_torso():
    """The tie it died in."""
    m = Model("kind-0-torso", ao=0.05)
    m.plate("gore", [(0.115, 1.41), (0.13, 1.33), (0.122, 1.2), (0.114, 1.2), (0.118, 1.33), (0.1, 1.41)], 0.04, x=-0.045, bevel=0.003)
    return m


def runner_head():
    """A hood."""
    m = Model("kind-1-head", ao=0.1)
    m.ball("station-trim", (0, 1.662, -0.005), (0.262, 0.3, 0.25), detail=2)
    m.box("station-trim", (0, 1.785, 0.075), (0.18, 0.03, 0.11), rot=(20, 0, 0), bevel=0.013)
    for s in (-1, 1):
        m.box("station-trim", (s * 0.112, 1.65, 0.07), (0.026, 0.2, 0.09), rot=(0, 0, s * 5), bevel=0.011)
    return m


def runner_torso():
    m = Model("kind-1-torso", ao=0.1)
    m.box("station-trim", (0, 1.29, -0.02), (0.35, 0.25, 0.2), top=(1.1, 0.95), bevel=0.05, segments=2)
    m.tube("station-trim", (0, 1.44, -0.01), 0.11, 0.07, axis="y", r2=0.09, sides=12, bevel=0.015)
    m.box("bone", (-0.11, 1.33, 0.085), (0.05, 0.014, 0.012), bevel=0.003)
    return m


def brute_head():
    """Horns of bone, and a welded mask."""
    m = Model("kind-2-head", ao=0.08)
    m.box("gunmetal", (0, 1.575, 0.128), (0.17, 0.1, 0.075), top=(1.05, 0.9), bevel=0.018)
    for i in range(4):
        m.box("polymer", (-0.045 + i * 0.03, 1.575, 0.168), (0.012, 0.06, 0.01), bevel=0.002)
    for s in (-1, 1):
        rounded(m, "bone", (s * 0.07, 1.74, 0.06), (s * 0.135, 1.81, 0.075), 0.03, 0.02, sides=7)
        rounded(m, "bone", (s * 0.135, 1.81, 0.075), (s * 0.13, 1.9, 0.11), 0.02, 0.004, sides=7)
    return m


def brute_torso():
    """A bloated belly and shoulder, bolted plates, chains."""
    m = Model("kind-2-torso", ao=0.14)
    m.ball("undead", (0, 1.12, 0.055), (0.42, 0.34, 0.33), detail=2)
    m.ball("undead", (0, 1.36, -0.05), (0.5, 0.26, 0.3), detail=2)
    m.box("gunmetal", (0.01, 1.32, 0.115), (0.3, 0.17, 0.07), top=(0.9, 0.7), rot=(-8, 0, 0), bevel=0.02)
    for x, y in ((-0.11, 1.26), (0.12, 1.26), (-0.1, 1.37), (0.11, 1.37)):
        m.tube("steel", (x, y, 0.147), 0.012, 0.014, sides=6)
    for s in (-1, 1):
        m.ball("undead", (s * 0.225, 1.37, 0.0), (0.21, 0.22, 0.22), detail=2)
    m.box("gunmetal", (-0.265, 1.435, 0), (0.17, 0.08, 0.2), rot=(0, 0, 28), top=(0.8, 0.8), bevel=0.02)
    for z in (-0.055, 0.0, 0.055):
        rounded(m, "bone", (-0.275, 1.47, z), (-0.325, 1.575, z * 1.3), 0.018, 0.002, sides=6)
    m.tube("steel", (0, 0.985, 0.0), 0.175, 0.045, axis="y", sides=14, bevel=0.01)
    return m


def brute_arm(s):
    m = Model(f"kind-2-{'left' if s > 0 else 'right'}", ao=0.1)
    shoulder = Vector((s * SHOULDER[0], SHOULDER[1], SHOULDER[2]))
    elbow = shoulder + Vector((s * 0.045, -0.11, 0.24))
    wrist = elbow + Vector((s * -0.03, 0.02, 0.27))
    rounded(m, "undead", shoulder, elbow, 0.092, 0.075, sides=10)
    rounded(m, "undead", elbow, wrist, 0.078, 0.062, sides=10)
    rounded(m, "gunmetal", elbow.lerp(wrist, 0.45), elbow.lerp(wrist, 0.85), 0.084, 0.076, sides=10)
    m.ball("undead", wrist + Vector((0, -0.01, 0.07)), (0.13, 0.1, 0.15), detail=2)
    return m


def build():
    """Returns the root and every object of the zombie."""
    pivots = {
        "root": (0, 0, 0), "torso": (0, 0.94, 0), "head": (0, 1.48, 0.03),
        "arm-right": (-SHOULDER[0], SHOULDER[1], SHOULDER[2]), "arm-left": SHOULDER,
        "leg-right": (-0.09, 0.92, 0), "leg-left": (0.09, 0.92, 0),
        "shin-right": (-0.1, 0.51, 0.01), "shin-left": (0.1, 0.51, 0.01),
    }
    parts = [
        (torso(), "torso", "root"), (head(), "head", "torso"),
        (arm(-1, "arm-right"), "arm-right", "torso"), (arm(1, "arm-left"), "arm-left", "torso"),
        (thigh(-1, "leg-right"), "leg-right", "root"), (thigh(1, "leg-left"), "leg-left", "root"),
        (shin(-1, "shin-right"), "shin-right", "leg-right"), (shin(1, "shin-left"), "shin-left", "leg-left"),
    ]
    objects = {"root": empty("root", (0, 0, 0))}
    for model, name, parent in parts:
        o = model.build(pivot=pivots[name])
        o.parent = objects[parent]
        o.location = to_blender(Vector(pivots[name]) - Vector(pivots[parent]))
        objects[name] = o
    rest = {n: o.location.copy() for n, o in objects.items()}
    names = list(objects)
    for model, on in (
        (walker_head(), "head"), (walker_torso(), "torso"), (runner_head(), "head"), (runner_torso(), "torso"),
        (brute_head(), "head"), (brute_torso(), "torso"), (brute_arm(-1), "arm-right"), (brute_arm(1), "arm-left"),
    ):
        o = model.build(pivot=pivots[on])
        o.parent = objects[on]
        objects[model.name] = o
    clips = (("shamble", 1.5, 14), ("run", 0.6, 12), ("crawl", 1.1, 12), ("claw", 0.8, 12))
    bake(objects, rest, names, clips, pose)
    return objects


def pose(clip, t):
    a = math.tau * t
    out = {n: ((0, 0, 0), swing()) for n in ("torso", "head", "root", "arm-right", "arm-left")}
    sides = (("right", 0.0, -1), ("left", math.pi, 1))
    if clip == "claw":
        # Both arms go up, then come down hard, and return.
        up = math.sin(min(t / 0.45, 1) * math.pi / 2) if t < 0.45 else 0.0
        down = 0.0 if t < 0.45 else math.sin(min((t - 0.45) / 0.2, 1) * math.pi / 2) * (1 - max(0, t - 0.7) / 0.3)
        reach = -75 * up + (0 if t < 0.45 else 45 * down - 75 * max(0, 1 - (t - 0.45) / 0.12))
        out["torso"] = ((0, 0, 0), swing(10 - 16 * up + 26 * down, 8 * down))
        out["head"] = ((0, 0, 0), swing(-10 + 8 * up - 14 * down))
        for side, _, s in sides:
            out[f"arm-{side}"] = ((0, 0, 0), swing(reach, s * -8 * down))
            out[f"leg-{side}"] = ((0, 0, 0), swing(-8 - s * 12))
            out[f"shin-{side}"] = ((0, 0, 0), swing(14))
        return out
    if clip == "crawl":
        out["root"] = ((0, -0.62 + 0.02 * math.sin(2 * a), -0.25), swing())
        out["torso"] = ((0, 0, 0), swing(72, 6 * math.sin(a), 0))
        out["head"] = ((0, 0, 0), swing(-58, 0, 8 * math.sin(a)))
        for side, p, s in sides:
            f = math.sin(a + p)
            out[f"arm-{side}"] = ((0, 0, 0), swing(-28 - 34 * f, s * 10))
            out[f"leg-{side}"] = ((0, 0, 0), swing(38 - 30 * f, 0, s * 14))
            out[f"shin-{side}"] = ((0, 0, 0), swing(62 + 22 * f))
        return out
    run = clip == "run"
    reach, knee, lean = (46, 80, 26) if run else (27, 34, 13)
    bob = 0.055 if run else 0.02
    # The walker drags one leg and sways over the other.
    out["root"] = ((0 if run else 0.025 * math.sin(a), bob * (math.cos(2 * a + 0.5) - 1) * 0.5 - (0.05 if run else 0.025), 0), swing())
    sway = 3 if run else 6
    out["torso"] = ((0, 0, 0), swing(lean + 2 * math.sin(2 * a), (-10 if run else -6) * math.sin(a), sway * math.sin(a)))
    out["head"] = ((0, 0, 0), swing(-lean * 0.8, 5 * math.sin(a), 10 - sway * 1.5 * math.sin(a)))
    for side, p, s in sides:
        f = math.sin(a + p)
        limp = 0.45 if not run and side == "left" else 1.0
        fold = max(0.0, math.cos(a + p + 0.25)) ** 1.3
        out[f"leg-{side}"] = ((0, 0, 0), swing(-f * reach * limp - (10 if run else 5)))
        out[f"shin-{side}"] = ((0, 0, 0), swing(10 + knee * fold * limp + (14 if run else 8) * max(0, -f)))
        flail = 26 if run else 7
        out[f"arm-{side}"] = ((0, 0, 0), swing(-(20 if run else 12) - (8 if side == "right" else 0) + flail * f, s * -6))
    return out
