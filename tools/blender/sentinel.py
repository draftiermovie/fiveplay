"""The Sentinel: the soldier every player and bot wears. In metres, facing
+Z, 1.87 m tall, matching the hit areas in `src/combat.rs`.

The parts are separate objects joined in a tree (root > legs, torso > arms,
head > helmets). The game turns `arm-right` and `arm-left` to aim, colours the "team"
material and the armour, shows one of the `helmet-N` parts, and hangs the rifle on `arm-right`, so keep those names."""
import math

import bpy
from mathutils import Matrix, Quaternion, Vector

import guns
from kit import Model, to_blender

SHOULDER = (0.215, 1.45, 0.0)
# Where the rifle's grip is while aiming, and its handguard's underside.
GRIP = Vector((-0.12, 1.36, 0.30))
GUARD = GRIP + Vector((0, 0.046, 0.25))


def rounded(m, mat, a, b, r1, r2, sides=12, **kw):
    """A limb segment between two points."""
    a, b = Vector(a), Vector(b)
    d = b - a
    rot = [math.degrees(x) for x in d.to_track_quat("Z", "Y").to_euler()]
    m.tube(mat, (a + b) / 2, r1, d.length, r2=r2, sides=sides, bevel=min(r1, r2) * 0.3, rot=rot, **kw)


def torso():
    m = Model("torso", ao=0.16)
    m.box("suit", (0, 1.02, 0), (0.33, 0.22, 0.23), top=(1.05, 1.05), bevel=0.05, segments=2)
    m.box("suit", (0, 1.27, 0), (0.33, 0.38, 0.22), top=(1.15, 1), bevel=0.06, segments=2)
    # Chest plate, back plate and collar.
    m.box("armour", (0, 1.335, 0.085), (0.33, 0.25, 0.12), top=(0.92, 0.75), bevel=0.03, segments=2)
    m.box("armour-dark", (0, 1.18, 0.09), (0.24, 0.09, 0.09), top=(1.15, 1.1), bevel=0.02)
    m.box("armour", (0, 1.34, -0.1), (0.32, 0.27, 0.08), top=(0.9, 0.9), bevel=0.025)
    m.box("team", (0, 1.37, 0.149), (0.15, 0.035, 0.012), rot=(-8, 0, 0), bevel=0.004)
    m.box("team", (0, 1.42, -0.141), (0.18, 0.03, 0.012), bevel=0.004)
    for s in (-1, 1):
        m.box("armour-dark", (s * 0.09, 1.29, 0.147), (0.1, 0.075, 0.03), bevel=0.01)
        m.box("team", (s * 0.12, 1.485, 0.02), (0.05, 0.02, 0.16), rot=(0, 0, s * -14), bevel=0.006)
        m.box("polymer", (s * 0.105, 1.35, 0.02), (0.035, 0.34, 0.27), bevel=0.01)
    m.tube("armour-dark", (0, 1.535, -0.005), 0.115, 0.11, axis="y", r2=0.088, sides=14, bevel=0.012)
    m.tube("suit", (0, 1.59, 0), 0.07, 0.08, axis="y", sides=12)
    m.box("suit", (0, 1.475, -0.01), (0.34, 0.07, 0.15), top=(0.6, 0.85), bevel=0.02)
    # Backpack.
    m.box("armour-dark", (0, 1.25, -0.175), (0.24, 0.3, 0.1), bevel=0.025)
    for s in (-1, 1):
        m.tube("polymer", (s * 0.075, 1.24, -0.235), 0.035, 0.22, axis="y", sides=10, bevel=0.01)
    m.box("glow", (0, 1.33, -0.227), (0.05, 0.02, 0.01))
    m.tube("polymer", (-0.1, 1.5, -0.19), 0.006, 0.26, axis="y", sides=6)
    # Belt.
    m.box("polymer", (0, 1.0, 0), (0.352, 0.055, 0.25), bevel=0.02)
    m.box("steel", (0, 1.0, 0.127), (0.06, 0.045, 0.014), bevel=0.005)
    for x, z, turn in ((-0.14, 0.11, -20), (0.14, 0.11, 20), (-0.185, 0, -90), (0.185, 0, 90), (0.09, -0.127, 180), (-0.09, -0.127, 180)):
        m.box("armour-dark", (x, 0.975, z), (0.075, 0.09, 0.05), rot=(0, turn, 0), bevel=0.012)
    return m


