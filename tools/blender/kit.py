"""Small modelling kit on top of Blender (bpy) for FivePlay's models.

Everything is written in the game's own space: metres, +Y up, +Z forward,
+X to the model's left. `Model` collects parts (boxes, tubes, plates, rocks),
bevels them, bakes soft shadows (ambient occlusion) into the vertex colours
and makes a Blender object; Blender then writes the .glb files.
"""
import math
import random

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector, noise
from mathutils.bvhtree import BVHTree

# Material name: sRGB colour, metallic, roughness, glow (emission strength).
MATERIALS = {
    # Guns and gear. The game repaints "paint" with weapon skins.
    "paint": ((0.50, 0.54, 0.60), 0.25, 0.50, 0),
    "gunmetal": ((0.17, 0.18, 0.21), 0.55, 0.42, 0),
    "steel": ((0.62, 0.65, 0.70), 0.75, 0.32, 0),
    "polymer": ((0.10, 0.105, 0.12), 0.0, 0.72, 0),
    "accent": ((0.93, 0.36, 0.08), 0.1, 0.50, 0),
    "brass": ((0.86, 0.62, 0.22), 0.8, 0.30, 0),
    "wood": ((0.46, 0.27, 0.15), 0.0, 0.62, 0),
    "lens": ((0.10, 0.70, 1.00), 0.0, 0.15, 2.0),
    "glow": ((0.10, 0.75, 1.00), 0.0, 0.40, 4.0),
    # The Sentinel. The game gives "team" the player's colour.
    "suit": ((0.27, 0.30, 0.36), 0.0, 0.85, 0),
    "armour": ((0.80, 0.82, 0.86), 0.1, 0.45, 0),
    "armour-dark": ((0.38, 0.42, 0.49), 0.3, 0.50, 0),
    "glove": ((0.09, 0.10, 0.12), 0.0, 0.80, 0),
    "team": ((0.12, 0.45, 0.90), 0.0, 0.40, 1.5),
    "visor": ((0.15, 0.85, 1.00), 0.0, 0.15, 3.0),
    # Sector 05.
    "hull": ((0.52, 0.56, 0.62), 0.2, 0.60, 0),
    "hull-dark": ((0.20, 0.23, 0.28), 0.2, 0.65, 0),
    "cargo": ((0.80, 0.37, 0.18), 0.05, 0.60, 0),
    "cargo-blue": ((0.16, 0.38, 0.55), 0.05, 0.60, 0),
    "hazard": ((0.95, 0.70, 0.10), 0.0, 0.60, 0),
    "light": ((0.45, 0.85, 1.00), 0.0, 0.40, 4.0),
    "warm-light": ((1.00, 0.55, 0.18), 0.0, 0.40, 4.0),
    # Foundry and the range.
    "yard-rust": ((0.66, 0.25, 0.12), 0.05, 0.70, 0),
    "yard-teal": ((0.10, 0.44, 0.48), 0.05, 0.70, 0),
    "yard-steel": ((0.30, 0.31, 0.34), 0.25, 0.60, 0),
    "concrete": ((0.47, 0.46, 0.46), 0.0, 0.95, 0),
    # Skyreach and Timberline.
    "grass": ((0.36, 0.62, 0.24), 0.0, 0.95, 0),
    "blade": ((0.42, 0.70, 0.25), 0.0, 0.95, 0),
    "leaf": ((0.30, 0.56, 0.22), 0.0, 0.95, 0),
    "needle": ((0.16, 0.42, 0.26), 0.0, 0.95, 0),
    "bark": ((0.40, 0.26, 0.17), 0.0, 0.95, 0),
    "cut-wood": ((0.80, 0.62, 0.40), 0.0, 0.85, 0),
    "stone": ((0.68, 0.62, 0.53), 0.0, 0.90, 0),
    "stone-dark": ((0.50, 0.46, 0.40), 0.0, 0.92, 0),
    "rock": ((0.52, 0.52, 0.53), 0.0, 0.92, 0),
    "cliff": ((0.60, 0.44, 0.33), 0.0, 0.95, 0),
    "soil": ((0.44, 0.30, 0.20), 0.0, 0.95, 0),
    "cloud": ((0.97, 0.98, 1.00), 0.0, 1.00, 0.45),
    # Glacier.
    "snow": ((0.90, 0.94, 1.00), 0.0, 0.90, 0),
    "ice": ((0.50, 0.74, 0.90), 0.1, 0.25, 0.04),
    "station": ((0.74, 0.77, 0.80), 0.1, 0.55, 0),
    "station-trim": ((0.84, 0.36, 0.10), 0.05, 0.55, 0),
    # Zombies.
    "undead": ((0.42, 0.55, 0.36), 0.0, 0.80, 0),
    "rags": ((0.24, 0.23, 0.30), 0.0, 0.95, 0),
    "gore": ((0.40, 0.07, 0.07), 0.0, 0.60, 0),
    "bone": ((0.82, 0.78, 0.64), 0.0, 0.75, 0),
    "undead-eye": ((1.00, 0.45, 0.05), 0.0, 0.40, 5.0),
    # Downtown.
    "asphalt": ((0.115, 0.12, 0.14), 0.0, 0.85, 0),
    "paving": ((0.36, 0.37, 0.41), 0.0, 0.85, 0),
    "brick": ((0.42, 0.20, 0.16), 0.0, 0.90, 0),
    "facade": ((0.36, 0.36, 0.42), 0.0, 0.85, 0),
    "city-trim": ((0.17, 0.18, 0.22), 0.2, 0.60, 0),
    "glass": ((0.06, 0.09, 0.14), 0.3, 0.12, 0),
    "night-glass": ((0.10, 0.13, 0.22), 0.2, 0.35, 0.12),
    "cool-light": ((0.62, 0.82, 1.00), 0.0, 0.40, 2.2),
    "sign-red": ((1.00, 0.12, 0.10), 0.0, 0.40, 2.5),
    "neon-pink": ((1.00, 0.16, 0.62), 0.0, 0.40, 5.0),
    "neon-blue": ((0.12, 0.72, 1.00), 0.0, 0.40, 5.0),
    "tag-paint": ((0.50, 0.12, 0.85), 0.0, 0.70, 0.5),
    "car": ((0.62, 0.07, 0.08), 0.25, 0.30, 0),
    "taxi": ((0.95, 0.66, 0.06), 0.15, 0.35, 0),
    "bus": ((0.08, 0.30, 0.62), 0.15, 0.35, 0),
    "water": ((0.12, 0.42, 0.60), 0.1, 0.10, 0.5),
    # Metro.
    "metro-tile": ((0.78, 0.80, 0.80), 0.0, 0.35, 0),
    "metro-line": ((0.42, 0.10, 0.72), 0.0, 0.40, 0.15),
    "train": ((0.60, 0.63, 0.68), 0.45, 0.35, 0),
    "station-light": ((0.90, 0.95, 1.00), 0.0, 0.40, 3.0),
    "void": ((0.01, 0.01, 0.014), 0.0, 1.00, 0),
    # Haven.
    "barn-red": ((0.50, 0.13, 0.10), 0.0, 0.85, 0),
    "barn-white": ((0.86, 0.84, 0.78), 0.0, 0.80, 0),
    "clap-blue": ((0.33, 0.47, 0.58), 0.0, 0.80, 0),
    "shingle": ((0.25, 0.26, 0.30), 0.0, 0.90, 0),
    "hay": ((0.86, 0.67, 0.28), 0.0, 0.95, 0),
    "glider": ((0.42, 0.16, 0.86), 0.0, 0.70, 0.25),
    "glider-trim": ((0.95, 0.95, 0.97), 0.0, 0.70, 0.1),
    # Supplies.
    "med": ((0.90, 0.93, 0.92), 0.0, 0.50, 0.25),
    "med-green": ((0.10, 0.78, 0.33), 0.0, 0.45, 1.6),
    "ammo": ((0.42, 0.44, 0.24), 0.05, 0.65, 0.15),
    "ammo-glow": ((1.00, 0.62, 0.12), 0.0, 0.45, 2.2),
}


