"""Renders pictures of the models, for checking them and for the README.

    python tools/blender/render.py <out folder> [name ...]

Give .glb names (without .glb) to render just those; `sentinel:run:8` renders
the Sentinel at frame 8 of a clip (`zombie:claw:8` likewise), and `portrait`
a picture of it holding a gun."""
import math
import os
import sys
from pathlib import Path

import bpy
from mathutils import Vector

ROOT = Path(__file__).resolve().parent.parent.parent
MODELS = ROOT / "assets" / "models"


def light(at, energy, size, colour=(1, 1, 1), target=(0, 0, 0)):
    data = bpy.data.lights.new("light", "AREA")
    data.energy, data.size, data.color = energy, size, colour
    o = bpy.data.objects.new("light", data)
    bpy.context.scene.collection.objects.link(o)
    o.location = at
    o.rotation_euler = (Vector(target) - Vector(at)).to_track_quat("-Z", "Y").to_euler()


def load(name):
    folder = MODELS / "characters" if name in ("sentinel", "zombie") else MODELS
    bpy.ops.import_scene.gltf(filepath=str(folder / f"{name}.glb"))
    loaded = list(bpy.context.selected_objects)
    for o in loaded:
        # One helmet at a time: FIVEPLAY_HELMET=0..3.
        if o.name.startswith("helmet-") and o.name != f"helmet-{os.environ.get('FIVEPLAY_HELMET', '0')}":
            bpy.data.objects.remove(o)
        # One kind of zombie at a time: FIVEPLAY_KIND=0..2.
        elif o.name.startswith("kind-") and not o.name.startswith(f"kind-{os.environ.get('FIVEPLAY_KIND', '0')}"):
            bpy.data.objects.remove(o)
    return [o for o in bpy.context.scene.objects if o.select_get()]


def aim(view, size, transparent=False, samples=24, margin=1.05):
    scene = bpy.context.scene
    points = [o.matrix_world @ Vector(c) for o in scene.objects if o.type == "MESH" and not o.get("floor") for c in o.bound_box]
    lo = Vector(min(p[i] for p in points) for i in range(3))
    hi = Vector(max(p[i] for p in points) for i in range(3))
    mid, r = (lo + hi) / 2, (hi - lo).length / 2
    d = Vector(view).normalized()
    cam = bpy.data.cameras.new("cam")
    cam.angle = math.radians(26)
    o = bpy.data.objects.new("cam", cam)
    scene.collection.objects.link(o)
    o.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
    scene.camera = o
    scene.render.resolution_x, scene.render.resolution_y = size
    bpy.context.view_layer.update()
    flat = [c for p in points for c in p]
    at, _ = o.camera_fit_coords(bpy.context.evaluated_depsgraph_get(), flat)
    o.location = mid + (at - mid) * margin
    cam.clip_end = r * 100
    for v, e, c in (((-0.6, -1, 1.1), 60, (1, 0.96, 0.9)), ((1.2, -0.3, 0.5), 26, (0.7, 0.82, 1)), ((0.3, 1.2, 1), 45, (0.85, 0.9, 1))):
        light(mid + Vector(v) * r * 3, e * r * r, r * 2, c, mid)
    scene.world = bpy.data.worlds.new("world")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.13, 0.16, 0.2, 1)
    scene.render.engine = "CYCLES"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = False
    scene.view_settings.view_transform = "Standard"
    scene.render.film_transparent = transparent


def render(name, out, size=(520, 400)):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if name == "portrait":
        load("sentinel")
        guns = load("gun-assault")
        bpy.context.scene.frame_set(0)
        bpy.context.view_layer.update()
        arm = bpy.data.objects["arm-right"]
        for g in guns:
            g.parent = arm
            g.matrix_parent_inverse.identity()
            g.location = (0.095, -0.30, -0.09)
        bpy.context.view_layer.update()
        aim((-0.75, -1, 0.22), (640, 732), True, 96, 1.03)
        size = (640, 732)
    elif name.startswith(("sentinel", "zombie")):
        who, clip, frame = (name.split(":") + ["idle" if name[0] == "s" else "shamble", "0"])[:3]
        load(who)
        for o in bpy.context.scene.objects:
            if o.animation_data:
                o.animation_data.action = None
                for t in o.animation_data.nla_tracks:
                    t.mute = t.name.split(".")[0] != clip
        bpy.context.scene.frame_set(int(frame))
        aim((-0.8, -1, 0.3), size)
    else:
        load(name)
        view = (1, -0.55, 0.45)
        if name.startswith(("gun", "attach", "knife")):
            view = (1, 0.5, 0.35)
        elif name.startswith("view"):
            view = (0.4 if "left" in name else -0.4, 1, 0.6)
        aim(view, size)
    bpy.context.scene.render.filepath = str(Path(out).resolve() / f"{name.replace(':', '-')}.png")
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    out, names = sys.argv[1], sys.argv[2:]
    for n in names or [p.stem for p in sorted(MODELS.glob("*.glb"))]:
        render(n, out)