def head():
    """The face, visor and jaw guard; a helmet goes on top."""
    m = Model("head", ao=0.09)
    m.ball("suit", (0, 1.69, 0.005), (0.19, 0.25, 0.21), detail=2)
    m.box("armour-dark", (0, 1.62, 0.066), (0.15, 0.075, 0.11), top=(1.15, 1.1), bevel=0.022)
    m.box("polymer", (0, 1.615, 0.125), (0.06, 0.035, 0.02), bevel=0.006)
    m.ball("visor", (0, 1.70, 0.03), (0.205, 0.085, 0.215), detail=2)
    for s in (-1, 1):
        m.tube("armour-dark", (s * 0.122, 1.71, -0.012), 0.034, 0.03, axis="x", sides=12, bevel=0.005)
        m.tube("team", (s * 0.138, 1.71, -0.012), 0.016, 0.006, axis="x", sides=10)
    return m


def crest(m, top=0.0, width=0.028):
    """A ridge in the player's colour, `top` metres taller than usual."""
    m.plate("team", [(0.115, 1.822), (0.06, 1.876 + top * 0.6), (-0.04, 1.892 + top), (-0.12, 1.85 + top), (-0.155 - top * 0.5, 1.76), (-0.13, 1.75), (-0.05, 1.82), (0.06, 1.82)], width, bevel=0.006)


def trooper():
    """Shell, brim and cheek guards."""
    m = Model("helmet-0", ao=0.09)
    m.ball("armour", (0, 1.735, -0.008), (0.25, 0.27, 0.285), detail=2, floor=-0.14)
    m.box("armour", (0, 1.775, 0.118), (0.17, 0.03, 0.05), rot=(12, 0, 0), bevel=0.01)
    for s in (-1, 1):
        m.box("armour", (s * 0.098, 1.66, 0.02), (0.035, 0.12, 0.13), bevel=0.012)
    crest(m)
    return m


def recon():
    """A light cap with raised goggles, a side lamp and an aerial."""
    m = Model("helmet-1", ao=0.09)
    m.ball("armour", (0, 1.74, -0.012), (0.236, 0.25, 0.27), detail=2, floor=-0.06)
    m.box("armour", (0, 1.752, 0.142), (0.18, 0.016, 0.1), rot=(10, 0, 0), bevel=0.007)
    m.tube("armour-dark", (0, 1.775, -0.012), 0.125, 0.022, axis="y", sides=20)
    for s in (-1, 1):
        m.tube("polymer", (s * 0.045, 1.812, 0.118), 0.036, 0.05, sides=14, rot=(-24, 0, 0), bevel=0.006)
        m.tube("visor", (s * 0.045, 1.822, 0.141), 0.026, 0.012, sides=14, rot=(-24, 0, 0))
    m.box("armour-dark", (0.135, 1.77, 0.04), (0.035, 0.04, 0.09), bevel=0.008)
    m.tube("glow", (0.135, 1.77, 0.088), 0.014, 0.01, sides=10)
    m.tube("polymer", (-0.132, 1.86, -0.03), 0.005, 0.26, axis="y", sides=6)
    m.box("team", (0, 1.862, -0.035), (0.05, 0.016, 0.15), bevel=0.005)
    m.box("team", (0, 1.75, -0.146), (0.08, 0.03, 0.012), bevel=0.004)
    return m


