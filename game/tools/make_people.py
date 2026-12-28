"""Sculpts the people in a match and writes one .glb file for each.

    blender -b --factory-startup -P game/tools/make_people.py -- game/style/people

Everything is in meters: x to the right, y up, and people look along -z. Each
file holds the parts that `fighters.gd` moves: Body, Head, ArmL, ArmR, HipL,
HipR, ShinL and ShinR, each around its own joint. ArmL also has bones, for
reloading. Materials only have names here; `people.gd` gives them their colors.

Points may carry paint, which the shaders read as a vertex color. On skin and
eyes, red is how much light gets there and green is how little of a second color
(a blush, a glow) lies on top, so white leaves everything as it is. On hair, red
runs from root to tip, green across a lock, and blue differs for every lock.
"""

import math
import sys

import bmesh
from mathutils.bvhtree import BVHTree
import bpy
import numpy as np
from mathutils import Matrix

PI = math.pi
HIP = 0.8636
KNEE = HIP * 0.49
FOOT = KNEE - HIP
SIDES = (-1.0, 1.0)


def vec(*values):
    return np.array(values, float)


def unit(v):
    return v / max(np.linalg.norm(v), 1e-9)


def curve(keys, values):
    """A smooth curve through points that never overshoots them."""
    keys, values = np.array(keys, float), np.array(values, float)
    if values.ndim == 1:
        values = values[:, None]
    steps = np.diff(keys)[:, None]
    slopes = np.diff(values, axis=0) / steps
    tangents = np.zeros_like(values)
    tangents[0], tangents[-1] = slopes[0], slopes[-1]
    for i in range(1, len(keys) - 1):
        a, b = slopes[i - 1], slopes[i]
        same = a * b > 0
        tangents[i] = np.where(same, 2 * a * b / np.where(same, a + b, 1), 0)

    def at(t):
        t = min(max(t, keys[0]), keys[-1])
        i = min(max(int(np.searchsorted(keys, t)) - 1, 0), len(keys) - 2)
        h = steps[i][0]
        s = (t - keys[i]) / h
        return (
            values[i] * (2 * s**3 - 3 * s**2 + 1)
            + tangents[i] * h * (s**3 - 2 * s**2 + s)
            + values[i + 1] * (-2 * s**3 + 3 * s**2)
            + tangents[i + 1] * h * (s**3 - s**2)
        )

    return at


def spline(points):
    """A rounded path through points, for `t` from 0 to 1."""
    p = np.array(points, float)

    def at(t):
        t = min(max(t, 0.0), 1.0) * (len(p) - 1)
        i = min(int(t), len(p) - 2)
        s = t - i
        a, b, c, d = p[max(i - 1, 0)], p[i], p[i + 1], p[min(i + 2, len(p) - 1)]
        return 0.5 * (2 * b + (c - a) * s + (2 * a - 5 * b + 4 * c - d) * s**2 + (3 * b - a - 3 * c + d) * s**3)

    return at


# What gets soft shadows where things lie on top of each other.
SHADED = {"cloth", "plate", "dark", "gear", "metal", "team", "trim", "mark"}


def shadow(whole, corners, layer, reach=0.055, rays=18):
    """Paints how much of its surroundings each point sees."""
    whole.normal_update()
    tree = BVHTree.FromBMesh(whole)
    ways = []
    for k in range(rays):
        # Spread over a half sphere, more of them straight ahead.
        up, turn = math.sqrt(1 - (k + 0.5) / rays), k * PI * (3 - math.sqrt(5))
        ways.append((up, math.sqrt(1 - up * up) * math.cos(turn), math.sqrt(1 - up * up) * math.sin(turn)))
    for corner in corners:
        n = corner.normal
        side = n.orthogonal().normalized()
        other = n.cross(side)
        start, hidden = corner.co + n * 0.0012, 0.0
        for up, x, y in ways:
            hit = tree.ray_cast(start, n * up + side * x + other * y, reach)
            if hit[0] is not None:
                hidden += 1 - hit[3] / reach
        corner[layer] = (max(1 - 1.5 * hidden / rays, 0.15), 1.0, 1.0, 1.0)


class Person:
    def __init__(self, name):
        self.name = name
        self.parts = {}

    def add(self, part, material, points, faces, paint=None, facing=None, facets=False):
        """`facing` turns the faces of an open surface to one side, and `facets`
        keeps its edges hard."""
        if facing is not None:
            turned = []
            for face in faces:
                a, b, c = (points[face[i]] for i in (0, 1, 2))
                n = np.cross(b - a, c - a)
                if len(face) > 3:
                    n = n + np.cross(c - a, points[face[3]] - a)
                turned.append(face if np.dot(n, facing) > 0 else face[::-1])
            faces = turned
        self.parts.setdefault(part, []).append((material, points, faces, paint, facing is not None, facets))

    def narrow(self, part, share):
        """Makes a part narrower, with everything on it."""
        self.parts[part] = [(name, [p * vec(share, 1, 1) for p in points], *rest) for name, points, *rest in self.parts[part]]

    def write(self, folder):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        materials = {}
        total = 0
        for part, chunks in self.parts.items():
            names = sorted({chunk[0] for chunk in chunks})
            mesh = bpy.data.meshes.new(part)
            for name in names:
                if name not in materials:
                    materials[name] = bpy.data.materials.new(name)
                mesh.materials.append(materials[name])
            whole = bmesh.new()
            layer = whole.verts.layers.float_color.new("paint")
            plain = []
            for name, points, faces, paint, open_side, facets in chunks:
                corners = [whole.verts.new((p[0], -p[2], p[1])) for p in points]
                if not paint and name in SHADED:
                    plain += corners
                for corner, color in zip(corners, paint or [(1.0, 1.0, 1.0)] * len(corners)):
                    corner[layer] = (*color, 1.0)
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
                    face.smooth = not facets
                if not open_side:
                    bmesh.ops.recalc_face_normals(whole, faces=made)
            bmesh.ops.triangulate(whole, faces=whole.faces[:])
            shadow(whole, plain, layer)
            whole.verts.ensure_lookup_table()
            carried = [Arm(-1.0).shares(vec(v.co.x, v.co.z, -v.co.y)) for v in whole.verts] if part == "ArmL" else None
            whole.to_mesh(mesh)
            whole.free()
            mesh.color_attributes.active_color_index = 0
            mesh.color_attributes.render_color_index = 0
            mesh.set_sharp_from_angle(angle=math.radians(50))
            total += len(mesh.polygons)
            model = bpy.data.objects.new(part, mesh)
            bpy.context.scene.collection.objects.link(model)
            if carried:
                self.bend(model, carried)
        bpy.ops.export_scene.gltf(
            filepath=f"{folder}/{self.name}.glb", export_format="GLB", export_yup=True,
            export_texcoords=False, export_vertex_color="ACTIVE", export_animations=False, export_skins=True, export_apply=False)
        print(f"PERSON {self.name}: {total} triangles")

    def bend(self, model, carried):
        """Gives the left arm a shoulder, an elbow and a wrist to turn in."""
        frame = bpy.data.objects.new("LeftArm", bpy.data.armatures.new("LeftArm"))
        bpy.context.scene.collection.objects.link(frame)
        bpy.context.view_layer.objects.active = frame
        bpy.ops.object.mode_set(mode="EDIT")
        arm = Arm(-1.0)
        for name, at in zip(Arm.BONES, (arm.a, arm.b, arm.c)):
            bone = frame.data.edit_bones.new(name)
            bone.head, bone.tail = (at[0], -at[2], at[1]), (at[0], -at[2] + 0.02, at[1])
        bpy.ops.object.mode_set(mode="OBJECT")
        for i, name in enumerate(Arm.BONES):
            group = model.vertex_groups.new(name=name)
            for vertex, shares in enumerate(carried):
                if shares[i] > 0.0:
                    group.add([vertex], shares[i], "REPLACE")
        model.parent = frame
        model.modifiers.new("Armature", "ARMATURE").object = frame


def grid(rows, closed):
    """Points and faces of a surface from rows of points."""
    points = [p for row in rows for p in row]
    wide = len(rows[0])
    faces = []
    for r in range(len(rows) - 1):
        for i in range(wide if closed else wide - 1):
            j = (i + 1) % wide
            faces.append((r * wide + i, r * wide + j, (r + 1) * wide + j, (r + 1) * wide + i))
    return points, faces


class Skin:
    """A surface around a line. `rows` hold: along the line, half width, depth in
    front, depth behind, and how round it is (1 is an oval, less is boxier)."""

    def __init__(self, rows, center=None, axes=None, warp=None):
        rows = sorted((tuple(r) + (1.0,) * (5 - len(r)) for r in rows), key=lambda r: r[0])
        self.low, self.high = rows[0][0], rows[-1][0]
        self.size = curve([r[0] for r in rows], [r[1:] for r in rows])
        self.center = center or (lambda t: vec(0, t, 0))
        self.axes = axes or (lambda t: (vec(1, 0, 0), vec(0, 0, -1)))
        self.warp = warp

    def at(self, t, a, lift=0.0):
        w, f, b, p = self.size(t)
        side, front = self.axes(t)
        s, c = math.sin(a), math.cos(a)
        s = math.copysign(abs(s) ** p, s)
        c = math.copysign(abs(c) ** p, c)
        spot = self.center(t) + side * w * s + front * (f if c > 0 else b) * c
        if self.warp is not None:
            spot = self.warp(spot, t, a)
        return spot + self.out(t, a) * lift if lift else spot

    def out(self, t, a):
        e = 1e-3
        n = np.cross(self.at(t, a + e) - self.at(t, a - e), self.at(min(t + e, self.high), a) - self.at(max(t - e, self.low), a))
        n = unit(n)
        return n if np.dot(n, self.at(t, a) - self.center(t)) > 0 else -n

    def around(self, t0, a0):
        """Maps flat drawings onto the surface: right, up, and out of it."""
        e = 1e-3
        # Distances along the surface, measured in both directions.
        angles = np.linspace(-PI, PI, 241) + a0
        spots = [self.at(t0, a) for a in angles]
        along = np.concatenate([[0], np.cumsum([np.linalg.norm(b - a) for a, b in zip(spots, spots[1:])])])
        along -= along[120]
        rise = np.linalg.norm(self.center(t0 + e) - self.center(t0 - e)) / (2 * e)
        return lambda u, v, l=0.0: self.at(min(max(t0 + v / rise, self.low), self.high), float(np.interp(u, along, angles)), l)

    def front(self, u, v, l=0.0):
        """Maps flat drawings onto the front of a head, as seen from ahead."""
        low, high = -PI / 2, PI / 2
        for _ in range(18):
            a = (low + high) / 2
            if self.at(v, a)[0] < u:
                low = a
            else:
                high = a
        return self.at(v, a, l)


def body(person, part, material, skin, rows=20, sides=28, dome=0.012, paint=None, levels=None, angles=None):
    """`levels` and `angles` place the rows and columns by hand, closer together
    where it matters."""
    angles = angles if angles is not None else [2 * PI * i / sides for i in range(sides)]
    sides = len(angles)
    lines = []
    ends = []
    for end, sign in ((skin.low, -1), (skin.high, 1)):
        middle = skin.center(end)
        e = (skin.high - skin.low) * 1e-3
        along = unit(skin.center(end) - skin.center(end - sign * e))
        rings = []
        for k in range(1, 3):
            turn = k / 2 * PI / 2
            rings.append([middle + (skin.at(end, angles[i]) - middle) * max(math.cos(turn), 0.02) + along * dome * math.sin(turn)
                          for i in range(sides)])
        ends.append(rings)
    lines += ends[0][::-1]
    for t in levels if levels is not None else [skin.low + (skin.high - skin.low) * r / rows for r in range(rows + 1)]:
        lines.append([skin.at(t, a) for a in angles])
    lines += ends[1]
    points, faces = grid(lines, True)
    faces.append(tuple(range(sides)))
    faces.append(tuple(range(len(points) - sides, len(points))))
    person.add(part, material, points, faces, [paint(p) for p in points] if paint else None)


def sheet(person, part, material, skin, low, high, start=-PI, end=PI, lift=0.004, thick=0.006, rows=8, sides=40, tilt=None, soft=0.0015, level=False):
    """Cloth, a strap or a shell over part of a surface. `lift` may depend on the
    height and the angle, and `tilt` moves it up depending on the angle. The
    upper edge stays `level` if asked to."""
    raise_by = lift if callable(lift) else lambda t, a: lift
    shift = tilt or (lambda a: 0.0)
    whole = end - start > 2 * PI - 1e-6
    count = sides if whole else sides + 1
    angles = [start + (end - start) * i / sides for i in range(count)]
    rounded = [(0.0, soft)] + [(k / rows, 0.0) for k in range(1, rows)] + [(1.0, soft)]
    if rows == 1:
        rounded = [(0.0, soft), (0.12, 0.0), (0.88, 0.0), (1.0, soft)]
    loops = []
    for share, less in rounded:
        t = low + (high - low) * share
        loops.append([skin.at(t + shift(a) * (1 - share if level else 1), a, raise_by(t, a) - less) for a in angles])
    # The inside is hardly ever seen.
    inner = rounded[::-1] if rows < 4 else rounded[::-1][::3] + ([rounded[0]] if (len(rounded) - 1) % 3 else [])
    for share, _ in inner:
        t = low + (high - low) * share
        loops.append([skin.at(t + shift(a) * (1 - share if level else 1), a, raise_by(t, a) - thick) for a in angles])
    loops.append(loops[0])
    wide = len(angles)
    points = [p for loop in loops[:-1] for p in loop]
    faces = []
    n = len(loops) - 1
    for r in range(n):
        for i in range(wide if whole else wide - 1):
            j = (i + 1) % wide
            k = (r + 1) % n
            faces.append((r * wide + i, r * wide + j, k * wide + j, k * wide + i))
    if not whole:
        for i in (0, wide - 1):
            faces.append(tuple(r * wide + i for r in range(n)))
    person.add(part, material, points, faces)