def linear(c):
    return tuple(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c)


def material(name):
    mat = bpy.data.materials.get(name)
    if mat:
        return mat
    colour, metallic, roughness, glow = MATERIALS[name]
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.use_backface_culling = name != "blade"
    nodes = mat.node_tree
    bsdf = nodes.nodes["Principled BSDF"]
    base = (*linear(colour), 1)
    # The baked shadows (vertex colours) multiply the colour, as in the game.
    mix = nodes.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.blend_type = "MULTIPLY"
    mix.inputs["Factor"].default_value = 1
    mix.inputs[7].default_value = base
    shade = nodes.nodes.new("ShaderNodeVertexColor")
    shade.layer_name = "Color"
    nodes.links.new(shade.outputs["Color"], mix.inputs[6])
    nodes.links.new(mix.outputs[2], bsdf.inputs["Base Color"])
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    if glow:
        bsdf.inputs["Emission Color"].default_value = base
        bsdf.inputs["Emission Strength"].default_value = glow
    mat.diffuse_color = base
    return mat


def to_blender(v):
    """Game space (Y up, Z forward) to Blender's (Z up, -Y forward)."""
    return Vector((v[0], -v[2], v[1]))


def rotation(rot):
    """Euler angles in degrees, in game space."""
    return Euler([math.radians(a) for a in rot], "XYZ").to_matrix().to_4x4()