def heavy():
    """A bulky shell with plates framing the visor and a neck guard."""
    m = Model("helmet-2", ao=0.1)
    m.ball("armour", (0, 1.742, -0.012), (0.285, 0.29, 0.315), detail=2, floor=-0.12)
    m.box("armour", (0, 1.788, 0.105), (0.225, 0.07, 0.09), top=(0.85, 0.6), rot=(8, 0, 0), bevel=0.016)
    m.box("armour", (0, 1.606, 0.098), (0.17, 0.085, 0.09), top=(1.15, 1.1), bevel=0.02)
    m.box("armour-dark", (0, 1.604, 0.146), (0.07, 0.045, 0.014), bevel=0.005)
    for s in (-1, 1):
        m.box("armour", (s * 0.12, 1.66, 0.02), (0.05, 0.16, 0.18), rot=(0, 0, s * 4), bevel=0.016)
        m.box("team", (s * 0.149, 1.655, 0.03), (0.008, 0.022, 0.1), bevel=0.003)
        m.box("armour-dark", (s * 0.075, 1.875, -0.02), (0.035, 0.022, 0.16), rot=(0, 0, s * -22), bevel=0.008)
    m.box("armour-dark", (0, 1.625, -0.12), (0.2, 0.1, 0.06), top=(1.1, 1), rot=(-14, 0, 0), bevel=0.016)
    m.box("team", (0, 1.892, -0.02), (0.045, 0.014, 0.17), bevel=0.005)
    return m


def commander():
    """The trooper's shell under a tall swept crest, with side fins."""
    m = Model("helmet-3", ao=0.09)
    m.ball("armour", (0, 1.735, -0.008), (0.248, 0.27, 0.285), detail=2, floor=-0.14)
    m.plate("armour", [(0.15, 1.752), (0.135, 1.80), (0.06, 1.868), (0.02, 1.87), (0.06, 1.77)], 0.12, bevel=0.012)
    crest(m, top=0.075, width=0.036)
    m.box("armour-dark", (0, 1.85, -0.03), (0.075, 0.05, 0.2), bevel=0.012)
    for s in (-1, 1):
        m.box("armour", (s * 0.1, 1.655, 0.03), (0.035, 0.13, 0.14), bevel=0.012)
        m.plate("brass", [(0.02, 1.735), (-0.02, 1.765), (-0.15, 1.83), (-0.13, 1.76), (-0.06, 1.71)], 0.014, x=s * 0.135, bevel=0.004)
    m.box("brass", (0, 1.795, 0.137), (0.05, 0.035, 0.014), rot=(-20, 0, 0), bevel=0.005)
    return m


HELMETS = [trooper, recon, heavy, commander]


def thicker(m, x, by):
    """Widens a leg about its own middle."""
    for v in m.verts:
        v.x, v.z = x + (v.x - x) * by, v.z * by
    return m


def thigh(s, name):
    m = Model(name, ao=0.12)
    rounded(m, "suit", (s * 0.095, 0.98, 0), (s * 0.105, 0.52, 0.01), 0.088, 0.062)
    m.box("armour", (s * 0.112, 0.77, 0.055), (0.125, 0.24, 0.06), top=(1.08, 1.1), bevel=0.018)
    m.box("armour-dark", (s * 0.112, 0.77, 0.088), (0.05, 0.16, 0.01), bevel=0.003)
    if s < 0:
        m.box("polymer", (-0.19, 0.8, 0), (0.035, 0.16, 0.09), bevel=0.01)
        m.box("gunmetal", (-0.195, 0.9, -0.005), (0.026, 0.07, 0.04), rot=(-15, 0, 0), bevel=0.006)
    m.box("polymer", (s * 0.105, 0.66, 0), (0.148, 0.022, 0.148), bevel=0.006)
    return thicker(m, s * 0.1, 1.2)


def shin(s, name):
    m = Model(name, ao=0.12)
    rounded(m, "suit", (s * 0.105, 0.52, 0.01), (s * 0.105, 0.1, -0.005), 0.064, 0.05)
    m.box("armour", (s * 0.105, 0.51, 0.058), (0.105, 0.115, 0.055), bevel=0.02)
    m.box("team", (s * 0.105, 0.51, 0.0875), (0.05, 0.02, 0.006), bevel=0.002)
    m.box("armour", (s * 0.105, 0.3, 0.045), (0.09, 0.27, 0.06), top=(1.15, 1), bevel=0.018)
    # Boot.
    m.box("glove", (s * 0.105, 0.115, -0.005), (0.115, 0.15, 0.13), bevel=0.02)
    m.box("glove", (s * 0.105, 0.065, 0.045), (0.112, 0.085, 0.235), top=(0.9, 0.8), bevel=0.022)
    m.box("polymer", (s * 0.105, 0.016, 0.04), (0.122, 0.032, 0.265), bevel=0.008)
    m.box("armour-dark", (s * 0.105, 0.075, 0.135), (0.1, 0.05, 0.06), top=(0.85, 0.6), bevel=0.012)
    return thicker(m, s * 0.1, 1.14)


