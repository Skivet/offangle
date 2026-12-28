"""Sculpts the hands you see in your own view, with a joint for every knuckle:

    blender -b --factory-startup -P game/tools/make_hands.py -- game/style/people

They are modeled around the wrist: fingers along -Z, the palm down, and the
forearm behind. `hands.gd` bends them. The clothes match `make_people.py`."""

import math
import os
import sys

import bmesh
import bpy
import numpy as np

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from make_people import PI, SHADED, Person, Skin, body, buckle, folds, plate, shadow, sheet, smooth, unit, vec, wrinkled

# Of the left hand: where each finger starts, and how long its bones are.
FINGERS = {
    "Index": (vec(0.0300, 0.001, -0.092), (0.043, 0.027, 0.022), 0.0106),
    "Middle": (vec(0.0100, 0.003, -0.096), (0.047, 0.030, 0.023), 0.0109),
    "Ring": (vec(-0.0105, 0.002, -0.092), (0.043, 0.028, 0.022), 0.0104),
    "Little": (vec(-0.0300, -0.001, -0.083), (0.034, 0.022, 0.020), 0.0094),
}
THUMB = (vec(0.0270, -0.010, -0.034), (0.040, 0.033, 0.025), 0.0128)
THUMB_ALONG = unit(vec(0.62, -0.20, -0.76))
THUMB_BACK = unit(np.cross(np.cross(THUMB_ALONG, vec(0.60, 0.75, 0.10)), THUMB_ALONG))


class Hands(Person):
    """Also remembers which bones carry each point."""

    def __init__(self, name):
        super().__init__(name)
        self.weights = {}
        self.bind = None

    def add(self, part, material, points, faces, *rest, **more):
        super().add(part, material, points, faces, *rest, **more)
        self.weights.setdefault(part, []).append([self.bind(p) for p in points])

    def mirror(self, part, into):
        flip = vec(-1, 1, 1)
        self.parts[into] = [(name, [p * flip for p in points], [face[::-1] for face in faces], *rest) for name, points, faces, *rest in self.parts[part]]
        self.weights[into] = self.weights[part]

    def write(self, folder):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        materials = {}
        for part, chunks in self.parts.items():
            sign = 1.0 if part == "Left" else -1.0
            frame = bpy.data.objects.new(part + "Arm", bpy.data.armatures.new(part + "Arm"))
            bpy.context.scene.collection.objects.link(frame)
            bpy.context.view_layer.objects.active = frame
            bpy.ops.object.mode_set(mode="EDIT")
            for name, (parent, at) in bones().items():
                bone = frame.data.edit_bones.new(name)
                head = (at[0] * sign, -at[2], at[1])
                bone.head, bone.tail = head, (head[0], head[1] + 0.02, head[2])
                if parent:
                    bone.parent = frame.data.edit_bones[parent]
            bpy.ops.object.mode_set(mode="OBJECT")
            names = sorted({chunk[0] for chunk in chunks})
            order = list(bones())
            mesh = bpy.data.meshes.new(part)
            for name in names:
                materials[name] = materials.get(name) or bpy.data.materials.new(name)
                mesh.materials.append(materials[name])
            whole = bmesh.new()
            layer = whole.verts.layers.float_color.new("paint")
            carried = whole.verts.layers.deform.new()
            plain = []
            for (name, points, faces, *_), weights in zip(chunks, self.weights[part]):
                corners = [whole.verts.new((p[0], -p[2], p[1])) for p in points]
                if name in SHADED:
                    plain += corners
                for corner, share in zip(corners, weights):
                    corner[layer] = (1.0, 1.0, 1.0, 1.0)
                    for bone, weight in share.items():
                        if weight > 0.001:
                            corner[carried][order.index(bone)] = weight
                made = []
                for face in faces:
                    kept = [corners[i] for i in dict.fromkeys(face)]
                    if len(kept) > 2:
                        try:
                            made.append(whole.faces.new(kept))
                        except ValueError:
                            pass
                for face in made:
                    face.material_index = names.index(name)
                    face.smooth = True
                bmesh.ops.recalc_face_normals(whole, faces=made)
            bmesh.ops.triangulate(whole, faces=whole.faces[:])
            shadow(whole, plain, layer, 0.020)
            whole.to_mesh(mesh)
            whole.free()
            mesh.color_attributes.active_color_index = 0
            mesh.color_attributes.render_color_index = 0
            mesh.set_sharp_from_angle(angle=math.radians(50))
            model = bpy.data.objects.new(part, mesh)
            bpy.context.scene.collection.objects.link(model)
            for bone in order:
                model.vertex_groups.new(name=bone)
            model.parent = frame
            model.modifiers.new("Armature", "ARMATURE").object = frame
            print(f"HAND {self.name} {part}: {len(mesh.polygons)} triangles")
        bpy.ops.export_scene.gltf(
            filepath=f"{folder}/{self.name}.glb", export_format="GLB", export_yup=True,
            export_texcoords=False, export_vertex_color="ACTIVE", export_animations=False, export_skins=True, export_apply=False)