def smooth_outline(outline, corner=0.25, steps=2):
    """Rounds the corners of an outline."""
    made = []
    n = len(outline)
    for i in range(n):
        a, b, c = vec(*outline[i - 1]), vec(*outline[i]), vec(*outline[(i + 1) % n])
        start, end = b + (a - b) * corner, b + (c - b) * corner
        for k in range(steps + 1):
            s = k / steps
            made.append((1 - s) ** 2 * start + 2 * s * (1 - s) * b + s**2 * end)
    return made


def plate(person, part, material, place, outline, lift=0.008, bevel=0.003, corner=0.12, mirror=1.0, base=-0.004, at=(0, 0)):
    """A shape drawn flat and laid onto a surface."""
    edge = smooth_outline(outline, corner) if corner else [vec(*p) for p in outline]
    # Long edges need points in between to follow the surface.
    fine = []
    for i, p in enumerate(edge):
        q = edge[(i + 1) % len(edge)]
        parts = max(1, int(np.linalg.norm(q - p) / 0.018))
        fine += [p + (q - p) * k / parts for k in range(parts)]
    middle = sum(fine) / len(fine)
    reach = max(np.linalg.norm(p - middle) for p in fine)
    inset = min(bevel / reach, 0.6)
    layers = [(1.0, base), (1.0, lift - bevel), (1 - inset, lift)] + [((1 - inset) * s, lift) for s in ((0.66, 0.28) if reach > 0.03 else (0.45,))]
    loops = [[place(mirror * (at[0] + q[0]), at[1] + q[1], l) for q in (middle + (p - middle) * s for p in fine)] for s, l in layers]
    points, faces = grid(loops, True)
    n = len(fine)
    faces.append(tuple(range(n)))
    faces.append(tuple(range(len(points) - n, len(points))))
    person.add(part, material, points, faces)


def stripe(person, part, material, place, path, widths, lift=0.002, base=-0.001, steps=16, mirror=1.0, at=(0, 0)):
    """A line of changing width, laid onto a surface."""
    line = spline([p + (0,) for p in path])
    width = curve(np.linspace(0, 1, len(widths)), widths)
    loops = []
    for i in range(steps + 1):
        t = i / steps
        here = line(t)[:2]
        along = unit(line(min(t + 0.01, 1))[:2] - line(max(t - 0.01, 0))[:2])
        out = vec(-along[1], along[0]) * width(t)[0]
        loops.append([place(mirror * (at[0] + q[0]), at[1] + q[1], l) for q, l in
                      ((here - out, base), (here - out, lift), (here + out, lift), (here + out, base))])
    points, faces = grid(loops, True)
    faces += [(0, 1, 2, 3), tuple(range(len(points) - 4, len(points)))]
    person.add(part, material, points, faces)


def strand(person, part, material, points, widths, out, flat=0.42, steps=14, sides=8, ridge=0.25):
    """A lock of hair, a finger or a cord along a path. `out` is a direction, or
    gives one for each point."""
    line = spline(points)
    width = curve(np.linspace(0, 1, len(widths)), widths)
    loops = []
    for i in range(steps + 1):
        t = i / steps
        p = line(t)
        along = unit(line(min(t + 0.02, 1)) - line(max(t - 0.02, 0)))
        away = out(p) if callable(out) else out
        side = unit(np.cross(along, away))
        away = np.cross(side, along)
        w = width(t)[0]
        loop = []
        for k in range(sides):
            a = 2 * PI * k / sides
            c = math.cos(a)
            loop.append(p + side * math.sin(a) * w + away * w * flat * (c + (ridge * c**3 if c > 0 else 0)))
        loops.append(loop)
    made, faces = grid(loops, True)
    faces += [tuple(range(sides)), tuple(range(len(made) - sides, len(made)))]
    person.add(part, material, made, faces)


def ribbon(person, part, material, points, half, thick, steps=54):
    """A flat strap along points on a body, facing away from its middle."""
    path = spline(points)
    rows = []
    for k in range(steps + 1):
        t = k / steps
        here = path(t)
        ahead = unit(path(min(t + 0.01, 1.0)) - path(max(t - 0.01, 0.0)))
        away = unit(vec(here[0], max(here[1] - 1.36, 0.0) * 2.0, here[2]))
        across = unit(np.cross(ahead, away))
        away = unit(np.cross(across, ahead))
        rows.append([here + across * half + away * thick, here - across * half + away * thick, here - across * half - away * thick, here + across * half - away * thick])
    made, faces = grid(rows, True)
    person.add(part, material, made, faces + [(0, 1, 2, 3), tuple(range(len(made) - 4, len(made)))])


def loop_of(person, part, material, place, w, h, lift=0.006, thick=0.0028, at=(0, 0), corner=0.3):
    """The frame of a buckle, laid onto a surface."""
    outline = smooth_outline([(-w, -h), (w, -h), (w, h), (-w, h)], corner)
    n = len(outline)
    loops = []
    for i in range(n):
        p = outline[i]
        away = unit(p / vec(w, h))
        loop = []
        for k in range(6):
            a = 2 * PI * k / 6
            q = p + away * math.cos(a) * thick
            loop.append(place(at[0] + q[0], at[1] + q[1], lift + math.sin(a) * thick))
        loops.append(loop)
    loops.append(loops[0])
    points, faces = grid(loops[:-1], True)
    faces += [((n - 1) * 6 + i, (n - 1) * 6 + (i + 1) % 6, (i + 1) % 6, i) for i in range(6)]
    person.add(part, material, points, faces)


def buckle(person, part, place, w=0.017, h=0.016, lift=0.007, at=(0, 0)):
    loop_of(person, part, "metal", place, w, h, lift, at=at)
    stripe(person, part, "metal", place, [(-w, 0), (0, 0), (w, 0)], [0.0018] * 3, lift + 0.003, lift - 0.002, 2, at=at)


def block(person, part, material, size, at, turn=(0, 0, 0), bevel=0.004, segments=2):
    """A box with rounded edges."""
    made = bmesh.new()
    bmesh.ops.create_cube(made, size=1.0)
    for v in made.verts:
        v.co = [v.co[i] * size[i] for i in range(3)]
    bmesh.ops.bevel(made, geom=made.edges[:], offset=min(bevel, min(size) * 0.45), segments=segments, affect="EDGES", profile=0.5)
    spin = Matrix.Rotation(turn[1], 3, "Y") @ Matrix.Rotation(turn[0], 3, "X") @ Matrix.Rotation(turn[2], 3, "Z")
    made.verts.index_update()
    points = [np.array(spin @ v.co) + vec(*at) for v in made.verts]
    faces = [tuple(v.index for v in f.verts) for f in made.faces]
    made.free()
    person.add(part, material, points, faces)


def pouch(person, part, material, place, w, h, deep, at=(0, 0), flap="dark"):
    plate(person, part, material, place, [(-w, -h), (w, -h), (w * 1.04, h), (-w * 1.04, h)], deep, 0.006, 0.18, at=at)
    plate(person, part, flap, place, [(-w * 1.1, h * 0.15), (0, -h * 0.05), (w * 1.1, h * 0.15), (w * 1.12, h * 1.12), (-w * 1.12, h * 1.12)], deep + 0.004, 0.003, 0.12, at=at)
    plate(person, part, "metal", place, [(-0.005, -0.004), (0.005, -0.004), (0.005, 0.004), (-0.005, 0.004)], deep + 0.007, 0.001, 0.3, at=(at[0], at[1] + h * 0.18))


def hips(person, material="gear"):
    seat = wrinkled([(0.775, 0.120, 0.070, 0.084, 0.90), (0.800, 0.168, 0.098, 0.112, 0.88), (0.835, 0.190, 0.108, 0.124, 0.85), (0.90, 0.182, 0.112, 0.126, 0.90), (0.975, 0.150, 0.104, 0.112)], folds([(0.84, 0.03, 3, 0)], 0.0020))
    body(person, "Body", material, seat, 14, 44, 0.006)


def joggers(person, name, side, material="gear", pockets=((-0.165, 0.044, 0.050), (-0.292, 0.040, 0.038)), low=True, pad="dark"):
    """One leg of loose trousers, gathered into the boot. `pockets` sit on the
    outside, one below the other: height, half width, half height."""
    hip, shin = "Hip" + name, "Shin" + name
    thigh = wrinkled([(-0.460, 0.062, 0.070, 0.066), (-0.40, 0.069, 0.078, 0.072), (-0.30, 0.076, 0.086, 0.082), (-0.16, 0.084, 0.094, 0.098), (-0.06, 0.087, 0.098, 0.110), (0.05, 0.078, 0.090, 0.100)],
                     folds([(-0.41, 0.045, 3, side), (-0.30, 0.05, 2, 1), (-0.12, 0.06, 1, 1), (-0.02, 0.04, 2, 2)], 0.0040))
    body(person, hip, material, thigh, 36, 32)
    for h, w, tall in pockets:
        pouch(person, hip, material, thigh.around(h, side * 1.35), w, tall, 0.026, flap="dark")
    calf = wrinkled([(FOOT + 0.150, 0.047, 0.047, 0.050), (-0.290, 0.050, 0.050, 0.055), (-0.250, 0.056, 0.056, 0.062), (-0.17, 0.063, 0.060, 0.076), (-0.08, 0.063, 0.066, 0.070), (0.045, 0.060, 0.068, 0.062)],
                    folds([(-0.250, 0.040, 4, side), (-0.18, 0.045, 3, 1), (-0.05, 0.05, 2, 0), (0.0, 0.035, 3, 2)], 0.0042))
    body(person, shin, material, calf, 34, 30)
    if low:
        pouch(person, shin, material, calf.around(-0.150, side * 1.30), 0.034, 0.036, 0.020, flap="dark")
    # A knee pad with a strip of the team's color. It ignores the folds below.
    knee = Skin([(-0.17, 0.063, 0.060, 0.076), (-0.08, 0.063, 0.066, 0.070), (0.045, 0.060, 0.068, 0.062)]).around(-0.030, 0.0)
    plate(person, shin, pad, knee, [(-0.034, -0.062), (0.034, -0.062), (0.046, -0.020), (0.046, 0.034), (0.030, 0.052), (-0.030, 0.052), (-0.046, 0.034), (-0.046, -0.020)], 0.026, 0.008, 0.16)
    plate(person, shin, "team", knee, [(-0.028, 0.006), (0.028, 0.006), (0.028, 0.020), (-0.028, 0.020)], 0.0285, 0.002, 0.1, base=0.020)
    sheet(person, shin, "dark", calf, -0.300, -0.282, lift=0.004, thick=0.008, rows=1, sides=30)
    return thigh


# Arms and hands.

class Arm:
    """An arm from the shoulder (0) over the elbow (1) to the wrist (2)."""

    BONES = ("Upper", "Fore", "Hand")
    POINTS = {
        1.0: (vec(0.176, 1.405, 0.004), vec(0.268, 1.175, -0.035), vec(0.140, 1.268, -0.165)),
        -1.0: (vec(-0.176, 1.405, 0.004), vec(-0.182, 1.170, -0.215), vec(0.066, 1.292, -0.480)),
    }

    def __init__(self, side):
        self.side = side
        self.part = "ArmL" if side < 0 else "ArmR"
        self.a, self.b, self.c = self.POINTS[side]
        self.normal = unit(np.cross(self.b - self.a, self.c - self.b)) * side

    def center(self, t):
        if t < 0.80:
            return self.a + (self.b - self.a) * t
        if t > 1.20:
            return self.b + (self.c - self.b) * (t - 1)
        s = (t - 0.80) / 0.40
        start, end = self.a + (self.b - self.a) * 0.80, self.b + (self.c - self.b) * 0.20
        return (1 - s) ** 2 * start + 2 * s * (1 - s) * self.b + s**2 * end

    def axes(self, t):
        along = unit(self.center(t + 0.01) - self.center(t - 0.01))
        front = unit(np.cross(along, self.normal))
        outside = vec(self.side, 0.3, 0)
        return self.normal, front if np.dot(front, outside) > 0 or True else -front

    def shares(self, point):
        """How much the upper arm, the forearm and the hand carry a point."""
        # Where the plane halfway between the two halves of the arm is.
        across = unit(unit(self.b - self.a) + unit(self.c - self.b))
        lower = smooth(-0.055, 0.055, np.dot(point - self.b, across))
        hand = smooth(-0.022, 0.012, np.dot(point - self.c, unit(self.c - self.b)))
        return (1 - lower, lower * (1 - hand), lower * hand)

    def skin(self, rows, warp=None):
        return Skin(rows, self.center, self.axes, warp)

    def outside(self, t):
        """The angle that points away from the body."""
        side, front = self.axes(t)
        out = vec(self.side, 0.35, -0.15)
        return math.atan2(np.dot(out, side), np.dot(out, front))