def arm(s, name):
    """One arm, already bent to hold the rifle level."""
    m = Model(name, ao=0.09)
    shoulder = Vector((s * SHOULDER[0], SHOULDER[1], 0))
    if s < 0:
        wrist = GRIP + Vector((-0.026, -0.046, -0.066))
        elbow = Vector((-0.31, 1.2, 0.03))
    else:
        wrist = GUARD + Vector((0.03, -0.034, -0.054))
        elbow = Vector((0.27, 1.2, 0.17))
    m.ball("suit", shoulder, (0.14, 0.15, 0.15), detail=2)
    m.box("armour", shoulder + Vector((s * 0.035, 0.03, 0)), (0.12, 0.13, 0.17), rot=(0, 0, s * -22), top=(0.75, 0.8), bevel=0.03, segments=2)
    m.box("team", shoulder + Vector((s * 0.083, 0.02, 0)), (0.012, 0.035, 0.1), rot=(0, 0, s * -10), bevel=0.004)
    rounded(m, "suit", shoulder, elbow, 0.06, 0.05)
    m.ball("armour-dark", elbow, (0.115, 0.115, 0.115), detail=1)
    if s < 0:
        m.push(GRIP)
        hand = guns.right_arm("x", elbow - GRIP, "team", True)
    else:
        m.push(GUARD)
        hand = guns.left_arm("x", elbow - GUARD, "team", True)
    # Reuse the first-person hand and forearm.
    base, top = len(m.verts), m.stack[-1]
    m.verts += [top @ v for v in hand.verts]
    m.faces += [[base + i for i in f] for f in hand.faces]
    m.mats += hand.mats
    m.flat += hand.flat
    m.tints += hand.tints
    m.pop()
    return m


def empty(name, at, parent=None):
    o = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(o)
    o.location = to_blender(at)
    return o


def build():
    """Returns the root and every object of the character."""
    pivots = {
        "torso": (0, 0.98, 0), "head": (0, 1.56, 0),
        "arm-right": (-SHOULDER[0], SHOULDER[1], 0), "arm-left": SHOULDER,
        "leg-right": (-0.1, 0.94, 0), "leg-left": (0.1, 0.94, 0),
        "shin-right": (-0.105, 0.52, 0), "shin-left": (0.105, 0.52, 0),
    }
    parts = {
        "torso": torso(), "head": head(), "arm-right": arm(-1, "arm-right"), "arm-left": arm(1, "arm-left"),
        "leg-right": thigh(-1, "leg-right"), "leg-left": thigh(1, "leg-left"),
        "shin-right": shin(-1, "shin-right"), "shin-left": shin(1, "shin-left"),
    }
    parents = {
        "torso": "root", "head": "torso", "arm-right": "torso", "arm-left": "torso",
        "leg-right": "root", "leg-left": "root", "shin-right": "leg-right", "shin-left": "leg-left",
    }
    objects = {"root": empty("root", (0, 0, 0))}
    pivots["root"] = (0, 0, 0)
    for name, model in parts.items():
        o = model.build(pivot=pivots[name])
        o.parent = objects[parents[name]]
        o.location = to_blender(Vector(pivots[name]) - Vector(pivots[parents[name]]))
        objects[name] = o
    # Every helmet is in the file; the game shows the one being worn.
    for i, helmet in enumerate(HELMETS):
        name = f"helmet-{i}"
        o = helmet().build(pivot=pivots["head"])
        o.parent = objects["head"]
        objects[name] = o
    rest = {n: o.location.copy() for n, o in objects.items()}
    animate(objects, rest)
    return objects


