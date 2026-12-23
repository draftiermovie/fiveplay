"""Builds every FivePlay model in Blender and writes the .glb files.

    blender --background --python tools/blender/build.py
    pip install bpy && python tools/blender/build.py     # without Blender

Writes assets/models/*.glb, and art/*.blend to look at and edit by hand."""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))
import bpy

import glacier
import guns
import scenery
import sentinel
from kit import export

MODELS = ROOT / "assets" / "models"
ART = ROOT / "art"


def fresh():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def save(name):
    ART.mkdir(exist_ok=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(ART / name), compress=True)


def family(module, name):
    """Exports each model, then lines them up in one .blend file."""
    fresh()
    objects = []
    for model in module.all_models():
        o = model.build()
        export([o], MODELS / f"{model.name}.glb")
        tris = sum(len(p.vertices) - 2 for p in o.data.polygons)
        print(f"{model.name}: {tris} triangles, {(MODELS / (model.name + '.glb')).stat().st_size // 1024} KB")
        objects.append(o)
    x = 0
    for o in objects:
        w = o.dimensions.x
        o.location.x = x + w / 2
        x += w * 1.2 + 0.1
    save(name)


fresh()
parts = sentinel.build()
export(list(parts.values()), MODELS / "characters" / "sentinel.glb", animations=True)
print("sentinel:", sum(len(p.vertices) - 2 for o in parts.values() if o.data for p in o.data.polygons), "triangles")
# Only the first helmet shows in the .blend; unhide the others to edit them.
for i in range(1, len(sentinel.HELMETS)):
    parts[f"helmet-{i}"].hide_set(True)
save("sentinel.blend")
family(guns, "guns.blend")
family(scenery, "scenery.blend")
family(glacier, "glacier.blend")