def folds(places, amount):
    """Creases in cloth: (where, how wide, waves around, turn)."""

    def lift(t, a):
        total = 0.0
        for where, wide, waves, turn in places:
            total += math.exp(-(((t - where) / wide) ** 2)) * math.sin((t - where) / wide * 4.2 + waves * a + turn)
        return amount * total

    return lift


def wrinkled(rows, creases, center=None, axes=None):
    skin = Skin(rows, center, axes)

    def warp(spot, t, a):
        middle = skin.center(t)
        return spot + unit(spot - middle) * creases(t, a)

    skin.warp = warp
    return skin


def hands(person, material, back, tips=None):
    """The right hand around the grip, the left one under the barrel."""
    tips = tips or material
    x = 0.120
    # Right: the palm behind the grip, three fingers around it, one near the trigger.
    palm = Skin([(0, 0.020, 0.026, 0.026), (0.35, 0.024, 0.034, 0.032), (0.8, 0.023, 0.036, 0.034), (1.0, 0.018, 0.030, 0.028)],
                lambda t: vec(0.148, 1.262, -0.150) * (1 - t) + vec(0.146, 1.318, -0.185) * t,
                lambda t: (vec(1, 0, 0), unit(vec(0, -0.4, -1))))
    body(person, "ArmR", material, palm, 8, 16, 0.010)
    plate(person, "ArmR", back, palm.around(0.6, PI / 2), [(-0.022, -0.018), (0.022, -0.018), (0.024, 0.014), (-0.018, 0.018)], 0.006, 0.003)
    for i in range(4):
        y = 1.325 - i * 0.0185
        z = -0.196 + i * 0.0050
        if i == 0:
            path = [vec(x + 0.030, y - 0.002, z + 0.010), vec(x + 0.031, y, z - 0.022), vec(x + 0.024, y - 0.001, z - 0.050), vec(x + 0.008, y - 0.004, z - 0.066)]
        else:
            path = [vec(x + 0.030, y, z + 0.008), vec(x + 0.028, y, z - 0.026), vec(x + 0.004, y - 0.001, z - 0.043), vec(x - 0.020, y - 0.002, z - 0.028), vec(x - 0.021, y - 0.003, z - 0.008)]
        strand(person, "ArmR", tips, path, [0.0100, 0.0098, 0.0092, 0.0080, 0.0050][: len(path)], vec(0, 1, 0.01), 0.95, 12, 8, 0)
    strand(person, "ArmR", tips, [vec(x + 0.022, 1.318, -0.165), vec(x - 0.004, 1.330, -0.158), vec(x - 0.022, 1.330, -0.182), vec(x - 0.023, 1.327, -0.208)],
           [0.0115, 0.0110, 0.0095, 0.0055], vec(0, 1, 0.01), 0.95, 12, 8, 0)
    # Left: the palm below, fingers up the far side, the thumb up the near one.
    palm = Skin([(0, 0.022, 0.018, 0.018), (0.4, 0.034, 0.018, 0.016), (0.85, 0.036, 0.016, 0.014), (1.0, 0.030, 0.012, 0.011)],
                lambda t: vec(0.070, 1.296, -0.470) * (1 - t) + vec(0.124, 1.312, -0.505) * t,
                lambda t: (unit(vec(0.2, 0, -1)), unit(vec(-0.25, 1, 0))))
    body(person, "ArmL", material, palm, 8, 16, 0.010)
    for i in range(4):
        z = -0.470 - i * 0.0190
        path = [vec(x - 0.012, 1.311, z - 0.004), vec(x + 0.018, 1.312, z - 0.006), vec(x + 0.034, 1.330, z - 0.008), vec(x + 0.032, 1.352, z - 0.006), vec(x + 0.027, 1.362, z - 0.004)]
        strand(person, "ArmL", tips, path, [0.0098, 0.0098, 0.0092, 0.0082, 0.0050], vec(0, 0, -1), 0.95, 12, 8, 0)
    strand(person, "ArmL", tips, [vec(0.078, 1.302, -0.478), vec(x - 0.034, 1.326, -0.492), vec(x - 0.033, 1.346, -0.510), vec(x - 0.030, 1.356, -0.528)],
           [0.0120, 0.0110, 0.0095, 0.0055], vec(0, 0.3, 1), 0.95, 12, 8, 0)


# Legs and feet.

def boot(person, part, foot, top, material="dark", sole="gear", accent="team", strap=True, side=1.0):
    """A chunky boot with a thick sole, a toe cap, laces and a strap."""
    y = lambda h: foot + h
    shape = Skin([(y(0.026), 0.050, 0.152, 0.070, 0.80), (y(0.052), 0.051, 0.150, 0.071, 0.85), (y(0.078), 0.046, 0.118, 0.069, 0.9),
                  (y(0.104), 0.044, 0.080, 0.067), (y(0.135), 0.046, 0.062, 0.066), (y(top), 0.055, 0.062, 0.070)])
    body(person, part, material, shape, 16, 28, 0.004)
    under = Skin([(y(0.003), 0.052, 0.152, 0.074, 0.72), (y(0.012), 0.055, 0.160, 0.077, 0.72), (y(0.030), 0.055, 0.159, 0.077, 0.74), (y(0.036), 0.052, 0.155, 0.074, 0.76)])
    body(person, part, sole, under, 6, 36, 0.002)
    # Toe cap and heel.
    sheet(person, part, sole, shape, y(0.030), y(0.066), -0.62, 0.62, 0.004, 0.006, 4, 16)
    sheet(person, part, accent, shape, y(0.030), y(0.084), PI - 0.62, PI + 0.62, 0.004, 0.006, 4, 12)
    # The tongue and the laces.
    front = shape.around(y(0.128), 0.0)
    plate(person, part, sole, front, [(-0.020, -0.040), (0.020, -0.040), (0.024, top - 0.118), (-0.024, top - 0.118)], 0.005, 0.003)
    for i in range(3):
        stripe(person, part, "metal", front, [(-0.020, -0.030 + i * 0.013), (0, -0.026 + i * 0.013), (0.020, -0.030 + i * 0.013)], [0.0024] * 3, 0.0085, 0.003, 6)
    if strap:
        sheet(person, part, sole, shape, y(top - 0.034), y(top - 0.010), -PI, PI, 0.006, 0.010, 1, 32)
        buckle(person, part, shape.around(y(top - 0.022), side * 1.15), 0.012, 0.014, 0.010)


# Heads.

def bell(x, middle, wide):
    return math.exp(-(((x - middle) / wide) ** 2))