def swing(x=0.0, y=0.0, z=0.0):
    """Degrees about the game's axes: x pitches forward."""
    q = Quaternion((1, 0, 0), math.radians(x))
    q = Quaternion((0, 0, 1), math.radians(y)) @ q
    return Quaternion((0, -1, 0), math.radians(z)) @ q


def animate(objects, rest):
    """Clips in the game's order (`soldier::Clip`): idle, walk, run, crouch,
    crouch walk, slide, in the air, climb, wall run with the wall on the left
    and on the right, death (played once; the others loop), and hanging under
    the glider."""
    def legs(out, right, left):
        """Hip and knee angles (forward and folded) of each leg."""
        for side, (hip, knee) in (("right", right), ("left", left)):
            out[f"leg-{side}"] = ((0, 0, 0), swing(-hip))
            out[f"shin-{side}"] = ((0, 0, 0), swing(knee))

    def pose(clip, t):
        a = math.tau * t
        out = {}
        if clip == "crouch":
            b = math.sin(a)
            out["root"] = ((0, -0.4 + 0.004 * b, 0), swing())
            out["torso"] = ((0, 0, 0), swing(14 + b, 0))
            out["head"] = ((0, 0, 0), swing(-12 - b, 4 * b))
            legs(out, (0, 98), (82, 88))
            return out
        if clip == "crouchwalk":
            out["root"] = ((0, -0.3 + 0.018 * math.cos(2 * a), 0), swing())
            out["torso"] = ((0, 0, 0), swing(24, -4 * math.sin(a)))
            out["head"] = ((0, 0, 0), swing(-21, 3 * math.sin(a)))
            f = math.sin(a)
            k = math.cos(a)
            legs(out, (42 + 30 * f, 84 + 24 * max(0, k)), (42 - 30 * f, 84 + 24 * max(0, -k)))
            return out
        if clip == "slide":
            b = math.sin(a)
            out["root"] = ((0, -0.66 + 0.008 * b, -0.1), swing())
            out["torso"] = ((0, 0, 0), swing(-26 + b, 8))
            out["head"] = ((0, 0, 0), swing(24, -6))
            legs(out, (72, 98 + 2 * b), (80, 8 + 3 * b))
            return out
        if clip == "air":
            b = math.sin(a)
            out["root"] = ((0, 0, 0), swing())
            out["torso"] = ((0, 0, 0), swing(9 + b, 3 * b))
            out["head"] = ((0, 0, 0), swing(-6))
            legs(out, (48 + 5 * b, 74 + 4 * b), (2 - 5 * b, 42 + 5 * b))
            return out
        if clip == "glide":
            # Flat behind the bar, legs trailing and swaying.
            b = math.sin(a)
            out["root"] = ((0.02 * b, 0.12, -0.2), swing(48 + 2 * b, 0, 3 * b))
            out["torso"] = ((0, 0, 0), swing(6 + b, 2 * b))
            out["head"] = ((0, 0, 0), swing(-44 - 2 * b, 3 * b))
            legs(out, (-10 - 7 * b, 16 + 8 * b), (-10 + 7 * b, 24 - 8 * b))
            return out
        if clip == "climb":
            f = math.sin(a)
            out["root"] = ((0, 0, 0), swing(4))
            out["torso"] = ((0, 0, 0), swing(6, 5 * f, 4 * f))
            out["head"] = ((0, 0, 0), swing(-22))
            legs(out, (38 + 34 * f, 62 + 30 * f), (38 - 34 * f, 62 - 30 * f))
            return out
        if clip == "death":
            # The knees give, then the body falls back and settles.
            give = min(1, t / 0.35)
            fall = max(0, min(1, (t - 0.12) / 0.6)) ** 2
            jolt = math.sin(max(0, min(1, (t - 0.72) / 0.28)) * math.pi) * 0.05
            out["root"] = ((0, 0.11 * fall + jolt, 0.25 * fall), swing(-88 * fall, 0, 4 * fall))
            out["torso"] = ((0, 0, 0), swing(20 * give * (1 - fall) - 3 * fall, 10 * give))
            out["head"] = ((0, 0, 0), swing(26 * give * (1 - fall) - 8 * fall, 24 * fall))
            legs(out, (34 * give - 26 * fall, 58 * give - 46 * fall), (22 * give + 12 * fall, 46 * give + 6 * fall))
            return out
        if clip == "idle":
            b = math.sin(a)
            out["root"] = ((0, 0.004 * b - 0.012, 0), swing())
            out["torso"] = ((0, 0, 0), swing(1.2 * b + 2, 0))
            out["head"] = ((0, 0, 0), swing(-1.2 * b - 1, 3 * math.sin(a)))
            for side, s in (("right", -1), ("left", 1)):
                out[f"leg-{side}"] = ((0, 0, 0), swing(-7 + s * 5, s * 8, s * 4))
                out[f"shin-{side}"] = ((0, 0, 0), swing(11 - s * 2))
            return out
        wall = {"wall-left": 1, "wall-right": -1}.get(clip, 0)
        run = clip == "run" or wall
        reach, knee, bob = (44, 78, 0.05) if run else (27, 42, 0.022)
        lean = 13 if run else 4
        out["root"] = ((0, bob * (math.cos(2 * a + 0.5) - 1) * 0.5 - (0.03 if run else 0.012), 0), swing())
        out["torso"] = ((0, 0, 0), swing(lean, -7 * math.sin(a) if run else -4 * math.sin(a), 1.5 * math.sin(a)))
        out["head"] = ((0, 0, 0), swing(-lean * 0.9, 6 * math.sin(a) if run else 3.5 * math.sin(a)))
        if wall:
            # Feet on the wall, body away from it.
            out["root"] = ((0.12 * wall, out["root"][0][1], 0), swing(0, 0, 20 * wall))
            out["head"] = ((0, 0, 0), swing(-lean * 0.9, 4 * math.sin(a), -12 * wall))
        for side, p in (("right", 0.0), ("left", math.pi)):
            f = math.sin(a + p)
            # The knee folds while the leg swings forward.
            fold = max(0.0, math.cos(a + p + 0.25)) ** 1.3
            out[f"leg-{side}"] = ((0, 0, 0), swing(-f * reach - (8 if run else 3)))
            out[f"shin-{side}"] = ((0, 0, 0), swing(8 + knee * fold + (12 if run else 6) * max(0, -f)))
        return out

    names = ["root", "torso", "head", "leg-right", "leg-left", "shin-right", "shin-left"]
    bake(objects, rest, names, (("idle", 3.2, 8), ("walk", 0.9, 12), ("run", 0.62, 12),
        ("crouch", 3.0, 8), ("crouchwalk", 1.0, 12), ("slide", 0.6, 6), ("air", 1.2, 8), ("climb", 0.5, 10),
        ("wall-left", 0.56, 12), ("wall-right", 0.56, 12), ("death", 0.9, 18), ("glide", 1.8, 12)), pose)