def bones():
    """Name: (parent, where it turns)."""
    made = {"Hand": (None, vec(0, 0, 0)), "Forearm": ("Hand", vec(0, 0, 0))}
    for name, (base, lengths, _) in {**FINGERS, "Thumb": THUMB}.items():
        along = THUMB_ALONG if name == "Thumb" else vec(0, 0, -1)
        parent, at = "Hand", base
        for i in range(3):
            made[f"{name}{i + 1}"] = (parent, at)
            parent, at = f"{name}{i + 1}", at + along * lengths[i]
    return made


def digit(p, part, name, material, pad, trim):
    """A finger of a glove, thicker at its knuckles."""
    base, (a, b, c), r = THUMB if name == "Thumb" else FINGERS[name]
    along, back = (THUMB_ALONG, THUMB_BACK) if name == "Thumb" else (vec(0, 0, -1), vec(0, 1, 0))
    side = np.cross(along, back)
    ends = (0.0, a, a + b)

    def bind(point):
        t = float(np.dot(point - base, along))
        bent = [smooth(end - 0.008, end + 0.008, t) for end in ends]
        chain = ["Hand"] + [f"{name}{i}" for i in (1, 2, 3)]
        share = {chain[0]: 1 - bent[0]}
        for i in range(3):
            share[chain[i + 1]] = bent[i] - (bent[i + 1] if i < 2 else 0.0)
        return share

    p.bind = bind
    skin = Skin([(-0.014, r * 0.98, r * 0.92, r), (0.0, r * 1.06, r * 1.08, r), (a * 0.5, r * 0.98, r * 0.95, r * 1.06), (a, r * 1.0, r * 1.08, r * 0.92),
                 (a + b * 0.5, r * 0.92, r * 0.90, r * 0.98), (a + b, r * 0.92, r * 0.99, r * 0.86), (a + b + c * 0.55, r * 0.86, r * 0.82, r * 0.90), (a + b + c - r * 0.6, r * 0.70, r * 0.66, r * 0.74)],
                lambda t: base + along * t, lambda t: (side, back))
    body(p, part, material, skin, 0, 12, r * 0.62, levels=[-0.014, 0.0, 0.007, a * 0.5, a - 0.007, a, a + 0.007, a + b * 0.5, a + b - 0.006, a + b, a + b + 0.006, a + b + c - r * 0.6])
    # A pad on the back of the first two bones, and a seam at the last one.
    wide = r * 0.62
    for low, high in ((0.010, a - 0.010), (a + 0.009, a + b - 0.007)):
        half = (high - low) / 2
        plate(p, part, pad, skin.around((low + high) / 2, 0.0), [(-wide, -half), (wide, -half), (wide * 0.9, half), (-wide * 0.9, half)], 0.0024, 0.0012, 0.25, base=-0.002)
    sheet(p, part, trim, skin, a + b + 0.0035, a + b + 0.0065, lift=0.0007, thick=0.002, rows=1, sides=12, soft=0.0004)