def smooth(low, high, x):
    t = min(max((x - low) / (high - low), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def skull():
    """An adult head with modeled features, a little simpler than a real one."""

    def warp(spot, t, a):
        if math.cos(a) <= 0:
            return spot
        x, y = abs(spot[0]), t
        bump = lambda cx, cy, wx, wy: bell(x, cx, wx) * bell(y, cy, wy)
        # Sockets, brows, cheekbones and the hollows below them.
        ahead = -0.0105 * bump(0.0370, -0.0135, 0.0190, 0.0125)
        ahead += 0.0046 * bump(0.0320, 0.0130, 0.0260, 0.0095) - 0.0020 * bump(0.0, 0.0100, 0.0090, 0.0100)
        ahead += 0.0052 * bump(0.0540, -0.0430, 0.0170, 0.0130) - 0.0034 * bump(0.0520, -0.0800, 0.0150, 0.0150)
        # The nose: a bridge that widens, a tip, and wings.
        down = min(max((0.004 - y) / 0.058, 0.0), 1.0) ** 1.25 * (1.0 if y > -0.0545 else bell(y, -0.0545, 0.0062))
        ahead += 0.0190 * down * bell(x, 0, 0.0058 + 0.0030 * down)
        ahead += 0.0030 * bump(0.0, -0.0500, 0.0060, 0.0060) + 0.0062 * bump(0.0098, -0.0545, 0.0044, 0.0052)
        # Lips and chin.
        ahead += 0.0050 * bump(0.0, -0.0830, 0.0210, 0.0120)
        ahead += 0.0024 * bump(0.0, -0.0790, 0.0130, 0.0030) + 0.0036 * bump(0.0, -0.0873, 0.0110, 0.0038)
        ahead += -0.0024 * bump(0.0, -0.0830, 0.0170, 0.0014) - 0.0028 * bump(0.0, -0.0955, 0.0140, 0.0036)
        ahead += 0.0042 * bump(0.0, -0.1075, 0.0150, 0.0085)
        return spot + vec(0, 0, -ahead)

    return Skin([(-0.1200, 0.013, 0.080, -0.030), (-0.1140, 0.031, 0.087, 0.010), (-0.1005, 0.0480, 0.091, 0.034), (-0.0800, 0.0655, 0.0940, 0.058), (-0.0550, 0.0800, 0.0960, 0.076),
                 (-0.0250, 0.0900, 0.0975, 0.093), (0.0050, 0.0940, 0.0990, 0.102), (0.0400, 0.0945, 0.0985, 0.103), (0.0750, 0.0820, 0.0830, 0.090), (0.1020, 0.0530, 0.0520, 0.060), (0.1150, 0.0160, 0.0160, 0.020)], warp=warp)


def bare_skull():
    """A head whose whole face shows, in the way of Japanese role-playing games:
    smooth, tapering to a fine chin, with a small nose and mouth.
    `Person.narrow` brings it to its final width."""

    def warp(spot, t, a):
        x, y = abs(spot[0]), t
        # Below the line of the jaw, from the ear to the chin, the head recedes.
        jaw = -0.0600 - 0.0520 * min(max(-spot[2] / 0.088, 0.0), 1.0)
        spot = spot * vec(1 - 0.12 * smooth(0.0040, -0.0240, y - jaw), 1, 1)
        if math.cos(a) <= 0:
            return spot
        bump = lambda cx, cy, wx, wy: bell(x, cx, wx) * bell(y, cy, wy)
        ahead = -0.0052 * bump(0.0400, -0.0130, 0.0240, 0.0150) + 0.0022 * bump(0.0340, 0.0130, 0.0300, 0.0100)
        ahead += -0.0030 * bump(0.0, -0.0040, 0.0130, 0.0120) + 0.0030 * bump(0.0500, -0.0470, 0.0240, 0.0180)
        # A slim nose with a small tip.
        down = min(max((-0.004 - y) / 0.045, 0.0), 1.0) ** 1.30 * (1.0 if y > -0.0510 else bell(y, -0.0510, 0.0050))
        ahead += 0.0128 * down * bell(x, 0, 0.0050 + 0.0036 * down)
        ahead += 0.0022 * bump(0.0, -0.0492, 0.0062, 0.0052) + 0.0032 * bump(0.0090, -0.0530, 0.0046, 0.0044)
        # A small mouth.
        ahead += 0.0034 * bump(0.0, -0.0800, 0.0260, 0.0160)
        ahead += 0.0020 * bump(0.0, -0.0768, 0.0150, 0.0030) + 0.0030 * bump(0.0, -0.0835, 0.0130, 0.0038)
        ahead += -0.0020 * bump(0.0, -0.0797, 0.0200, 0.0014) - 0.0026 * bump(0.0, -0.0925, 0.0150, 0.0044)
        ahead += 0.0050 * bump(0.0, -0.1080, 0.0150, 0.0090)
        return spot + vec(0, 0, -ahead)

    return Skin([(-0.1200, 0.012, 0.081, -0.030), (-0.1150, 0.0285, 0.0875, 0.010), (-0.1040, 0.0445, 0.0910, 0.034), (-0.0880, 0.0585, 0.0930, 0.052), (-0.0700, 0.0690, 0.0942, 0.066), (-0.0500, 0.0785, 0.0955, 0.080),
                 (-0.0250, 0.0860, 0.0968, 0.093), (0.0050, 0.0895, 0.0985, 0.102), (0.0400, 0.0925, 0.0980, 0.103), (0.0750, 0.0820, 0.0825, 0.090), (0.1020, 0.0530, 0.0520, 0.060), (0.1150, 0.0160, 0.0160, 0.020)], warp=warp)


def patch(person, material, place, across, low, high, rows, lift, paint, **at):
    """A thin film between two curves, such as the white of an eye."""
    mirror, (x0, y0) = at["mirror"], at["at"]
    lines, colors = [], []
    for r in range(rows + 1):
        for u in across:
            v = low(u) + (high(u) - low(u)) * r / rows
            colors.append(paint(u, v))
        lines.append([place(mirror * (x0 + u), y0 + low(u) + (high(u) - low(u)) * r / rows, lift) for u in across])
    points, faces = grid(lines, False)
    person.add("Head", material, points, faces, colors, vec(0, 0, -1))


EYE = (0.0400, -0.0135)


def face(person, skin, hair=None, mask=False, tilt=0.0, brow=0.0, size=1.0):
    """Paints and draws a face. The eyes lie inside of it, behind their lids.
    `hair` holds where locks are, for the shadow that a fringe throws. `tilt`
    raises the outer corners of the eyes, and `brow` lowers the inner ends of
    the brows. `size` makes the eyes larger."""
    fringe = np.array([(p[0], p[1], w) for p, w in hair or [] if p[2] < -0.070 and p[1] < 0.075 and abs(p[0]) < 0.074]).reshape(-1, 3)

    def paint(p):
        x, y = abs(p[0]), p[1]
        if p[2] > 0:
            return (0.35, 1.0, 1.0)
        bump = lambda cx, cy, wx, wy: bell(x, cx, wx) * bell(y, cy, wy)
        light = 1.0
        if len(fringe):
            # It falls a little below the tips, and fills the gaps above them.
            covered = 0.0
            for step in (-0.0070, -0.0035, 0.0, 0.0035, 0.0070):
                near = fringe[np.abs(p[0] + step - fringe[:, 0]) < fringe[:, 2] * 1.1 + 0.0030]
                if len(near):
                    covered += 0.2 * smooth(-0.0160, -0.0050, y - float(near[:, 1].min()))
            light = 1 - 0.7 * covered
        # Only a little shade: under the nose and the lip, over the eyes, and
        # below the jaw.
        light *= 1 - 0.50 * bump(0.0, -0.0590, 0.0085, 0.0032)
        light *= 1 - 0.30 * bump(EYE[0], 0.0000, 0.0200, 0.0050)
        light *= 1 - 0.35 * bump(0.0, -0.0912, 0.0100, 0.0028)
        light *= 1 - 0.80 * smooth(0.066, 0.092, x)
        light *= 1 - 0.65 * smooth(0.0040, -0.0100, y + 0.0600 + 0.0520 * min(max(-p[2] / 0.088, 0.0), 1.0))
        # A little blood in the cheeks and the tip of the nose.
        warm = 0.26 * bump(0.0500, -0.0430, 0.0190, 0.0110) + 0.16 * bump(0.0, -0.0490, 0.0080, 0.0060)
        return (light, 1.0 - warm, 1.0)

    # The opening of an eye, from the nose outwards.
    first, last = -0.0195, 0.0215
    upper = curve([first, -0.0150, -0.0080, 0.0010, 0.0100, 0.0170, last], [-0.0052, 0.0018, 0.0062, 0.0078, 0.0068 + tilt * 0.4, 0.0036 + tilt * 0.8, -0.0008 + tilt])
    lower = curve([first, -0.0140, -0.0040, 0.0060, 0.0150, last], [-0.0056, -0.0078, -0.0092, -0.0088, -0.0056 + tilt * 0.6, -0.0012 + tilt])
    top, bottom = (lambda u: float(upper(min(max(u, first), last))[0])), (lambda u: float(lower(min(max(u, first), last))[0]))

    def open_up(spot, t, a, warp=skin.warp):
        """The skin steps back behind the lids."""
        spot = warp(spot, t, a)
        if math.cos(a) <= 0:
            return spot
        u, v = (abs(spot[0]) - EYE[0]) / size, (t - EYE[1]) / size
        if not (first - 0.006 < u < last + 0.006 and abs(v) < 0.020):
            return spot
        inside = min(top(u) - v, v - bottom(u), (u - first) * 0.8, (last - u) * 0.8)
        return spot + vec(0, 0, 0.0095 * smooth(-0.0030, -0.0006, inside))

    opened = Skin([(0, 1, 1, 1), (1, 1, 1, 1)], warp=open_up)
    opened.low, opened.high, opened.size, opened.center, opened.axes = skin.low, skin.high, skin.size, skin.center, skin.axes
    levels = np.concatenate([np.linspace(skin.low, -0.1040, 6), np.linspace(-0.1000, -0.0460, 12 if mask else 34), np.linspace(-0.0420, -0.0310, 4), np.linspace(-0.0290, 0.0010, 19), np.linspace(0.0050, 0.0250, 5), np.linspace(0.0350, skin.high, 7)])
    ahead = np.concatenate([np.linspace(0.0, 0.16, 5 if mask else 9), np.linspace(0.18, 0.74, 27), np.linspace(0.82, 1.60, 7), np.linspace(2.0, PI, 4)])
    body(person, "Head", "skin", opened, 0, 0, 0.002, paint, levels, np.concatenate([ahead, 2 * PI - ahead[-2:0:-1]]))

    # How deep the eyeball lies behind the face.
    deep = lambda u, v: -0.0052 + 0.0026 * max(1 - (u / 0.0230) ** 2 - (v / 0.0200) ** 2, 0.0)
    for side in SIDES:
        draw = dict(mirror=side, at=EYE)
        place = lambda u, v, l=0.0: skin.front(side * EYE[0] + (u - side * EYE[0]) * size, EYE[1] + (v - EYE[1]) * size, l)
        spot = lambda u, v, l: place(side * (EYE[0] + u), EYE[1] + v, l)
        # The white, in the shade of the upper lid.
        across, lines, colors = np.linspace(first - 0.001, last + 0.001, 15), [], []
        for r in range(8):
            line = []
            for u in across:
                v = bottom(u) - 0.0012 + (top(u) - bottom(u) + 0.0024) * r / 7
                line.append(spot(u, v, deep(u, v)))
                colors.append((smooth(-0.0005, 0.0075, top(u) - v) * (1 - 0.35 * smooth(0.010, 0.021, abs(u))), 1.0, 1.0))
            lines.append(line)
        points, faces = grid(lines, False)
        person.add("Head", "white", points, faces, colors, vec(0, 0, -1))
        # The iris: dark above and bright below, with a rim and a pupil.
        rings, colors, sides, (cu, cv), (ru, rv) = [], [], 28, (0.0008, -0.0006), (0.0092, 0.0104)
        for share in (0.03, 0.34, 0.40, 0.60, 0.80, 0.90, 1.0):
            ring = []
            for i in range(sides):
                u, v = cu + math.sin(2 * PI * i / sides) * ru * share, cv + math.cos(2 * PI * i / sides) * rv * share
                fall = (v - cv) / rv
                light = 0.04 if share < 0.38 else 0.14 if share > 0.95 else 0.30 + 0.70 * smooth(0.55, -0.45, fall)
                glow = 0.0 if share < 0.38 or share > 0.85 else 0.55 * smooth(0.0, -0.65, fall)
                light *= 0.35 + 0.65 * smooth(0.0, 0.0060, top(u) - v)
                ring.append(spot(u, v, deep(u, v) + 0.0004))
                colors.append((light, 1.0 - glow, 1.0))
            rings.append(ring)
        points, faces = grid(rings, True)
        faces.append(tuple(range(sides)))
        person.add("Head", "eyes", points, faces, colors, vec(0, 0, -1))
        # Light falls onto both eyes from the same side.
        for x, y, wide, high in ((-0.0036, 0.0030, 0.0022, 0.0027), (0.0034, -0.0050, 0.0011, 0.0012)):
            dot = [(x + math.sin(PI * i / 6) * wide, y + math.cos(PI * i / 6) * high) for i in range(12)]
            plate(person, "Head", "shine", lambda u, v, l: place(u, v, deep((u - side * EYE[0]) * side, v - EYE[1]) + 0.0010 + l), dot, 0.0002, 0.0001, 0, mirror=1.0, base=0.0, at=(side * (EYE[0] + cu), EYE[1]))
        # The lids: a rounded rim that leads from the face to the eyeball.
        count = 22
        us = first + (last - first) * (0.5 - 0.5 * np.cos(np.linspace(0, PI, count)))
        edge = [vec(u, top(u)) for u in us] + [vec(u, bottom(u)) for u in us[-2:0:-1]]
        loops, colors = [], []
        n = len(edge)
        for out, lift, wall in ((0.0052, -0.0003, 0), (0.0034, 0.0005, 0), (0.0014, 0.0011, 0), (0.0002, 0.0006, 0), (0.0, -0.0010, 1), (0.0, -0.0062, 1)):
            loop = []
            for i, q in enumerate(edge):
                along = edge[(i + 1) % n] - edge[i - 1]
                away = unit(vec(-along[1], along[0]))
                here = q + away * out
                point = spot(here[0], here[1], lift)
                loop.append(point)
                light, warm, _ = paint(point)
                colors.append((light * (0.30 if i < count else 0.75), warm, 1.0) if wall else (light, warm, 1.0))
            loops.append(loop)
        points, faces = grid(loops, True)
        person.add("Head", "skin", points, faces, colors, vec(0, 0, -1))
        # The upper lashes are one soft shape that gets heavier outwards.
        rim = lambda us, up: [(u, top(u) + up) for u in us]
        stripe(person, "Head", "lash", place, [(-0.0198, -0.0050)] + rim((-0.0150, -0.0080, 0.0010, 0.0100, 0.0170), 0.0004) + [(0.0218, 0.0004 + tilt), (0.0250, 0.0022 + tilt)],
               [0.0004, 0.0009, 0.0012, 0.0014, 0.0017, 0.0021, 0.0017, 0.0002], 0.0022, -0.0042, steps=26, **draw)
        stripe(person, "Head", "lash", place, [(0.0160, top(0.0160) + 0.0004), (0.0200, 0.0040 + tilt), (0.0226, 0.0058 + tilt)], [0.0014, 0.0009, 0.0001], 0.0023, steps=8, **draw)
        stripe(person, "Head", "crease", place, [(0.0216, -0.0010 + tilt)] + [(u, bottom(u) - 0.0002) for u in (0.0180, 0.0120, 0.0040)], [0.0011, 0.0009, 0.0005, 0.0001], 0.0014, steps=12, **draw)
        stripe(person, "Head", "crease", place, rim((-0.0120, -0.0050, 0.0040, 0.0120), 0.0040) + [(0.0190, 0.0066 + tilt)], [0.0001, 0.0005, 0.0006, 0.0006, 0.0001], 0.0012, steps=14, **draw)
        stripe(person, "Head", "brow", place, [(-0.0190, 0.0176 - brow), (-0.0080, 0.0206 - brow * 0.5), (0.0050, 0.0226), (0.0165, 0.0212 + tilt), (0.0265, 0.0160 + tilt)], [0.0012, 0.0021, 0.0020, 0.0014, 0.0002], 0.0011, steps=18, **draw)
    if not mask:
        for side in SIDES:
            stripe(person, "Head", "crease", skin.front, [(side * 0.0026, -0.0566), (side * 0.0052, -0.0572), (side * 0.0076, -0.0562)], [0.0002, 0.0008, 0.0002], 0.0006, steps=6)
        wide = 0.0240
        upper_lip = curve([-wide, -0.0140, -0.0048, 0.0, 0.0048, 0.0140, wide], [-0.0788, -0.0766, -0.0750, -0.0757, -0.0750, -0.0766, -0.0786])
        fold = curve([-wide, -0.0140, -0.0055, 0.0, 0.0055, 0.0140, wide], [-0.0789, -0.0797, -0.0796, -0.0801, -0.0796, -0.0797, -0.0787])
        lower_lip = curve([-wide, -0.0140, -0.0065, 0.0, 0.0065, 0.0140, wide], [-0.0790, -0.0838, -0.0860, -0.0865, -0.0860, -0.0838, -0.0788])
        across, at = np.linspace(-wide, wide, 21), dict(mirror=1.0, at=(0.0, 0.0))
        top_of, fold_of, low_of = (lambda u: float(upper_lip(u)[0])), (lambda u: float(fold(u)[0])), (lambda u: float(lower_lip(u)[0]))
        # The upper lip lies in shade, the lower one catches the light.
        patch(person, "lips", skin.front, across, fold_of, top_of, 4, 0.0007, lambda u, v: (0.70, 1.0, 1.0), **at)
        patch(person, "lips", skin.front, across, low_of, fold_of, 5, 0.0007, lambda u, v: (1.0, 1.0 - 0.55 * bell(v, -0.0828, 0.0018) * bell(u, 0.0, 0.0080), 1.0), **at)
        stripe(person, "Head", "crease", skin.front, [(-0.0256, -0.0782)] + [(u, fold_of(u)) for u in (-0.0190, -0.0100, 0.0, 0.0100, 0.0190)] + [(0.0262, -0.0777)], [0.0002, 0.0006, 0.0007, 0.0007, 0.0007, 0.0006, 0.0002], 0.0011, steps=22)


# Hair. It lies on a dome over the skull and hangs straight down from its edge.

DOME = vec(0.0, 0.012, 0.003)
ROUND = vec(0.1050, 0.1130, 0.1085)


def over(a, y, lift=0.0):
    """The spot over the skull at an angle and a height."""
    up = min(max((y - DOME[1]) / ROUND[1], 0.0), 0.999)
    r = math.sqrt(1 - up * up)
    way = vec(math.sin(a) * r, up, -math.cos(a) * r)
    spot = DOME + way * ROUND
    spot[1] = y
    return spot + way * lift


def comb(root, goal, lift, count=3):
    """Points from one spot to another that stay on the dome."""
    a, b = (root - DOME) / ROUND, (goal - DOME) / ROUND
    points = []
    for k in range(count):
        t = k / count
        way = a + (b - a) * t
        long = np.linalg.norm(a) * (1 - t) + np.linalg.norm(b) * t
        points.append(DOME + unit(way) * long * ROUND + unit(way) * lift * math.sin(PI * min(t + 0.15, 1.0)))
    return points


class Hair:
    """Collects locks, so the face knows where they are."""

    def __init__(self, person, seed, front, back):
        self.person, self.dice = person, np.random.default_rng(seed)
        self.front, self.back = front, back
        self.spots = []

    def root(self, a):
        """The parting runs from the forehead to the crown."""
        share = min(abs(a) / PI, 1.0) ** 0.8
        way = unit(self.front + (self.back - self.front) * share + vec(math.sin(a) * 0.03, 0, 0))
        return DOME + way * ROUND

    def lock(self, material, points, width, flat=0.30, steps=15, blunt=0.0):
        """One tapered lock. What lies below others is simpler."""
        sides = 4 if material == "hair_dark" else 6
        steps = steps // 2 if material == "hair_dark" else steps * 3 // 4
        line = spline(points)
        profile = curve([0, 0.12, 0.35, 0.62, 0.85, 1.0], [0.30, 0.70, 1.0, 0.92, 0.50 + blunt * 0.4, 0.02 + blunt * 0.3])
        shade = float(self.dice.random())
        loops, colors = [], []
        for i in range(steps + 1):
            t = i / steps
            p = line(t)
            along = unit(line(min(t + 0.02, 1)) - line(max(t - 0.02, 0)))
            q = (p - DOME) / ROUND
            away = unit(vec(q[0], max(q[1], 0.0), q[2]))
            side = unit(np.cross(along, away))
            away = np.cross(side, along)
            w = float(profile(t)[0]) * width
            self.spots.append((p, w))
            loop = []
            for k in range(sides):
                a = 2 * PI * k / sides
                c = math.cos(a)
                # Round outside, nearly flat below.
                loop.append(p + side * math.sin(a) * w + away * w * flat * (c * 1.25 if c > 0 else c * 0.45))
                colors.append((t, 0.5 + 0.5 * math.sin(a), shade))
            loops.append(loop)
        points, faces = grid(loops, True)
        faces += [tuple(range(sides)), tuple(range(len(points) - sides, len(points)))]
        self.person.add("Head", material, points, faces, colors)

    def drop(self, material, a, start, path, width, lift=0.006, **more):
        """A lock from the parting over the dome to `start`, then along `path`:
        angles, heights and distances, or points in space."""
        first = over(a, start, lift)
        points = comb(self.root(a), first, lift) + [first]
        points += [p if isinstance(p, np.ndarray) else over(*p) for p in path]
        self.lock(material, points, width, **more)

    def cap(self, hairline, material="hair_dark", tight=0.0):
        """Hair that lies flat, down to a line that depends on the angle."""
        rows, sides = 9, 48
        lines, colors = [], []
        for r in range(rows + 1):
            s = r / rows
            line = []
            for i in range(sides):
                a = 2 * PI * i / sides
                low = hairline(abs(math.atan2(math.sin(a), math.cos(a))))
                line.append(over(a, low + (DOME[1] + ROUND[1] * 0.998 - low) * math.sin(s * PI / 2), -0.0015 - tight * (1 - smooth(0.0, 0.45, s)) + 0.0010 * math.cos(a * 12) * math.sin(PI * s)))
                colors.append((0.55 * (1 - s), 0.5 + 0.5 * math.cos(a * 12), 0.3))
            lines.append(line)
        inside = [[p * 0.92 for p in lines[0]]]
        points, faces = grid(inside + lines, True)
        faces.append(tuple(range(sides)))
        faces.append(tuple(range(len(points) - sides, len(points))))
        self.person.add("Head", material, points, faces, [(0.5, 0.0, 0.0)] * sides + colors)


def facets(person, part, material, rows):
    """An angular plate in front of a head, and a way to draw on it."""
    rows = sorted(rows, reverse=True)
    lines = []
    for y, c, near, w, far in [(rows[0][0] + 0.002, *rows[0][1:])] + rows + [(rows[-1][0] - 0.002, *rows[-1][1:])]:
        lines.append([vec(-w - 0.003, y, far + 0.026), vec(-w, y, far), vec(-c, y, near), vec(c, y, near), vec(w, y, far), vec(w + 0.003, y, far + 0.026)])
    for line in (lines[0], lines[-1]):
        for p in line:
            p[2] += 0.022
    points, faces = grid(lines, False)
    person.add(part, material, points, faces, facing=vec(0, 0, -1), facets=True)

    def place(u, v, l=0.0):
        v = min(max(v, rows[-1][0]), rows[0][0])
        above = next(i for i in range(len(rows) - 1) if v >= rows[i + 1][0])
        a, b = vec(*rows[above]), vec(*rows[above + 1])
        _, c, near, w, far = a + (b - a) * (a[0] - v) / (a[0] - b[0])
        x = abs(u)
        z = near if x < c else near + (far - near) * (x - c) / (w - c)
        return vec(u, v, z - l)

    return place


# The characters.

def warden():
    p = Person("warden")
    torso = Skin([(0.90, 0.150, 0.104, 0.108, 0.9), (1.20, 0.160, 0.110, 0.108, 0.9), (1.36, 0.160, 0.104, 0.110), (1.41, 0.150, 0.092, 0.100), (1.46, 0.105, 0.074, 0.084), (1.50, 0.074, 0.070, 0.076), (1.60, 0.068, 0.068, 0.072)])
    body(p, "Body", "dark", torso, 20, 40)
    hips(p)
    # A plain jacket, gathered at the hem.
    coat = wrinkled([(0.890, 0.188, 0.120, 0.134), (0.940, 0.190, 0.128, 0.140), (0.985, 0.184, 0.128, 0.138), (1.080, 0.174, 0.124, 0.128), (1.250, 0.186, 0.136, 0.132), (1.340, 0.190, 0.130, 0.132), (1.395, 0.180, 0.112, 0.122), (1.440, 0.132, 0.092, 0.102), (1.475, 0.096, 0.082, 0.090)],
                    folds([(0.990, 0.040, 3, 0.5), (1.030, 0.04, 2, 1.6)], 0.0040))
    body(p, "Body", "cloth", coat, 36, 56, 0.002)
    sheet(p, "Body", "cloth", coat, 0.890, 0.930, lift=0.003, thick=0.010, rows=3, sides=56, soft=0.003)
    # The vest: one thick shell, with a single plate in front.
    vest = Skin([(1.030, 0.180, 0.134, 0.138, 0.78), (1.090, 0.188, 0.144, 0.146, 0.76), (1.260, 0.196, 0.154, 0.150, 0.76), (1.350, 0.182, 0.146, 0.146, 0.78), (1.405, 0.140, 0.120, 0.128, 0.84)])
    body(p, "Body", "dark", vest, 20, 44, 0.010)
    chest = vest.around(1.270, 0.0)
    plate(p, "Body", "plate", chest, [(-0.084, -0.066), (0.084, -0.066), (0.108, -0.030), (0.104, 0.044), (0.070, 0.082), (-0.070, 0.082), (-0.104, 0.044), (-0.108, -0.030)], 0.018, 0.008, 0.10)
    plate(p, "Body", "team", chest, [(-0.076, 0.030), (-0.030, 0.030), (-0.030, 0.046), (-0.076, 0.046)], 0.0200, 0.001, 0.1, base=0.012)
    for k in range(3):
        plate(p, "Body", "dark", chest, [(0.040 + k * 0.016, 0.026), (0.048 + k * 0.016, 0.026), (0.056 + k * 0.016, 0.050), (0.048 + k * 0.016, 0.050)], 0.0195, 0.001, 0.05, base=0.012)
    low = vest.around(1.115, 0.0)
    for side in SIDES:
        pouch(p, "Body", "gear", low, 0.050, 0.044, 0.034, (side * 0.058, 0.0), flap="gear")
        # Wide straps over the shoulders.
        ribbon(p, "Body", "dark", [vec(side * 0.092, 1.350, -0.146), vec(side * 0.100, 1.418, -0.112), vec(side * 0.104, 1.452, -0.030), vec(side * 0.104, 1.452, 0.040), vec(side * 0.100, 1.418, 0.112), vec(side * 0.092, 1.350, 0.142)], 0.027, 0.009)
        # A strap with a buckle closes each side.
        sheet(p, "Body", "gear", vest, 1.150, 1.182, min(side * 0.95, side * 2.2), max(side * 0.95, side * 2.2), 0.004, 0.008, 1, 16)
        buckle(p, "Body", vest.around(1.166, side * 1.35), 0.017, 0.019, 0.010)
    # A flat pack with one bar of light.
    back = vest.around(1.235, PI)
    plate(p, "Body", "plate", back, [(-0.088, -0.120), (0.088, -0.120), (0.104, -0.084), (0.104, 0.090), (0.080, 0.118), (-0.080, 0.118), (-0.104, 0.090), (-0.104, -0.084)], 0.036, 0.012, 0.12)
    plate(p, "Body", "gear", back, [(-0.070, -0.094), (0.070, -0.094), (0.078, 0.014), (-0.078, 0.014)], 0.043, 0.005, 0.10)
    plate(p, "Body", "light", back, [(-0.060, 0.050), (0.060, 0.050), (0.060, 0.060), (-0.060, 0.060)], 0.0385, 0.001, 0.2, base=0.030)
    # A gorget around the neck.
    neck = Skin([(1.445, 0.112, 0.098, 0.104), (1.500, 0.098, 0.096, 0.098), (1.548, 0.092, 0.096, 0.094)])
    sheet(p, "Body", "dark", neck, 1.445, 1.548, lift=0.0, thick=0.012, rows=5, sides=40)
    sheet(p, "Body", "team", neck, 1.528, 1.545, 0.5, 2 * PI - 0.5, 0.003, 0.006, 1, 36)

    # A helmet without a face: one angular plate over dark machinery, with a
    # few lenses off to one side.
    dome = Skin([(-0.114, 0.060, 0.088, 0.030, 0.85), (-0.092, 0.080, 0.103, 0.064, 0.85), (-0.050, 0.094, 0.108, 0.092, 0.88), (0.000, 0.101, 0.110, 0.108, 0.92), (0.050, 0.101, 0.108, 0.112), (0.090, 0.082, 0.086, 0.094), (0.118, 0.046, 0.046, 0.056), (0.127, 0.012, 0.012, 0.016)])
    body(p, "Head", "dark", dome, 26, 44, 0.002)
    front = dome.front
    # Height, then half width and depth of the flat middle and of the edge.
    mask = facets(p, "Head", "plate", [(0.078, 0.026, -0.108, 0.054, -0.086), (0.046, 0.034, -0.127, 0.068, -0.100), (0.004, 0.036, -0.138, 0.077, -0.102), (-0.014, 0.034, -0.136, 0.075, -0.100), (-0.050, 0.025, -0.128, 0.060, -0.094)])
    stripe(p, "Head", "dark", mask, [(-0.072, -0.014), (-0.034, -0.0145), (0.034, -0.0145), (0.072, -0.014)], [0.0011] * 4, 0.0004, -0.004, 24)
    stripe(p, "Head", "dark", mask, [(0.0405, 0.074), (0.0410, 0.046)], [0.0009] * 2, 0.0004, -0.004, 6)
    for side in SIDES:
        for u, v in ((0.060, 0.034), (0.066, -0.004), (0.050, -0.042)):
            plate(p, "Head", "metal", mask, [(0.0030 * math.sin(k * PI / 4), 0.0030 * math.cos(k * PI / 4)) for k in range(8)], 0.0014, 0.0008, 0, side, at=(u, v))
    # Someone painted a slash on it, and it wore off at the edges.
    for low, high, wide in ((-0.040, 0.062, 0.0090), (-0.030, 0.040, 0.0030), (-0.010, 0.052, 0.0022)):
        x = {0.0090: 0.0, 0.0030: 0.0175, 0.0022: -0.0160}[wide]
        steps, dice = 9, np.random.default_rng(int(wide * 1e4))
        left = [(x - 0.034 + 0.050 * k / steps - wide * dice.uniform(0.75, 1.1), high + (low - high) * k / steps) for k in range(steps + 1)]
        right = [(x - 0.034 + 0.050 * k / steps + wide * dice.uniform(0.75, 1.1), high + (low - high) * k / steps + 0.004) for k in range(steps, -1, -1)]
        plate(p, "Head", "mark", mask, left + right, 0.0005, 0.0002, 0)
    # The lenses: a large one and two small ones in a housing.
    block(p, "Head", "gear", (0.058, 0.040, 0.026), (0.034, -0.010, -0.143), (0, -0.12, 0), 0.006, 3)
    block(p, "Head", "dark", (0.050, 0.032, 0.026), (0.034, -0.010, -0.146), (0, -0.12, 0), 0.005, 3)
    for x, y, size in ((0.0250, -0.0100, 0.0125), (0.0490, -0.0025, 0.0052), (0.0490, -0.0170, 0.0052)):
        c = vec(x, y, -0.157 + (x - 0.025) * 0.12)
        for color, wide, back, out in (("metal", 1.0, 0.004, -0.0080), ("dark", 0.80, 0.0, -0.0086), ("light", 0.50 if size > 0.01 else 0.62, -0.004, -0.0092)):
            strand(p, "Head", color, [c + vec(0, 0, back), c + vec(0, 0, (back + out) / 2), c + vec(0, 0, out)], [size * wide] * 3, vec(0, 1, 0), 1.0, 3, 18, 0)
    # The jaw, in pieces.
    plate(p, "Head", "plate", front, [(-0.015, -0.062), (0.015, -0.062), (0.011, -0.108), (-0.011, -0.108)], 0.026, 0.005, 0.08)
    for y in (-0.076, -0.085, -0.094):
        stripe(p, "Head", "dark", front, [(-0.008, y), (0.008, y)], [0.0014] * 2, 0.0268, 0.020, 2)
    for side in SIDES:
        plate(p, "Head", "gear", front, [(0.018, -0.060), (0.046, -0.058), (0.040, -0.086), (0.024, -0.107), (0.015, -0.107)], 0.018, 0.004, 0.08, side)
        plate(p, "Head", "plate", front, [(0.050, -0.057), (0.078, -0.050), (0.074, -0.080), (0.052, -0.101), (0.029, -0.107), (0.044, -0.088)], 0.016, 0.005, 0.08, side)
        stripe(p, "Head", "light", front, [(0.046, -0.0985), (0.058, -0.0895), (0.069, -0.0780)], [0.0018] * 3, 0.0172, 0.010, 8, side)
        # Machinery behind the plate.
        temple = dome.around(0.018, side * 1.22)
        plate(p, "Head", "gear", temple, [(-0.034, -0.034), (0.026, -0.034), (0.032, 0.022), (-0.030, 0.026)], 0.007, 0.003, 0.1, side)
        for k in range(4):
            stripe(p, "Head", "dark", temple, [(-0.022 + k * 0.012, -0.026), (-0.020 + k * 0.012, 0.012)], [0.0020] * 2, 0.0085, 0.003, 4, side)
        for k in range(2):
            plate(p, "Head", "light", temple, [(-0.004, -0.0028), (0.004, -0.0028), (0.004, 0.0028), (-0.004, 0.0028)], 0.0100, 0.001, 0.2, side, at=(-0.012, 0.0145 + k * 0.0075))
        cheek = dome.around(-0.058, side * 1.30)
        plate(p, "Head", "gear", cheek, [(-0.030, -0.022), (0.026, -0.016), (0.034, 0.026), (-0.034, 0.026)], 0.008, 0.004, 0.14, side)
        ear = dome.around(-0.012, side * PI / 2)
        plate(p, "Head", "gear", ear, [(0.025 * math.sin(k * PI / 6), 0.027 * math.cos(k * PI / 6)) for k in range(12)], 0.015, 0.005, 0.2)
        plate(p, "Head", "metal", ear, [(0.015 * math.sin(k * PI / 6), 0.016 * math.cos(k * PI / 6)) for k in range(12)], 0.018, 0.002, 0.2)
        plate(p, "Head", "dark", ear, [(0.010 * math.sin(k * PI / 6), 0.011 * math.cos(k * PI / 6)) for k in range(12)], 0.0188, 0.001, 0.2)
    # The shell over the top hangs over the plate like a heavy brow.
    sheet(p, "Head", "plate", dome, 0.036, 0.122, -PI, PI, lambda t, a: 0.013 + 0.012 * max(math.cos(a), 0.0) ** 2 * smooth(0.120, 0.070, t), 0.012, 9, 48, lambda a: 0.032 * max(math.cos(a), 0.0) ** 1.5 * 0.9)
    def shell(h, a, more):
        ahead = max(math.cos(a), 0.0)
        return dome.at(h, a, 0.013 + 0.012 * ahead ** 2 * smooth(0.120, 0.070, h - 0.029 * ahead ** 1.5) + more)

    up = lambda q: unit(vec(0, max(q[1] - 0.01, 0), q[2]))
    ridge = [shell(0.074, 0.0, 0.001), shell(0.096, 0.0, 0.002), vec(0, 0.1445, -0.030), vec(0, 0.1455, 0.012), shell(0.100, PI, 0.002), shell(0.050, PI, 0.001)]
    strand(p, "Head", "gear", ridge, [0.018, 0.021, 0.022, 0.022, 0.021, 0.018], up, 0.24, 24, 8, 0)
    strand(p, "Head", "team", [q + up(q) * 0.0058 for q in ridge[1:5]], [0.0050] * 4, up, 0.5, 18, 6, 0)
    for side in SIDES:
        strand(p, "Head", "dark", [*[shell(h, side * a, 0.0010) for h, a in ((0.072, 0.46), (0.086, 0.56), (0.098, 0.72), (0.108, 1.05), (0.112, PI / 2), (0.106, 2.10), (0.094, 2.44), (0.070, 2.60), (0.040, 2.68))]], [0.0018] * 5, up, 1.0, 36, 5, 0)
    # The neck is armored too.
    sheet(p, "Head", "plate", dome, -0.052, 0.044, PI - 1.05, PI + 1.05, 0.007, 0.009, 6, 24)
    nape = dome.around(-0.004, PI)
    plate(p, "Head", "gear", nape, [(-0.030, -0.036), (0.030, -0.036), (0.038, 0.030), (-0.038, 0.030)], 0.012, 0.004, 0.1)
    for k in range(4):
        stripe(p, "Head", "dark", nape, [(-0.022, 0.018 - k * 0.013), (0.022, 0.018 - k * 0.013)], [0.0024] * 2, 0.0135, 0.010, 6)

    for side in SIDES:
        arm = Arm(side)
        sleeve = wrinkled([(-0.25, 0.050, 0.050, 0.050), (0.0, 0.064, 0.064, 0.064), (0.5, 0.060, 0.060, 0.060), (1.0, 0.054, 0.056, 0.054), (1.35, 0.053, 0.053, 0.053), (1.9, 0.040, 0.040, 0.040)],
                          folds([(0.75, 0.16, 2, 0), (1.15, 0.14, 2, 1)], 0.0028), arm.center, arm.axes)
        body(p, arm.part, "cloth", sleeve, 34, 24)
        # One big shoulder plate, an elbow pad, and a guard on the forearm.
        out = arm.outside(0.1)
        shoulder = arm.skin([(-0.26, 0.056, 0.056, 0.056), (-0.05, 0.076, 0.076, 0.076), (0.25, 0.080, 0.080, 0.080), (0.52, 0.074, 0.074, 0.074)])
        sheet(p, arm.part, "team", shoulder, -0.20, 0.34, out - 1.25, out + 1.25, 0.002, 0.013, 9, 22, lambda a, o=out: -0.05 * (abs(a - o) / 1.25) ** 2)
        sheet(p, arm.part, "dark", sleeve, 0.58, 0.68, lift=0.0030, thick=0.006, rows=1, sides=28)
        plate(p, arm.part, "dark", sleeve.around(1.0, 0.0), [(-0.032, -0.040), (0.032, -0.040), (0.040, 0.0), (0.032, 0.040), (-0.032, 0.040), (-0.040, 0.0)], 0.014, 0.006)
        sheet(p, arm.part, "plate", sleeve, 1.36, 1.80, arm.outside(1.6) - 1.5, arm.outside(1.6) + 1.5, lambda t, a: 0.011 - 0.004 * (t - 1.32), 0.010, 6, 24)
        sheet(p, arm.part, "dark", sleeve, 1.80, 1.90, lift=0.003, thick=0.007, rows=2, sides=28)
    hands(p, "dark", "plate")

    for name, side in (("L", -1.0), ("R", 1.0)):
        joggers(p, name, side, pockets=((-0.190, 0.050, 0.062),), low=False, pad="plate")
        # A guard over the shin.
        shin = Skin([(-0.36, 0.046, 0.050, 0.052), (-0.25, 0.056, 0.058, 0.062), (-0.10, 0.063, 0.064, 0.072)])
        plate(p, "Shin" + name, "plate", shin.around(-0.205, 0.0), [(-0.028, -0.080), (0.028, -0.080), (0.044, 0.040), (0.034, 0.066), (-0.034, 0.066), (-0.044, 0.040)], 0.020, 0.008, 0.14)
        boot(p, "Shin" + name, FOOT, 0.175, side=side)
    return p


def specter():
    p = Person("specter")
    torso = Skin([(0.90, 0.140, 0.096, 0.102), (1.20, 0.140, 0.098, 0.096), (1.36, 0.150, 0.096, 0.100), (1.43, 0.120, 0.074, 0.084), (1.46, 0.082, 0.062, 0.072), (1.49, 0.054, 0.054, 0.058), (1.62, 0.049, 0.049, 0.054)])
    body(p, "Body", "dark", torso, 20, 40)
    hips(p)
    # A shell jacket. Its zip runs to one shoulder.
    shell = wrinkled([(0.880, 0.200, 0.130, 0.146), (0.930, 0.190, 0.127, 0.138), (1.020, 0.164, 0.118, 0.122), (1.100, 0.160, 0.120, 0.118), (1.200, 0.172, 0.130, 0.124), (1.290, 0.184, 0.134, 0.130), (1.350, 0.186, 0.126, 0.130), (1.400, 0.172, 0.108, 0.118), (1.440, 0.128, 0.090, 0.102), (1.475, 0.092, 0.080, 0.088)],
                     folds([(0.960, 0.050, 3, 0.5), (1.070, 0.050, 2, 1.8), (1.190, 0.06, 2, 2.6)], 0.0034))
    body(p, "Body", "cloth", shell, 40, 60, 0.002)
    sheet(p, "Body", "dark", shell, 0.880, 0.898, lift=0.004, thick=0.010, rows=1, sides=60)
    front = shell.around(1.150, 0.0)
    stripe(p, "Body", "dark", front, [(0.0, -0.262), (0.0, -0.120), (0.006, 0.000), (0.040, 0.110), (0.074, 0.225)], [0.0060] * 5, 0.0030, -0.003, 40)
    stripe(p, "Body", "trim", front, [(0.0, -0.262), (0.0, -0.120), (0.006, 0.000), (0.040, 0.110), (0.074, 0.225)], [0.0014] * 5, 0.0038, 0.001, 40)
    # A darker yoke across the shoulders and the back.
    sheet(p, "Body", "plate", shell, 1.345, 1.436, 1.30, 2 * PI - 1.30, 0.0030, 0.006, 8, 56, lambda a: -0.050 * max(-math.cos(a), 0.0) ** 3, level=True)
    # The funnel of the collar, lined in the team's color, and the hood behind.
    neck = Skin([(1.405, 0.122, 0.092, 0.104), (1.450, 0.106, 0.090, 0.100), (1.490, 0.098, 0.090, 0.096), (1.535, 0.102, 0.096, 0.100)])
    dip = lambda a: -0.022 * max(math.cos(a), 0.0) ** 2
    sheet(p, "Body", "cloth", neck, 1.410, 1.530, lift=0.004, thick=0.010, rows=10, sides=52, tilt=dip, soft=0.003)
    sheet(p, "Body", "team", neck, 1.512, 1.532, lift=0.0055, thick=0.013, rows=2, sides=52, tilt=dip)
    hood = Skin([(1.340, 0.110, 0.080, 0.130), (1.380, 0.124, 0.080, 0.150), (1.425, 0.122, 0.080, 0.150), (1.470, 0.106, 0.080, 0.126), (1.500, 0.096, 0.080, 0.104)])
    sheet(p, "Body", "cloth", hood, 1.352, 1.492, 1.25, 2 * PI - 1.25, 0.002, 0.014, 12, 44, lambda a: 0.030 * max(math.sin(abs(a)) if abs(a) < PI else -math.sin(abs(a)), 0.0) ** 2, soft=0.006)
    # One strap across, with a flat bag on the chest.
    # Highest on one shoulder, lowest on the other side's hip.
    loop = [shell.at(1.222 + 0.212 * math.cos(a), a - 1.30, 0.0065) for a in np.linspace(-PI, PI, 34)]
    ribbon(p, "Body", "dark", loop, 0.0170, 0.0055, 110)
    bag = shell.around(1.150, 0.44)
    plate(p, "Body", "gear", bag, [(-0.052, -0.062), (0.044, -0.070), (0.056, -0.050), (0.056, 0.050), (0.040, 0.066), (-0.044, 0.060), (-0.054, 0.044)], 0.032, 0.009, 0.14)
    stripe(p, "Body", "dark", bag, [(-0.044, 0.022), (0.046, 0.026)], [0.0034] * 2, 0.0335, 0.026, 8)
    plate(p, "Body", "light", bag, [(0.014, -0.040), (0.040, -0.042), (0.040, -0.034), (0.014, -0.032)], 0.0335, 0.001, 0.1, base=0.026)
    spine = shell.around(1.300, PI)
    plate(p, "Body", "light", spine, [(-0.004, -0.028), (0.004, -0.028), (0.004, 0.022), (-0.004, 0.022)], 0.0120, 0.001, 0.2)

    head = skull()
    # The mask follows the jaw, with a ridge down the middle.
    guard = Skin([(-0.1200, 0.020, 0.085, 0.0), (-0.1080, 0.044, 0.098, 0.030), (-0.0850, 0.070, 0.1080, 0.060), (-0.0600, 0.086, 0.1140, 0.080), (-0.0360, 0.097, 0.1080, 0.090)],
                 warp=lambda s, t, a: s + vec(0, 0, -0.006 * math.exp(-((s[0] / 0.012) ** 2)) if math.cos(a) > 0 else 0))
    sheet(p, "Head", "gear", guard, -0.118, -0.036, -1.62, 1.62, 0.0058, 0.012, 10, 44, lambda a: 0.012 * math.cos(a) ** 8 - 0.004 * abs(math.sin(a)))
    sheet(p, "Head", "team", guard, -0.121, -0.110, -1.40, 1.40, 0.0078, 0.010, 2, 40)
    # A seam, a filter on each side, and a single light.
    stripe(p, "Head", "dark", guard.front, [(0.0, -0.036), (0.0, -0.104)], [0.0009] * 2, 0.0068, -0.002, 12)
    for side in SIDES:
        cheek = guard.around(-0.080, side * 0.66)
        plate(p, "Head", "dark", cheek, [(0.0165 * math.sin(k * PI / 5), 0.0165 * math.cos(k * PI / 5)) for k in range(10)], 0.012, 0.004, 0.1)
        for k in range(3):
            stripe(p, "Head", "metal", cheek, [(-0.0095, 0.006 - k * 0.006), (0.0095, 0.006 - k * 0.006)], [0.0011] * 2, 0.0130, 0.008, 3)
        ear = Skin([(-0.024, 0.099, 0.10, 0.10), (0.03, 0.105, 0.10, 0.10)]).around(-0.018, side * (PI / 2 + 0.05))
        plate(p, "Head", "gear", ear, [(0.022 * math.sin(k * PI / 5), 0.026 * math.cos(k * PI / 5)) for k in range(10)], 0.012, 0.004, 0.2)
        plate(p, "Head", "metal", ear, [(0.012 * math.sin(k * PI / 5), 0.014 * math.cos(k * PI / 5)) for k in range(10)], 0.014, 0.002, 0.2)
    plate(p, "Head", "light", guard.front, [(0.0055 * math.sin(k * PI / 4), 0.0055 * math.cos(k * PI / 4)) for k in range(8)], 0.0084, 0.001, 0, at=(0.026, -0.058))
    # A scar through one brow, and an implant at the other temple.
    stripe(p, "Head", "scar", head.front, [(0.0425, 0.0240), (0.0445, 0.0080), (0.0480, -0.0030)], [0.0004, 0.0013, 0.0004], 0.0022, steps=10)
    stripe(p, "Head", "scar", head.front, [(0.0500, -0.0250), (0.0520, -0.0340)], [0.0009, 0.0004], 0.0010, steps=6)
    stripe(p, "Head", "metal", head.front, [(-0.0600, -0.0060), (-0.0690, 0.0040), (-0.0720, 0.0200), (-0.0660, 0.0360)], [0.0012, 0.0019, 0.0019, 0.0010], 0.0014, steps=16)
    stripe(p, "Head", "light", head.front, [(-0.0700, 0.0070), (-0.0716, 0.0170)], [0.0008, 0.0008], 0.0020, steps=6)

    # Hair combed back and tied, with a few strands that came loose.
    hair = Hair(p, 4, vec(0.10, 0.90, -0.42), vec(0.02, 0.97, 0.26))
    dice, tie = hair.dice, vec(0.0, 0.040, 0.122)
    line = curve([0.0, 0.45, 0.80, 1.10, 1.45, 1.75, 2.30, PI], [0.0640, 0.0660, 0.0560, 0.0300, 0.0100, -0.0300, -0.0620, -0.0680])
    hair.cap(lambda a: float(line(a)[0]) - 0.004 + 0.0012 * math.sin(a * 23), tight=0.0060)
    for layer in range(2):
        for k in range(23 + layer):
            a = -PI + 2 * PI * (k + 0.5 * layer + 0.5) / (23 + layer) + dice.uniform(-0.03, 0.03)
            a = math.atan2(math.sin(a), math.cos(a))
            up = float(line(abs(a))[0]) + 0.016 * layer + dice.uniform(-0.002, 0.004)
            start = over(a, up, -0.0085 + 0.003 * layer)
            goal = tie + vec(math.sin(a) * 0.012, math.cos(a) * 0.010, 0.0)
            hair.lock(("hair", "hair_light", "hair")[(k + layer) % 3], [start - vec(0, 0.003, 0)] + comb(start, goal, 0.005 + 0.003 * layer, 5)[1:] + [goal], 0.0170 + dice.uniform(-0.002, 0.002), 0.17, 24, blunt=0.5)
    strand(p, "Head", "dark", [tie + vec(0, 0.004, -0.004), tie + vec(0, 0.001, 0.008), tie + vec(0, -0.003, 0.018)], [0.0185, 0.0200, 0.0180], vec(0, 1, 0), 0.95, 4, 14, 0)
    for k, (x, low, out, width, tone) in enumerate(((0.0, -0.215, 0.186, 0.024, "hair"), (-0.018, -0.190, 0.176, 0.020, "hair_light"), (0.019, -0.200, 0.178, 0.020, "hair"), (0.008, -0.170, 0.196, 0.017, "hair_light"), (-0.009, -0.232, 0.180, 0.018, "hair"), (0.0, -0.200, 0.166, 0.024, "hair_dark"))):
        hair.lock(tone, [tie + vec(x * 0.4, 0, 0.012), tie + vec(x * 0.8, 0.004, 0.036), vec(x * 1.3, -0.045, out - 0.010), vec(x * 1.7, low * 0.62, out), vec(x * 1.5 + 0.004, low, out - 0.018)], width, 0.45, 18)
    for a, points, width in ((-0.42, [vec(-0.052, 0.030, -0.104), vec(-0.066, -0.010, -0.096), vec(-0.072, -0.052, -0.086)], 0.0052), (0.62, [vec(0.074, 0.020, -0.088), vec(0.084, -0.030, -0.074), vec(0.080, -0.075, -0.074)], 0.0062), (0.50, [vec(0.064, 0.030, -0.099), vec(0.079, -0.008, -0.086)], 0.0036)):
        hair.lock("hair_light", [over(a, 0.074, 0.004), over(a * 1.2, 0.058, 0.009)] + points, width, 0.4, 16)
    face(p, head, hair.spots, True, 0.0030, 0.0030, 1.05)

    for side in SIDES:
        arm = Arm(side)
        sleeve = wrinkled([(-0.25, 0.046, 0.046, 0.046), (0.0, 0.062, 0.062, 0.062), (0.4, 0.062, 0.062, 0.062), (0.9, 0.060, 0.064, 0.060), (1.25, 0.066, 0.070, 0.066), (1.50, 0.066, 0.068, 0.066), (1.62, 0.046, 0.046, 0.046)],
                          folds([(0.72, 0.17, 2, 0), (1.12, 0.15, 2, 1), (1.50, 0.10, 3, 0)], 0.0040), arm.center, arm.axes)
        body(p, arm.part, "cloth", sleeve, 44, 28)
        out = arm.outside(0.2)
        cuff = arm.skin([(1.56, 0.046, 0.046, 0.046), (1.74, 0.042, 0.042, 0.042), (1.92, 0.034, 0.034, 0.034), (2.02, 0.030, 0.030, 0.030)])
        body(p, arm.part, "dark", cuff, 10, 24, 0.004)
        sheet(p, arm.part, "light", cuff, 1.660, 1.678, lift=0.0030, thick=0.005, rows=1, sides=28)
        sheet(p, arm.part, "team", sleeve, -0.18, 0.22, out - 0.95, out + 0.95, 0.010, 0.010, 7, 20, lambda a, o=out: -0.08 * (abs(a - o) / 0.95) ** 2)
        # A band that catches the light.
        sheet(p, arm.part, "trim", sleeve, 0.545, 0.590, lift=0.0020, thick=0.004, rows=1, sides=30)
        if side < 0:
            pouch(p, arm.part, "plate", sleeve.around(0.74, out), 0.026, 0.024, 0.012, flap="dark")
    hands(p, "dark", "plate")

    for name, side in (("L", -1.0), ("R", 1.0)):
        hip, shin = "Hip" + name, "Shin" + name
        if side > 0:
            # A holster on a strap.
            thigh = joggers(p, name, side, pockets=())
            sheet(p, hip, "dark", thigh, -0.225, -0.201, lift=0.006, thick=0.009, rows=1, sides=32)
            buckle(p, hip, thigh.around(-0.213, side * 0.6), 0.014, 0.015, 0.009)
            block(p, hip, "dark", (0.028, 0.150, 0.060), (0.100, -0.21, 0.0), (0.08, 0, 0), 0.008, 3)
            block(p, hip, "metal", (0.022, 0.050, 0.032), (0.101, -0.120, 0.018), (0.35, 0, 0), 0.007, 3)
        else:
            joggers(p, name, side, pockets=((-0.200, 0.046, 0.056),))
        boot(p, shin, FOOT, 0.215, side=side)
    return p


def vesper():
    p = Person("vesper")
    torso = Skin([(0.81, 0.150, 0.100, 0.114), (0.90, 0.144, 0.098, 0.108), (1.00, 0.120, 0.087, 0.088), (1.06, 0.116, 0.086, 0.085), (1.16, 0.130, 0.098, 0.092), (1.25, 0.146, 0.118, 0.098), (1.32, 0.156, 0.112, 0.100), (1.385, 0.158, 0.092, 0.096),
                  (1.43, 0.120, 0.074, 0.084), (1.46, 0.074, 0.060, 0.068), (1.49, 0.049, 0.050, 0.054), (1.545, 0.045, 0.046, 0.050)])
    body(p, "Body", "plate", torso, 34, 40)
    throat = Skin([(1.52, 0.044, 0.045, 0.049), (1.62, 0.044, 0.045, 0.050)])
    body(p, "Body", "skin", throat, 6, 24)
    # The suit's collar closes with a strap in the team's color.
    sheet(p, "Body", "team", torso, 1.498, 1.532, lift=0.006, thick=0.009, rows=2, sides=32)
    buckle(p, "Body", torso.around(1.515, 0.25), 0.009, 0.013, 0.009)
    hips(p)

    # A hooded sweater, wide and soft, gathered at the hem.
    knit = wrinkled([(0.895, 0.184, 0.118, 0.132), (0.945, 0.184, 0.126, 0.138), (0.985, 0.178, 0.127, 0.136), (1.060, 0.164, 0.122, 0.124), (1.160, 0.168, 0.130, 0.124), (1.250, 0.180, 0.140, 0.130), (1.330, 0.186, 0.134, 0.132), (1.390, 0.178, 0.114, 0.122), (1.435, 0.130, 0.092, 0.102), (1.470, 0.084, 0.074, 0.080), (1.490, 0.070, 0.066, 0.070)],
                    folds([(0.995, 0.040, 3, 0.5), (1.075, 0.045, 2, 1.6), (1.20, 0.06, 2, 2.6)], 0.0042))
    body(p, "Body", "cloth", knit, 40, 60, 0.002)
    sheet(p, "Body", "cloth", knit, 0.895, 0.935, lift=0.003, thick=0.010, rows=3, sides=60, soft=0.003)
    # The hood lies on the shoulders, its opening around the neck.
    hood = Skin([(1.385, 0.128, 0.104, 0.128), (1.420, 0.120, 0.100, 0.138), (1.455, 0.104, 0.092, 0.132), (1.490, 0.090, 0.084, 0.114), (1.515, 0.086, 0.080, 0.106)])
    dip = lambda a: -0.060 * max(math.cos(a), 0.0) ** 3 + 0.010 * max(-math.cos(a), 0.0)
    sheet(p, "Body", "cloth", hood, 1.385, 1.512, lift=0.006, thick=0.016, rows=12, sides=56, tilt=dip, soft=0.006)
    sheet(p, "Body", "team", hood, 1.500, 1.514, lift=0.0075, thick=0.0185, rows=2, sides=56, tilt=dip, soft=0.003)
    for side in SIDES:
        cord = [knit.at(1.425, side * 0.30, 0.020), knit.at(1.36, side * 0.27, 0.008), knit.at(1.29, side * 0.24, 0.007), knit.at(1.235, side * 0.235, 0.008)]
        strand(p, "Body", "metal", cord, [0.0026] * 4, vec(0, 0, -1), 1.0, 14, 6, 0)

    # A harness: two straps over the shoulders, a chest strap, a belt.
    for side in SIDES:
        strap = [knit.at(0.985, side * 0.62, 0.006), knit.at(1.08, side * 0.62, 0.006), knit.at(1.20, side * 0.62, 0.006), knit.at(1.31, side * 0.66, 0.007), knit.at(1.385, side * 0.84, 0.010), knit.at(1.415, side * 1.30, 0.014),
                 knit.at(1.395, side * 2.10, 0.010), knit.at(1.31, side * 2.52, 0.007), knit.at(1.18, side * 2.72, 0.006), knit.at(0.985, side * 2.80, 0.006)]
        ribbon(p, "Body", "dark", strap, 0.0150, 0.0050)
        buckle(p, "Body", knit.around(1.115, side * 0.62), 0.017, 0.014, 0.011)
    sheet(p, "Body", "dark", knit, 1.292, 1.312, -0.64, 0.64, 0.006, 0.008, 1, 20)
    plate(p, "Body", "gear", knit.around(1.302, 0.0), [(-0.020, -0.015), (0.020, -0.015), (0.020, 0.015), (-0.020, 0.015)], 0.013, 0.003, 0.2)
    stripe(p, "Body", "light", knit.around(1.302, 0.0), [(-0.010, 0.0), (0.010, 0.0)], [0.0030] * 2, 0.0136, 0.008, 4)
    sheet(p, "Body", "dark", knit, 0.968, 1.004, lift=0.006, thick=0.012, rows=2, sides=56)
    plate(p, "Body", "gear", knit.around(0.986, 0.0), [(-0.030, -0.020), (0.030, -0.020), (0.030, 0.020), (-0.030, 0.020)], 0.013, 0.003, 0.2)
    # Two bags on the belt, and the loose end of a strap.
    pouch(p, "Body", "dark", knit.around(0.980, -0.98), 0.052, 0.042, 0.042, at=(0, -0.034), flap="gear")
    pouch(p, "Body", "dark", knit.around(0.980, 0.92), 0.044, 0.038, 0.038, at=(0, -0.030), flap="gear")
    stripe(p, "Body", "dark", knit.around(0.930, 0.42), [(0.0, 0.040), (0.004, -0.010), (0.012, -0.050)], [0.0100, 0.0100, 0.0100], 0.007, 0.001, 10)
    # A small flat pack, with a sign in lights.
    back = knit.around(1.215, PI)
    plate(p, "Body", "dark", back, [(-0.078, -0.115), (0.078, -0.115), (0.090, -0.080), (0.086, 0.095), (0.062, 0.120), (-0.062, 0.120), (-0.086, 0.095), (-0.090, -0.080)], 0.036, 0.010, 0.12)
    plate(p, "Body", "gear", back, [(-0.060, -0.092), (0.060, -0.092), (0.066, 0.000), (-0.066, 0.000)], 0.042, 0.004, 0.10)
    corners = [(0.0, 0.094), (0.036, 0.030), (-0.036, 0.030)]
    for a, b in ((0, 1), (1, 2), (2, 0)):
        stripe(p, "Body", "light", back, [corners[a], corners[b]], [0.0032] * 2, 0.0372, 0.030, 6)

    head = bare_skull()
    # A bob, parted to one side. It is tucked behind one ear.
    hair = Hair(p, 11, vec(0.24, 0.88, -0.42), vec(0.10, 0.98, 0.18))
    line = curve([0.0, 0.50, 0.85, 1.15, 1.40, 1.80, PI], [0.0640, 0.0640, 0.0540, 0.0250, 0.0100, -0.0500, -0.0660])
    hair.cap(lambda a: float(line(a)[0]) + 0.002, tight=0.0060)
    dice = hair.dice
    for side in SIDES:
        tucked = side > 0
        for a in np.linspace(1.95 if tucked else 1.25, 3.00, 5 if tucked else 7):
            x, z = side * math.sin(a), -math.cos(a)
            hair.drop("hair_dark", side * a, 0.050, [(side * a, -0.020, 0.006), vec(x * 0.110, -0.080, z * 0.112), vec(x * 0.094, -0.108, z * 0.092)], 0.032, 0.004, blunt=0.25)
        for layer, (start, reach, lift, width) in enumerate(((0.062, -0.114, 0.013, 0.0290), (0.076, -0.092, 0.019, 0.0250))):
            count = (5 if tucked else 7) - layer
            for k, a in enumerate(np.linspace((1.98 if tucked else 1.16) + 0.10 * layer, 3.06, count)):
                a += dice.uniform(-0.04, 0.04)
                # Longer towards the face.
                tip = reach - (0.004 if tucked else 0.018) * (1 - k / (count - 1)) ** 2 + dice.uniform(-0.006, 0.006)
                x, z = side * math.sin(a), -math.cos(a)
                full = 0.1075 + lift * 0.62
                hair.drop(("hair", "hair_light", "hair")[(k + layer) % 3], side * a, start, [(side * a, 0.012, lift * 0.72), vec(x * full, -0.046, z * (full + 0.003)), vec(x * full * 0.99, tip * 0.80, z * full), vec(x * full * 0.86, tip, z * full * 0.86)],
                          width + dice.uniform(-0.003, 0.003), lift * 0.55, steps=19)
        if tucked:
            # Combed back over the ear.
            for k, a in enumerate((0.30, 0.52, 0.76, 1.00, 1.26)):
                first, goal = over(a, float(line(a)[0]) + 0.010, 0.003 + 0.0010 * k), over(2.02, 0.010 - 0.005 * k, 0.008)
                hair.lock(("hair", "hair_light")[k % 2], comb(hair.root(a), first, 0.006, 3) + [first] + comb(first, goal, 0.008, 3)[1:] + [goal, vec(0.103, -0.050, 0.062), vec(0.092, -0.090, 0.064)], 0.0190, 0.20, 26)
        else:
            hair.drop("hair", side * 1.02, 0.066, [(side * 1.06, 0.014, 0.011), vec(side * 0.104, -0.050, -0.064), vec(side * 0.100, -0.096, -0.068), vec(side * 0.082, -0.134, -0.078)], 0.0220, 0.009, steps=20)
    # The fringe sweeps across the forehead.
    for k, (a, tip, bend, width, tone) in enumerate(((0.52, 0.026, 0.04, 0.0185, "hair"), (0.28, 0.014, -0.04, 0.0195, "hair_light"), (0.04, 0.008, -0.10, 0.0205, "hair"), (-0.20, 0.010, -0.14, 0.0205, "hair_light"), (-0.44, 0.006, -0.16, 0.0205, "hair"), (-0.68, -0.016, -0.18, 0.0195, "hair_light"))):
        up = 0.0165 - 0.0020 * k
        hair.drop(tone, a * 0.90, 0.078, [(a + bend * 0.25, 0.056, up + 0.001), (a + bend * 0.65, (0.056 + tip) / 2, up + 0.002), (a + bend, tip, up - 0.004)], width, up, steps=28, flat=0.20)
    for a, tip, bend in ((0.16, 0.000, -0.10), (-0.32, -0.004, -0.14)):
        hair.drop("hair_light", a, 0.070, [(a + bend * 0.4, 0.040, 0.019), (a + bend, tip, 0.012)], 0.0052, 0.015, steps=14)
    # A loose strand in front of the free ear.
    hair.drop("hair", 0.78, 0.066, [(0.88, 0.026, 0.012), vec(0.097, -0.030, -0.066), vec(0.093, -0.074, -0.070), vec(0.082, -0.112, -0.078)], 0.0100, 0.010, steps=24)
    face(p, head, hair.spots, tilt=0.0010, brow=0.0014, size=1.10)
    # The ear unit.
    ear = Skin([(-0.06, 0.103, 0.10, 0.10), (0.04, 0.105, 0.10, 0.10)]).around(-0.012, PI / 2)
    plate(p, "Head", "gear", ear, [(0.024 * math.sin(k * PI / 6), 0.028 * math.cos(k * PI / 6)) for k in range(12)], 0.009, 0.005, 0.2, base=-0.022)
    plate(p, "Head", "metal", ear, [(0.015 * math.sin(k * PI / 6), 0.017 * math.cos(k * PI / 6)) for k in range(12)], 0.012, 0.002, 0.2)
    stripe(p, "Head", "light", ear, [(-0.0125, -0.021), (0.0, -0.0245), (0.0125, -0.021)], [0.0014] * 3, 0.0100, 0.006, 8)
    p.narrow("Head", 0.9)

    for side in SIDES:
        arm = Arm(side)
        out = arm.outside(0.3)
        if side > 0:
            # A wide sleeve with a knitted cuff, and arrows printed down it.
            sleeve = wrinkled([(-0.25, 0.046, 0.046, 0.046), (0.0, 0.061, 0.061, 0.061), (0.4, 0.063, 0.063, 0.063), (0.9, 0.062, 0.065, 0.062), (1.25, 0.062, 0.065, 0.062), (1.58, 0.058, 0.058, 0.058), (1.72, 0.044, 0.044, 0.044)],
                              folds([(0.70, 0.17, 2, 0), (1.05, 0.13, 2, 1), (1.40, 0.11, 3, 2), (1.60, 0.09, 4, 0)], 0.0046), arm.center, arm.axes)
            body(p, arm.part, "cloth", sleeve, 50, 30)
            for k in range(4):
                sheet(p, arm.part, "dark", sleeve, 0.36 + k * 0.125, 0.425 + k * 0.125, out - 0.62, out + 0.62, 0.0012, 0.003, 2, 16, lambda a, o=out: 0.10 * (1 - abs(a - o) / 0.62))
            cuff = arm.skin([(1.66, 0.041, 0.041, 0.041), (1.80, 0.039, 0.039, 0.039), (1.90, 0.036, 0.036, 0.036), (2.02, 0.029, 0.029, 0.029)])
            body(p, arm.part, "cloth", cuff, 10, 24, 0.004)
            sheet(p, arm.part, "dark", cuff, 1.86, 1.95, lift=0.0030, thick=0.006, rows=2, sides=28)
        else:
            # The other arm is a machine: plates around a thin core.
            sleeve = wrinkled([(-0.25, 0.044, 0.044, 0.044), (0.0, 0.060, 0.060, 0.060), (0.35, 0.066, 0.066, 0.066), (0.52, 0.064, 0.064, 0.064)], folds([(0.35, 0.14, 3, 0)], 0.0036), arm.center, arm.axes)
            body(p, arm.part, "cloth", sleeve, 16, 28)
            sheet(p, arm.part, "dark", sleeve, 0.44, 0.53, lift=0.004, thick=0.010, rows=2, sides=30)
            core = arm.skin([(0.30, 0.034, 0.034, 0.034), (0.85, 0.029, 0.029, 0.029), (1.0, 0.034, 0.034, 0.034), (1.15, 0.030, 0.030, 0.030), (1.95, 0.024, 0.024, 0.024)])
            body(p, arm.part, "metal", core, 26, 20, 0.004)
            upper = arm.skin([(0.54, 0.046, 0.046, 0.046), (0.66, 0.051, 0.051, 0.051), (0.88, 0.043, 0.043, 0.043)])
            lower = arm.skin([(1.18, 0.042, 0.042, 0.042), (1.34, 0.052, 0.052, 0.052), (1.60, 0.048, 0.048, 0.048), (1.86, 0.036, 0.036, 0.036)])
            sheet(p, arm.part, "light", core, 1.30, 1.66, lift=0.006, thick=0.006, rows=2, sides=20)
            for half in (0.0, PI):
                sheet(p, arm.part, "plate", upper, 0.56, 0.86, out + half - 1.36, out + half + 1.36, 0.0, 0.009, 6, 18)
                sheet(p, arm.part, "plate", lower, 1.20, 1.50, out + half - 1.36, out + half + 1.36, 0.0, 0.009, 6, 18, lambda a, o=out + half: 0.05 * (abs(a - o) / 1.36) ** 2)
                sheet(p, arm.part, "plate", lower, 1.54, 1.84, out + half - 1.36, out + half + 1.36, 0.0, 0.009, 6, 18, lambda a, o=out + half: 0.05 * (abs(a - o) / 1.36) ** 2)
            middle, axis = arm.center(1.0), arm.normal
            for radius, half, color in ((0.037, 0.030, "dark"), (0.026, 0.037, "metal"), (0.012, 0.040, "light")):
                strand(p, arm.part, color, [middle - axis * half, middle, middle + axis * half], [radius] * 3, unit(np.cross(axis, vec(0, 1, 0.2))), 1.0, 4, 20, 0)
        # Shoulder pads in the team's color.
        sheet(p, arm.part, "team", sleeve, -0.18, 0.20, out - 0.95, out + 0.95, 0.009, 0.010, 7, 20, lambda a, o=out: -0.08 * (abs(a - o) / 0.95) ** 2)
    hands(p, "dark", "plate")

    for name, side in (("L", -1.0), ("R", 1.0)):
        hip, shin = "Hip" + name, "Shin" + name
        joggers(p, name, side)
        boot(p, shin, FOOT, 0.165, side=side)
    return p


if __name__ == "__main__":
    folder = sys.argv[sys.argv.index("--") + 1]
    chosen = sys.argv[sys.argv.index("--") + 2:]
    for make in (warden, specter, vesper):
        if not chosen or make.__name__ in chosen:
            make().write(folder)