def bake(objects, rest, names, clips, pose):
    """Keys `pose(clip, t)` (part -> offset, turn) for each clip: (name,
    seconds, steps)."""
    fps = bpy.context.scene.render.fps = 30
    for clip, seconds, steps in clips:
        for n in names:
            o = objects[n]
            o.rotation_mode = "QUATERNION"
            o.animation_data_create()
            action = bpy.data.actions.new(f"{clip}-{n}")
            o.animation_data.action = action
            for k in range(steps + 1):
                offset, q = pose(clip, k / steps)[n]
                # The exporter drops parts that hold still, and they would
                # fall back to standing: a tremble too small to see keeps them.
                tremble = math.sin(math.tau * k / steps)
                q = Quaternion((1, 0, 0), 0.0015 * tremble) @ q
                offset = (offset[0], offset[1] + 0.0004 * tremble, offset[2])
                frame = k / steps * seconds * fps
                o.rotation_quaternion = q
                o.keyframe_insert("rotation_quaternion", frame=frame)
                if n == "root":
                    o.location = rest[n] + to_blender(offset)
                    o.keyframe_insert("location", frame=frame)
            track = o.animation_data.nla_tracks.new()
            track.name = clip
            track.strips.new(clip, 0, action)
            track.mute = True
            o.animation_data.action = None
            o.rotation_quaternion = (1, 0, 0, 0)
            o.location = rest[n]