def glove(p, part, material="dark", pad="gear", guard="plate"):
    for name in [*FINGERS, "Thumb"]:
        digit(p, part, name, material, pad, pad)
    p.bind = lambda point: {"Hand": smooth(0.030, -0.004, point[2]), "Forearm": 1 - smooth(0.030, -0.004, point[2])} if point[2] > -0.004 else {"Hand": 1.0}
    palm = Skin([(-0.030, 0.0270, 0.0215, 0.0215), (-0.010, 0.0275, 0.0200, 0.0200), (0.015, 0.0310, 0.0180, 0.0195, 0.9), (0.045, 0.0385, 0.0160, 0.0190, 0.85), (0.075, 0.0415, 0.0145, 0.0165, 0.80), (0.096, 0.0400, 0.0115, 0.0135, 0.80)],
                lambda t: vec(0, 0, -t), lambda t: (vec(1, 0, 0), vec(0, 1, 0)))
    body(p, part, material, palm, 12, 24, 0.008)
    # The ball of the thumb moves along with it a little.
    root, start = vec(0.010, -0.009, -0.008), THUMB[0] + THUMB_ALONG * 0.010
    ball = Skin([(0.0, 0.013, 0.012, 0.012), (0.45, 0.0180, 0.0165, 0.0165), (1.0, 0.0135, 0.0135, 0.0135)], lambda t: root + (start - root) * t, lambda t: (unit(np.cross(start - root, THUMB_BACK)), THUMB_BACK))
    p.bind = lambda point: {"Hand": 1 - 0.6 * smooth(0.0, 0.045, np.linalg.norm(point - root)), "Thumb1": 0.6 * smooth(0.0, 0.045, np.linalg.norm(point - root))}
    body(p, part, material, ball, 7, 14, 0.008)
    p.bind = lambda point: {"Hand": 1.0}
    # A hard guard over the knuckles, a pad in the palm, and a strap.
    back = palm.around(0.066, 0.0)
    plate(p, part, guard, back, [(-0.032, -0.012), (-0.020, -0.022), (0.022, -0.022), (0.033, -0.012), (0.036, 0.016), (0.028, 0.024), (-0.028, 0.022), (-0.036, 0.012)], 0.0052, 0.0022, 0.16, base=-0.003)
    for x in (-0.018, 0.0, 0.018):
        plate(p, part, material, back, [(x - 0.0014, -0.012), (x + 0.0014, -0.012), (x + 0.0014, 0.012), (x - 0.0014, 0.012)], 0.0056, 0.0004, 0.1, base=0.002)
    sheet(p, part, pad, palm, 0.022, 0.084, PI - 0.95, PI + 0.95, 0.0018, 0.004, 3, 10)
    sheet(p, part, pad, palm, -0.004, 0.012, lift=0.0022, thick=0.005, rows=1, sides=24)
    plate(p, part, "metal", palm.around(0.004, 0.35), [(-0.007, -0.0060), (0.007, -0.0060), (0.007, 0.0060), (-0.007, 0.0060)], 0.0044, 0.0010, 0.2, base=0.0)


def warden():
    p = Hands("hands_warden")
    glove(p, "Left")
    p.bind = lambda point: {"Forearm": 1.0}
    place = (lambda t: vec(0, 0, t), lambda t: (vec(1, 0, 0), vec(0, 1, 0)))
    sleeve = wrinkled([(0.030, 0.0350, 0.0310, 0.0310), (0.060, 0.0390, 0.0350, 0.0350), (0.130, 0.0480, 0.0440, 0.0440), (0.220, 0.0530, 0.0510, 0.0510), (0.340, 0.0560, 0.0560, 0.0560), (0.540, 0.0600, 0.0600, 0.0600)],
                      folds([(0.075, 0.022, 3, 0.4), (0.170, 0.045, 2, 1.0), (0.270, 0.050, 2, 2.2)], 0.0022), *place)
    body(p, "Left", "cloth", sleeve, 26, 26, 0.004)
    sheet(p, "Left", "dark", sleeve, 0.028, 0.052, lift=0.0030, thick=0.007, rows=1, sides=26)
    # The guard on the forearm, with a strip of the team's color.
    sheet(p, "Left", "plate", sleeve, 0.082, 0.132, -0.92, 0.92, 0.0075, 0.007, 2, 14, lambda a: 0.010 * (a / 0.92) ** 2, soft=0.002)
    sheet(p, "Left", "plate", sleeve, 0.138, 0.215, -0.92, 0.92, 0.0070, 0.007, 3, 14, lambda a: 0.010 * (a / 0.92) ** 2, soft=0.002)
    sheet(p, "Left", "gear", sleeve, 0.150, 0.200, -0.46, 0.46, 0.0092, 0.004, 2, 8, soft=0.001)
    sheet(p, "Left", "team", sleeve, 0.104, 0.110, -0.50, 0.50, 0.0088, 0.003, 1, 8, soft=0.0005)
    for t in (0.100, 0.176):
        sheet(p, "Left", "dark", sleeve, t, t + 0.016, 0.90, 2 * PI - 0.90, 0.0028, 0.005, 1, 18)
    p.mirror("Left", "Right")
    return p


if __name__ == "__main__":
    folder = sys.argv[sys.argv.index("--") + 1]
    warden().write(folder)