AXES = {
    "y": Matrix.Rotation(math.radians(-90), 4, "X"),
    "z": Matrix.Identity(4),
    "x": Matrix.Rotation(math.radians(90), 4, "Y"),
}


class Model:
    def __init__(self, name, ao=0.25, strength=0.75, seed=1):
        self.name = name
        self.ao, self.strength = ao, strength
        self.rng = random.Random(seed)
        self.verts, self.faces, self.mats, self.tints, self.flat = [], [], [], [], []
        self.stack = [Matrix.Identity(4)]
        self.size = None
        self.far = False

    # -- Placing groups of parts -------------------------------------------
    def push(self, at=(0, 0, 0), rot=(0, 0, 0), scale=1.0):
        m = Matrix.Translation(at) @ rotation(rot) @ Matrix.Scale(scale, 4)
        self.stack.append(self.stack[-1] @ m)

    def pop(self):
        self.stack.pop()

    def _add(self, bm, mat, tint=1.0, flat=False, bevel=0.0, at=(0, 0, 0), rot=(0, 0, 0), segments=1):
        if bevel:
            bmesh.ops.bevel(
                bm, geom=[e for e in bm.edges if len(e.link_faces) == 2 and e.calc_face_angle(0) > 0.6],
                offset=bevel, segments=segments, affect="EDGES", profile=0.6, clamp_overlap=True,
            )
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        m = self.stack[-1] @ Matrix.Translation(at) @ rotation(rot)
        start = len(self.verts)
        bm.verts.index_update()
        self.verts += [m @ v.co for v in bm.verts]
        for f in bm.faces:
            self.faces.append([start + v.index for v in f.verts])
            self.mats.append(mat)
            self.flat.append(flat)
        self.tints += [tint(v.co) if callable(tint) else tint for v in bm.verts]
        bm.free()

    # -- Shapes ------------------------------------------------------------
    def box(self, mat, at, size, bevel=0.0, rot=(0, 0, 0), top=(1, 1), **kw):
        """A box; `top` scales its upper face (x, z) for tapered ones."""
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1)
        for v in bm.verts:
            up = v.co.y > 0
            v.co = Vector((
                v.co.x * size[0] * (top[0] if up else 1), v.co.y * size[1],
                v.co.z * size[2] * (top[1] if up else 1),
            ))
        self._add(bm, mat, bevel=bevel, at=at, rot=rot, **kw)

    def tube(self, mat, at, r, length, axis="z", sides=12, r2=None, hole=0.0, bevel=0.0, rot=(0, 0, 0), **kw):
        """A cylinder or cone along `axis`; `r2` is the far end's radius,
        `hole` the radius of a recess in the far end."""
        bm = bmesh.new()
        r2 = r if r2 is None else r2
        bmesh.ops.create_cone(bm, cap_ends=True, segments=sides, radius1=r, radius2=max(r2, 1e-4), depth=length)
        if hole:
            cap = max(bm.faces, key=lambda f: f.calc_center_median().z)
            bmesh.ops.inset_region(bm, faces=[cap], thickness=r2 - hole)
            bmesh.ops.translate(bm, verts=cap.verts, vec=(0, 0, -min(length * 0.5, hole * 2)))
        bmesh.ops.transform(bm, matrix=AXES[axis], verts=bm.verts)
        self._add(bm, mat, bevel=bevel, at=at, rot=rot, **kw)

    def plate(self, mat, outline, width, x=0.0, bevel=0.0, **kw):
        """A side view (z, y points) with a thickness: most of a gun."""
        bm = bmesh.new()
        side = [bm.verts.new((-width / 2, y, z)) for z, y in outline]
        face = bm.faces.new(side)
        out = bmesh.ops.extrude_face_region(bm, geom=[face])
        moved = [v for v in out["geom"] if isinstance(v, bmesh.types.BMVert)]
        bmesh.ops.translate(bm, verts=moved, vec=(width, 0, 0))
        self._add(bm, mat, bevel=bevel, at=(x, 0, 0), **kw)

    def ball(self, mat, at, size, detail=2, rough=0.0, freq=1.5, flat=False, rot=(0, 0, 0), floor=None, **kw):
        """A sphere squashed to `size`, optionally lumpy (`rough`) and cut
        off flat below `floor` (in its own height, -0.5..0.5)."""
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=0.5)
        shift = Vector([self.rng.uniform(-50, 50) for _ in range(3)])
        for v in bm.verts:
            if rough:
                v.co *= 1 + rough * noise.noise(v.co * freq * 2 + shift)
            if floor is not None:
                v.co.y = max(v.co.y, floor)
            v.co = Vector((v.co.x * size[0], v.co.y * size[1], v.co.z * size[2]))
        self._add(bm, mat, at=at, rot=rot, flat=flat, **kw)

    def rock(self, mat, at, size, cuts=3, rough=0.12, freq=1.3, inward=True, keep=None, square=0.75, flat=True, rot=(0, 0, 0), **kw):
        """A box turned into rock: subdivided and pushed in by noise, so it
        never sticks out of `size`. `keep(v)` protects points (0..1 box)."""
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1)
        bmesh.ops.subdivide_edges(bm, edges=bm.edges, cuts=cuts, use_grid_fill=True)
        shift = Vector([self.rng.uniform(-50, 50) for _ in range(3)])
        scale = Vector(size)
        for v in bm.verts:
            if keep and keep(v.co):
                v.co = Vector(a * b for a, b in zip(v.co, scale))
                continue
            ballish = v.co.normalized() * 0.5 * 1.25
            p = v.co * square + ballish * (1 - square)
            p = Vector(max(-0.5, min(0.5, c)) for c in p)
            n = noise.noise(v.co * freq * 2 + shift) * 0.5 + 0.5
            p *= 1 - rough * n
            v.co = Vector(a * b for a, b in zip(p, scale))
        self._add(bm, mat, at=at, rot=rot, flat=flat, **kw)

    def mesh(self, mat, verts, faces, **kw):
        bm = bmesh.new()
        vs = [bm.verts.new(v) for v in verts]
        for f in faces:
            bm.faces.new([vs[i] for i in f])
        at = kw.pop("at", (0, 0, 0))
        self._add(bm, mat, at=at, **kw)

    # -- Finishing ---------------------------------------------------------
    def bounds(self):
        lo = Vector(min(v[i] for v in self.verts) for i in range(3))
        hi = Vector(max(v[i] for v in self.verts) for i in range(3))
        return lo, hi

    def fit(self, size):
        """Stretches the finished model to exactly `size`, standing on the
        ground. Model at the size it has in the game, so shadows are right."""
        self.size = size

    def build(self, collection=None, pivot=(0, 0, 0)):
        """Makes the Blender object, with `pivot` as its origin."""
        mesh = bpy.data.meshes.new(self.name)
        pivot = Vector(pivot)
        mesh.from_pydata([to_blender(v - pivot) for v in self.verts], [], self.faces)
        names = sorted(set(self.mats))
        for n in names:
            mesh.materials.append(material(n))
        for poly, mat, flat in zip(mesh.polygons, self.mats, self.flat):
            poly.material_index = names.index(mat)
            poly.use_smooth = not flat
        mesh.set_sharp_from_angle(angle=math.radians(50))
        mesh.validate()
        self._shade(mesh)
        if self.size:
            lo, hi = self.bounds()
            for v, src in zip(mesh.vertices, self.verts):
                t = [(src[i] - lo[i]) / (hi[i] - lo[i]) - (0 if i == 1 else 0.5) for i in range(3)]
                v.co = to_blender([a * b for a, b in zip(t, self.size)])
            mesh.update()
        obj = bpy.data.objects.new(self.name, mesh)
        (collection or bpy.context.scene.collection).objects.link(obj)
        if not all(self.flat):
            normals = obj.modifiers.new("Normals", "WEIGHTED_NORMAL")
            normals.keep_sharp = True
        return obj

    def _shade(self, mesh):
        """Soft shadows in corners and under edges, per vertex."""
        verts = [v.co.copy() for v in mesh.vertices]
        tree = BVHTree.FromPolygons(verts, [list(p.vertices) for p in mesh.polygons])
        rays = []
        for i in range(28):
            z = (i + 0.5) / 28
            a = i * 2.399963
            r = math.sqrt(1 - z * z)
            rays.append(Vector((math.cos(a) * r, math.sin(a) * r, z)))
        normals = [Vector() for _ in verts]
        for p in mesh.polygons:
            for i in p.vertices:
                normals[i] += p.normal * p.area
        colours = mesh.color_attributes.new("Color", "BYTE_COLOR", "POINT")
        mesh.color_attributes.active_color = colours
        for i, (v, n) in enumerate(zip(verts, normals)):
            n = n.normalized() if n.length else Vector((0, 0, 1))
            turn = n.to_track_quat("Z", "Y")
            hidden = total = 0.0
            for ray in rays:
                hit = tree.ray_cast(v + n * self.ao * 0.012, turn @ ray, self.ao)
                total += ray.z
                if hit[0] is not None:
                    hidden += ray.z * (1 - hit[3] / self.ao) ** 0.5
            light = 1 - self.strength * hidden / total
            t = self.tints[i]
            t = (t, t, t) if isinstance(t, (int, float)) else t
            colours.data[i].color = (*(min(1, light * c) for c in t), 1)


def export(objects, path, animations=False):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objects:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    options = {}
    if animations:
        options = dict(
            export_animation_mode="NLA_TRACKS", export_force_sampling=False,
            export_optimize_animation_size=True,
        )
    bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", use_selection=True, export_yup=True,
        export_apply=True, export_texcoords=False, export_normals=True,
        export_vertex_color="ACTIVE", export_animations=animations, export_cameras=False,
        export_lights=False, **options,
    )
