"""Sculpts the people in a match and writes one .glb file for each.

    blender -b --factory-startup -P game/tools/make_people.py -- game/style/people

Everything is in meters: x to the right, y up, and people look along -z. Each
file holds the parts that `fighters.gd` moves: Body, Head, Arms, HipL, HipR,
ShinL and ShinR, each around its own joint. Materials only have names here;
`people.gd` gives them their colors.
"""

import math
import sys

import bmesh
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


class Person:
    def __init__(self, name):
        self.name = name
        self.parts = {}

    def add(self, part, material, points, faces):
        self.parts.setdefault(part, []).append((material, points, faces))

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
            for name, points, faces in chunks:
                corners = [whole.verts.new((p[0], -p[2], p[1])) for p in points]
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
            whole.to_mesh(mesh)
            whole.free()
            mesh.set_sharp_from_angle(angle=math.radians(50))
            total += len(mesh.polygons)
            bpy.context.scene.collection.objects.link(bpy.data.objects.new(part, mesh))
        bpy.ops.export_scene.gltf(
            filepath=f"{folder}/{self.name}.glb", export_format="GLB", export_yup=True,
            export_texcoords=False, export_animations=False, export_apply=False)
        print(f"PERSON {self.name}: {total} triangles")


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


def body(person, part, material, skin, rows=20, sides=28, dome=0.012):
    lines = []
    ends = []
    for end, sign in ((skin.low, -1), (skin.high, 1)):
        middle = skin.center(end)
        e = (skin.high - skin.low) * 1e-3
        along = unit(skin.center(end) - skin.center(end - sign * e))
        rings = []
        for k in range(1, 3):
            turn = k / 2 * PI / 2
            rings.append([middle + (skin.at(end, 2 * PI * i / sides) - middle) * max(math.cos(turn), 0.02) + along * dome * math.sin(turn)
                          for i in range(sides)])
        ends.append(rings)
    lines += ends[0][::-1]
    for r in range(rows + 1):
        t = skin.low + (skin.high - skin.low) * r / rows
        lines.append([skin.at(t, 2 * PI * i / sides) for i in range(sides)])
    lines += ends[1]
    points, faces = grid(lines, True)
    faces.append(tuple(range(sides)))
    faces.append(tuple(range(len(points) - sides, len(points))))
    person.add(part, material, points, faces)


def sheet(person, part, material, skin, low, high, start=-PI, end=PI, lift=0.004, thick=0.006, rows=8, sides=40, tilt=None, soft=0.0015):
    """Cloth, a strap or a shell over part of a surface. `lift` may depend on the
    height and the angle, and `tilt` moves it up depending on the angle."""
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
        loops.append([skin.at(t + shift(a), a, raise_by(t, a) - less) for a in angles])
    # The inside is hardly ever seen.
    inner = rounded[::-1] if rows < 4 else rounded[::-1][::3] + ([rounded[0]] if (len(rounded) - 1) % 3 else [])
    for share, _ in inner:
        t = low + (high - low) * share
        loops.append([skin.at(t + shift(a), a, raise_by(t, a) - thick) for a in angles])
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


# Arms and hands.

class Arm:
    """An arm from the shoulder (0) over the elbow (1) to the wrist (2)."""

    POINTS = {
        1.0: (vec(0.176, 1.405, 0.004), vec(0.268, 1.175, -0.035), vec(0.140, 1.268, -0.165)),
        -1.0: (vec(-0.176, 1.405, 0.004), vec(-0.182, 1.170, -0.215), vec(0.066, 1.292, -0.480)),
    }

    def __init__(self, side):
        self.side = side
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
    body(person, "Arms", material, palm, 8, 16, 0.010)
    plate(person, "Arms", back, palm.around(0.6, PI / 2), [(-0.022, -0.018), (0.022, -0.018), (0.024, 0.014), (-0.018, 0.018)], 0.006, 0.003)
    for i in range(4):
        y = 1.325 - i * 0.0185
        z = -0.196 + i * 0.0050
        if i == 0:
            path = [vec(x + 0.030, y - 0.002, z + 0.010), vec(x + 0.031, y, z - 0.022), vec(x + 0.024, y - 0.001, z - 0.050), vec(x + 0.008, y - 0.004, z - 0.066)]
        else:
            path = [vec(x + 0.030, y, z + 0.008), vec(x + 0.028, y, z - 0.026), vec(x + 0.004, y - 0.001, z - 0.043), vec(x - 0.020, y - 0.002, z - 0.028), vec(x - 0.021, y - 0.003, z - 0.008)]
        strand(person, "Arms", tips, path, [0.0100, 0.0098, 0.0092, 0.0080, 0.0050][: len(path)], vec(0, 1, 0.01), 0.95, 12, 8, 0)
    strand(person, "Arms", tips, [vec(x + 0.022, 1.318, -0.165), vec(x - 0.004, 1.330, -0.158), vec(x - 0.022, 1.330, -0.182), vec(x - 0.023, 1.327, -0.208)],
           [0.0115, 0.0110, 0.0095, 0.0055], vec(0, 1, 0.01), 0.95, 12, 8, 0)
    # Left: the palm below, fingers up the far side, the thumb up the near one.
    palm = Skin([(0, 0.022, 0.018, 0.018), (0.4, 0.034, 0.018, 0.016), (0.85, 0.036, 0.016, 0.014), (1.0, 0.030, 0.012, 0.011)],
                lambda t: vec(0.070, 1.296, -0.470) * (1 - t) + vec(0.124, 1.312, -0.505) * t,
                lambda t: (unit(vec(0.2, 0, -1)), unit(vec(-0.25, 1, 0))))
    body(person, "Arms", material, palm, 8, 16, 0.010)
    for i in range(4):
        z = -0.470 - i * 0.0190
        path = [vec(x - 0.012, 1.311, z - 0.004), vec(x + 0.018, 1.312, z - 0.006), vec(x + 0.034, 1.330, z - 0.008), vec(x + 0.032, 1.352, z - 0.006), vec(x + 0.027, 1.362, z - 0.004)]
        strand(person, "Arms", tips, path, [0.0098, 0.0098, 0.0092, 0.0082, 0.0050], vec(0, 0, -1), 0.95, 12, 8, 0)
    strand(person, "Arms", tips, [vec(0.078, 1.302, -0.478), vec(x - 0.034, 1.326, -0.492), vec(x - 0.033, 1.346, -0.510), vec(x - 0.030, 1.356, -0.528)],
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

def face(person, mask=False, tilt=0.0):
    """A stylized face: large eyes in their sockets, a small nose, a narrow chin."""

    def warp(spot, t, a):
        if math.cos(a) <= 0:
            return spot
        x, y = abs(spot[0]), t
        bump = lambda cx, cy, wx, wy: math.exp(-(((x - cx) / wx) ** 2) - ((y - cy) / wy) ** 2)
        ahead = -0.0075 * bump(0.041, -0.020, 0.020, 0.019)
        ahead += 0.0030 * bump(0.030, 0.012, 0.026, 0.010)
        ahead += 0.0035 * bump(0.052, -0.052, 0.018, 0.013)
        # The nose comes to a small point.
        ridge = min(max((0.004 - y) / 0.062, 0.0), 1.0) ** 1.6 * (1.0 if y > -0.058 else math.exp(-(((y + 0.058) / 0.0045) ** 2)))
        ahead += 0.0135 * ridge * math.exp(-((x / (0.0045 + 0.0035 * ridge)) ** 2))
        ahead += 0.0024 * bump(0.0, -0.0795, 0.012, 0.0030) + 0.0030 * bump(0.0, -0.0880, 0.010, 0.0036)
        ahead += 0.0030 * bump(0.0, -0.1080, 0.014, 0.0080)
        return spot + vec(0, 0, -ahead)

    skull = Skin([(-0.1185, 0.012, 0.078, -0.030), (-0.1130, 0.028, 0.086, 0.010), (-0.1000, 0.045, 0.091, 0.034), (-0.0800, 0.064, 0.0945, 0.058), (-0.0550, 0.0815, 0.0965, 0.076),
                  (-0.0250, 0.0940, 0.0975, 0.093), (0.0050, 0.0985, 0.0990, 0.102), (0.0400, 0.0975, 0.0985, 0.103), (0.0750, 0.0830, 0.0830, 0.090), (0.1020, 0.0530, 0.0520, 0.060), (0.1150, 0.0160, 0.0160, 0.020)], warp=warp)
    body(person, "Head", "skin", skull, 48, 60, 0.002)
    for side in SIDES:
        draw = dict(mirror=side, at=(0.0415, -0.0205))
        place = skull.front
        lid = [(-0.0215, -0.0035), (-0.0150, 0.0085), (-0.0020, 0.0150), (0.0115, 0.0140), (0.0220, 0.0050 + tilt)]
        low = [(0.0215, 0.0000), (0.0120, -0.0125), (-0.0020, -0.0155), (-0.0140, -0.0120)]
        plate(person, "Head", "white", place, lid + low, 0.0006, 0.0002, 0.2, **draw)
        oval = lambda w, h, x=0.0, y=0.0, n=18: [(x + math.sin(2 * PI * i / n) * w, y + math.cos(2 * PI * i / n) * h) for i in range(n)]
        plate(person, "Head", "eyes_dark", place, oval(0.0122, 0.0150, -0.0008, -0.0004), 0.0013, 0.0003, 0, **draw)
        plate(person, "Head", "eyes", place, oval(0.0102, 0.0112, -0.0008, -0.0034), 0.0017, 0.0003, 0, **draw)
        plate(person, "Head", "lash", place, oval(0.0044, 0.0068, -0.0008, -0.0008), 0.0021, 0.0003, 0, **draw)
        # Light falls onto both eyes from the same side.
        shine = dict(mirror=1.0, at=(side * 0.0407, -0.0205))
        plate(person, "Head", "shine", place, oval(0.0036, 0.0044, -0.0048, 0.0060), 0.0026, 0.0003, 0, **shine)
        plate(person, "Head", "shine", place, oval(0.0018, 0.0021, 0.0050, -0.0080), 0.0026, 0.0003, 0, **shine)
        stripe(person, "Head", "lash", place, [(-0.0235, -0.0060), (-0.0165, 0.0085), (-0.0020, 0.0160), (0.0120, 0.0150), (0.0225, 0.0065 + tilt), (0.0300, 0.0085 + tilt * 1.5)],
               [0.0010, 0.0024, 0.0032, 0.0036, 0.0036, 0.0006], 0.0034, steps=22, **draw)
        stripe(person, "Head", "lash", place, [(0.0205, 0.0010), (0.0240, -0.0035), (0.0285, -0.0050)], [0.0022, 0.0018, 0.0004], 0.0026, steps=6, **draw)
        stripe(person, "Head", "lash", place, [(0.0210, -0.0030), (0.0120, -0.0140), (-0.0020, -0.0170)], [0.0012, 0.0010, 0.0003], 0.0016, steps=10, **draw)
        stripe(person, "Head", "crease", place, [(-0.0130, 0.0165), (-0.0010, 0.0222), (0.0130, 0.0210), (0.0230, 0.0140)], [0.0003, 0.0008, 0.0009, 0.0003], 0.0008, steps=10, **draw)
        stripe(person, "Head", "brow", place, [(-0.0230, 0.0300), (-0.0030, 0.0370), (0.0150, 0.0380 + tilt), (0.0300, 0.0310 + tilt)], [0.0020, 0.0026, 0.0022, 0.0004], 0.0022, steps=14, **draw)
    if not mask:
        stripe(person, "Head", "crease", skull.front, [(-0.0042, -0.0605), (0.0, -0.0622), (0.0050, -0.0600)], [0.0003, 0.0009, 0.0003], 0.0007, steps=8)
        stripe(person, "Head", "crease", skull.front, [(-0.0140, -0.0825), (-0.0060, -0.0842), (0.0, -0.0836), (0.0060, -0.0842), (0.0150, -0.0815)], [0.0003, 0.0011, 0.0010, 0.0011, 0.0003], 0.0008, steps=14)
        stripe(person, "Head", "lips", skull.front, [(-0.0070, -0.0905), (0.0, -0.0915), (0.0070, -0.0905)], [0.0003, 0.0011, 0.0003], 0.0008, steps=8)
    return skull


def scalp(grow=0.0):
    """The surface that hair lies on."""
    return Skin([(-0.090, 0.070 + grow, 0.070 + grow, 0.076 + grow), (-0.040, 0.099 + grow, 0.099 + grow, 0.103 + grow), (0.010, 0.1065 + grow, 0.107 + grow, 0.112 + grow),
                 (0.050, 0.1030 + grow, 0.103 + grow, 0.110 + grow), (0.085, 0.082 + grow, 0.082 + grow, 0.090 + grow), (0.112, 0.048 + grow, 0.048 + grow, 0.054 + grow), (0.126 + grow, 0.008, 0.008, 0.010)])


def cap_of_hair(person, skin, hairline, material="hair"):
    """Hair that lies flat, down to a line that depends on the angle."""
    rows, sides = 14, 56
    lines = []
    for r in range(rows + 1):
        s = r / rows
        line = []
        for i in range(sides):
            a = 2 * PI * i / sides
            low = hairline(a)
            t = low + (skin.high - low) * s
            # Shallow grooves run from the crown.
            groove = 0.0018 * math.cos(a * 14) * math.sin(PI * min(s * 1.2, 1.0))
            line.append(skin.at(t, a, groove))
        lines.append(line)
    inside = [[p * 0.90 for p in lines[0]]]
    points, faces = grid(inside + lines, True)
    faces.append(tuple(range(sides)))
    faces.append(tuple(range(len(points) - sides, len(points))))
    person.add("Head", material, points, faces)


def lock(person, material, skin, path, widths, flat=0.40, part="Head", steps=16):
    """A lock of hair. Its path holds the angle, the height and the distance from
    the scalp, or points in space."""
    points = [p if isinstance(p, np.ndarray) else skin.at(min(max(p[1], skin.low), skin.high), p[0], p[2]) + vec(0, min(p[1] - skin.low, 0.0), 0) for p in path]
    strand(person, part, material, points, widths, lambda p: unit(vec(p[0], max(p[1], 0.0) * 0.9 + 0.002, p[2])), flat, steps)


# The characters.

def warden():
    p = Person("warden")
    torso = Skin([(0.81, 0.158, 0.106, 0.112, 0.9), (0.92, 0.156, 0.108, 0.108, 0.9), (1.04, 0.154, 0.108, 0.104, 0.9), (1.20, 0.172, 0.116, 0.112, 0.9), (1.33, 0.186, 0.118, 0.116, 0.9),
                  (1.41, 0.170, 0.098, 0.104), (1.46, 0.105, 0.074, 0.084), (1.50, 0.074, 0.070, 0.076), (1.60, 0.068, 0.068, 0.072)])
    body(p, "Body", "cloth", torso, 30, 40)
    # The carrier: soft armor, and hard plates on it.
    vest = Skin([(1.02, 0.166, 0.120, 0.120, 0.72), (1.10, 0.172, 0.128, 0.126, 0.72), (1.26, 0.182, 0.136, 0.130, 0.72), (1.36, 0.170, 0.130, 0.126, 0.74), (1.415, 0.130, 0.108, 0.112, 0.80)])
    body(p, "Body", "gear", vest, 18, 40, 0.008)
    chest = vest.around(1.29, 0.0)
    for side in SIDES:
        plate(p, "Body", "plate", chest, [(0.005, -0.100), (0.070, -0.112), (0.122, -0.055), (0.120, 0.040), (0.078, 0.082), (0.030, 0.066), (0.005, 0.042)], 0.017, 0.006, 0.14, side)
        plate(p, "Body", "dark", chest, [(0.040, -0.020), (0.095, 0.000), (0.095, 0.008), (0.040, -0.012)], 0.0185, 0.001, 0.1, side)
        plate(p, "Body", "team", chest, [(0.088, 0.018), (0.112, 0.020), (0.110, 0.040), (0.092, 0.056)], 0.0190, 0.001, 0.1, side)
        # Straps over the shoulders.
        strand(p, "Body", "gear", [vec(side * 0.088, 1.355, -0.128), vec(side * 0.098, 1.425, -0.092), vec(side * 0.102, 1.452, -0.010), vec(side * 0.098, 1.425, 0.080), vec(side * 0.088, 1.340, 0.128)],
               [0.023] * 3, lambda q: unit(vec(0, q[1] - 1.30, q[2])), 0.30, 16, 10, 0)
        block(p, "Body", "metal", (0.038, 0.020, 0.012), (side * 0.092, 1.392, -0.116), (-0.55, 0, 0), 0.003)
        # Plates on the sides.
        plate(p, "Body", "plate", vest.around(1.16, side * PI / 2), [(-0.052, -0.066), (0.052, -0.066), (0.062, 0.030), (0.034, 0.060), (-0.034, 0.060), (-0.062, 0.030)], 0.012, 0.005)
    low = vest.around(1.085, 0.0)
    for i in range(3):
        pouch(p, "Body", "gear", low, 0.033, 0.040, 0.030, ((i - 1) * 0.080, 0.0))
    # Belt.
    sheet(p, "Body", "dark", torso, 0.895, 0.942, lift=0.010, thick=0.014, rows=1, sides=48)
    buckle(p, "Body", torso.around(0.918, 0.0), 0.026, 0.020, 0.014)
    for a in (-1.15, 1.15, 2.2, -2.2):
        pouch(p, "Body", "gear", torso.around(0.885, a), 0.030, 0.036, 0.036)
    # The pack.
    pack = Skin([(1.07, 0.098, 0.040, 0.034, 0.6), (1.12, 0.116, 0.050, 0.046, 0.6), (1.32, 0.112, 0.050, 0.046, 0.6), (1.385, 0.086, 0.040, 0.030, 0.6)], lambda t: vec(0, t, 0.158))
    body(p, "Body", "plate", pack, 14, 36, 0.008)
    back = pack.around(1.23, PI)
    plate(p, "Body", "gear", back, [(-0.050, -0.105), (0.050, -0.105), (0.066, 0.040), (0.040, 0.100), (-0.040, 0.100), (-0.066, 0.040)], 0.010, 0.004)
    for side in SIDES:
        plate(p, "Body", "light", back, [(0.022, -0.070), (0.032, -0.070), (0.036, 0.050), (0.026, 0.050)], 0.013, 0.001, 0.2, side)
    strand(p, "Body", "metal", [vec(0.092, 1.33, 0.176), vec(0.094, 1.40, 0.180), vec(0.096, 1.46, 0.184)], [0.010, 0.009, 0.007], vec(0, 0, 1), 1.0, 6, 10, 0)
    strand(p, "Body", "dark", [vec(0.096, 1.44, 0.183), vec(0.100, 1.60, 0.192), vec(0.108, 1.75, 0.206)], [0.0034, 0.0030, 0.0022], vec(0, 0, 1), 1.0, 8, 6, 0)
    # A gorget around the neck.
    neck = Skin([(1.445, 0.112, 0.098, 0.104), (1.500, 0.098, 0.096, 0.098), (1.548, 0.092, 0.096, 0.094)])
    sheet(p, "Body", "dark", neck, 1.445, 1.548, lift=0.0, thick=0.012, rows=5, sides=40)
    sheet(p, "Body", "team", neck, 1.528, 1.545, 0.5, 2 * PI - 0.5, 0.003, 0.006, 1, 36)

    # The helmet is one smooth dark shell with armor laid onto it.
    dome = Skin([(-0.112, 0.050, 0.084, 0.030, 0.9), (-0.090, 0.070, 0.102, 0.064, 0.9), (-0.050, 0.090, 0.110, 0.092, 0.9), (0.000, 0.101, 0.112, 0.108, 0.95), (0.050, 0.102, 0.110, 0.112), (0.090, 0.082, 0.086, 0.094), (0.118, 0.046, 0.046, 0.056), (0.127, 0.012, 0.012, 0.016)])
    body(p, "Head", "dark", dome, 30, 48, 0.002)
    front = dome.front
    for side in SIDES:
        # Jaw, cheek and brow plates leave a gap for the visor.
        plate(p, "Head", "plate", front, [(0.004, -0.104), (0.026, -0.103), (0.052, -0.080), (0.060, -0.046), (0.038, -0.030), (0.004, -0.044)], 0.012, 0.004, 0.14, side)
        plate(p, "Head", "gear", dome.around(-0.045, side * 1.12), [(-0.030, -0.030), (0.030, -0.018), (0.034, 0.022), (-0.036, 0.018)], 0.009, 0.004, 0.16, side)
        plate(p, "Head", "light", front, [(0.006, -0.026), (0.040, -0.018), (0.080, 0.006), (0.078, 0.018), (0.038, -0.001), (0.006, -0.010)], 0.0035, 0.001, 0.12, side)
        plate(p, "Head", "dark", front, [(0.018, -0.090), (0.024, -0.090), (0.034, -0.062), (0.028, -0.062)], 0.0135, 0.001, 0.1, side)
        plate(p, "Head", "team", dome.around(0.050, side * 1.05), [(-0.020, -0.026), (0.016, -0.026), (0.026, 0.020), (-0.008, 0.024)], 0.0165, 0.002, 0.14, side)
        # Ear covers with a sensor.
        ear = dome.around(-0.004, side * (PI / 2 + 0.10))
        plate(p, "Head", "gear", ear, [(0.027 * math.sin(k * PI / 4), 0.031 * math.cos(k * PI / 4)) for k in range(8)], 0.017, 0.005, 0.2)
        plate(p, "Head", "metal", ear, [(0.014 * math.sin(k * PI / 4), 0.016 * math.cos(k * PI / 4)) for k in range(8)], 0.021, 0.003, 0.2)
    sheet(p, "Head", "plate", dome, 0.018, 0.122, -PI, PI, lambda t, a: 0.013, 0.012, 12, 56, lambda a: 0.0 if abs(a) > 1.3 else 0.010 * (1 - abs(a) / 1.3))
    for x in (-0.036, 0.0, 0.036):
        strand(p, "Head", "dark" if x else "gear", [vec(x, 0.062, -0.116), vec(x, 0.106, -0.082), vec(x * 0.95, 0.135, -0.010), vec(x, 0.112, 0.074), vec(x, 0.050, 0.122)],
               [0.0085 if x else 0.012] * 3, lambda q: unit(vec(0, q[1], q[2])), 0.55, 18, 8, 0)
    # A cluster of lenses over one eye.
    block(p, "Head", "gear", (0.060, 0.030, 0.030), (0.034, 0.062, -0.122), (0.10, -0.28, 0), 0.007, 3)
    for dx, r in ((-0.015, 0.0100), (0.012, 0.0070)):
        c = vec(0.034 + dx, 0.062, -0.137 + dx * -0.28)
        strand(p, "Head", "dark", [c, c + vec(-0.003, 0, -0.008), c + vec(-0.006, 0, -0.016)], [r * 1.25] * 3, vec(0, 1, 0), 1.0, 4, 14, 0)
        strand(p, "Head", "light", [c + vec(-0.005, 0, -0.012), c + vec(-0.006, 0, -0.0168)], [r * 0.85] * 2, vec(0, 1, 0), 1.0, 2, 14, 0)

    for side in SIDES:
        arm = Arm(side)
        sleeve = wrinkled([(-0.25, 0.050, 0.050, 0.050), (0.0, 0.064, 0.064, 0.064), (0.5, 0.060, 0.060, 0.060), (1.0, 0.054, 0.056, 0.054), (1.35, 0.053, 0.053, 0.053), (1.9, 0.040, 0.040, 0.040)],
                          folds([(0.75, 0.16, 2, 0), (1.15, 0.14, 2, 1)], 0.0028), arm.center, arm.axes)
        body(p, "Arms", "cloth", sleeve, 34, 24)
        # Shoulder armor in two layers, elbow pad, and a guard on the forearm.
        out = arm.outside(0.1)
        shoulder = arm.skin([(-0.26, 0.056, 0.056, 0.056), (-0.05, 0.074, 0.074, 0.074), (0.25, 0.078, 0.078, 0.078), (0.52, 0.074, 0.074, 0.074)])
        sheet(p, "Arms", "plate", shoulder, 0.10, 0.50, out - 1.15, out + 1.15, 0.000, 0.010, 6, 20)
        sheet(p, "Arms", "team", shoulder, -0.20, 0.26, out - 1.30, out + 1.30, 0.008, 0.012, 8, 22)
        plate(p, "Arms", "light", shoulder.around(0.40, out), [(-0.030, -0.004), (0.030, -0.004), (0.030, 0.004), (-0.030, 0.004)], 0.0035, 0.001, 0.2)
        elbow = arm.axes(1.0)
        plate(p, "Arms", "gear", sleeve.around(1.0, 0.0), [(-0.032, -0.040), (0.032, -0.040), (0.040, 0.0), (0.032, 0.040), (-0.032, 0.040), (-0.040, 0.0)], 0.014, 0.006)
        sheet(p, "Arms", "plate", sleeve, 1.32, 1.82, -PI, PI, lambda t, a: 0.012 - 0.004 * (t - 1.32), 0.010, 6, 28)
        sheet(p, "Arms", "light", sleeve, 1.40, 1.43, -PI, PI, 0.0135, 0.004, 1, 28)
        plate(p, "Arms", "gear", sleeve.around(1.62, arm.outside(1.6)), [(-0.022, -0.045), (0.022, -0.045), (0.026, 0.040), (-0.026, 0.040)], 0.017, 0.003)
    hands(p, "dark", "plate")

    for name, side in (("L", -1.0), ("R", 1.0)):
        hip, shin = "Hip" + name, "Shin" + name
        thigh = wrinkled([(-0.450, 0.058, 0.064, 0.060), (-0.36, 0.067, 0.074, 0.070), (-0.22, 0.080, 0.090, 0.086), (-0.08, 0.090, 0.100, 0.102), (0.05, 0.090, 0.098, 0.106)],
                         folds([(-0.34, 0.05, 2, side), (-0.03, 0.05, 1, 2)], 0.0026))
        body(p, hip, "cloth", thigh, 28, 28)
        plate(p, hip, "plate", thigh.around(-0.20, side * 0.25), [(-0.048, -0.088), (0.044, -0.088), (0.062, 0.030), (0.040, 0.084), (-0.044, 0.084), (-0.060, 0.030)], 0.014, 0.005, 0.14)
        for h in (-0.255, -0.115):
            sheet(p, hip, "dark", thigh, h, h + 0.022, lift=0.005, thick=0.008, rows=1, sides=32)
        if side < 0:
            for i in range(2):
                pouch(p, hip, "gear", thigh.around(-0.19, side * PI / 2 + (i - 0.5) * 0.72), 0.026, 0.048, 0.024)
        else:
            block(p, hip, "gear", (0.030, 0.150, 0.062), (0.100, -0.20, 0.0), (0.08, 0, 0), 0.008, 3)
            block(p, hip, "dark", (0.026, 0.060, 0.034), (0.101, -0.105, 0.020), (0.35, 0, 0), 0.007, 3)
        calf = wrinkled([(FOOT + 0.09, 0.046, 0.048, 0.052), (-0.28, 0.054, 0.056, 0.064), (-0.16, 0.060, 0.058, 0.076), (-0.06, 0.056, 0.060, 0.062), (0.045, 0.058, 0.064, 0.060)],
                        folds([(-0.26, 0.05, 2, side)], 0.0024))
        body(p, shin, "cloth", calf, 24, 28)
        plate(p, shin, "plate", calf.around(-0.005, 0.0), [(-0.030, -0.058), (0.030, -0.058), (0.050, 0.0), (0.040, 0.044), (-0.040, 0.044), (-0.050, 0.0)], 0.024, 0.010, 0.16)
        for turn in SIDES:
            stripe(p, shin, "team", calf.around(-0.005, 0.0), [(0.0, -0.012), (0.014, 0.004), (0.028, 0.020)], [0.004] * 3, 0.0255, 0.020, 4, turn)
        plate(p, shin, "plate", calf.around(-0.175, 0.0), [(-0.026, -0.085), (0.026, -0.085), (0.042, 0.050), (0.026, 0.080), (-0.026, 0.080), (-0.042, 0.050)], 0.017, 0.006, 0.14)
        plate(p, shin, "light", calf.around(-0.175, 0.0), [(-0.004, -0.050), (0.004, -0.050), (0.004, 0.046), (-0.004, 0.046)], 0.0185, 0.001, 0.2)
        boot(p, shin, FOOT, 0.175, side=side)
    return p


def specter():
    p = Person("specter")
    torso = Skin([(0.81, 0.150, 0.100, 0.112), (0.90, 0.148, 0.098, 0.106), (1.00, 0.130, 0.092, 0.092), (1.07, 0.128, 0.092, 0.090), (1.18, 0.146, 0.104, 0.098), (1.30, 0.166, 0.112, 0.106), (1.38, 0.168, 0.098, 0.102),
                  (1.43, 0.130, 0.078, 0.088), (1.46, 0.082, 0.062, 0.072), (1.49, 0.054, 0.054, 0.058), (1.62, 0.049, 0.049, 0.054)])
    body(p, "Body", "dark", torso, 34, 40)
    front = torso.around(1.20, 0.0)
    for side in SIDES:
        plate(p, "Body", "plate", front, [(0.004, 0.012), (0.048, 0.020), (0.078, 0.070), (0.070, 0.120), (0.030, 0.140), (0.004, 0.130)], 0.010, 0.004, 0.14, side)
        for i in range(3):
            plate(p, "Body", "plate", front, [(0.004, -0.030 - i * 0.046), (0.040, -0.024 - i * 0.046), (0.046, 0.002 - i * 0.046), (0.004, 0.000 - i * 0.046)], 0.007, 0.003, 0.16, side)
        plate(p, "Body", "light", front, [(0.030, 0.150), (0.058, 0.160), (0.058, 0.166), (0.030, 0.156)], 0.004, 0.001, 0.1, side)
    # Trousers up to the waist, and two belts that cross.
    seat = Skin([(0.795, 0.160, 0.106, 0.120, 0.95), (0.87, 0.160, 0.108, 0.118), (0.955, 0.140, 0.100, 0.102)])
    body(p, "Body", "gear", seat, 10, 40, 0.006)
    sheet(p, "Body", "dark", seat, 0.905, 0.937, lift=0.008, thick=0.012, rows=1, sides=48)
    buckle(p, "Body", seat.around(0.921, 0.0), 0.022, 0.018, 0.012)
    sheet(p, "Body", "dark", seat, 0.868, 0.892, lift=0.009, thick=0.012, rows=1, sides=48, tilt=lambda a: 0.022 * math.sin(a + 0.4))
    pouch(p, "Body", "gear", seat.around(0.872, -1.15), 0.034, 0.042, 0.040)
    pouch(p, "Body", "gear", seat.around(0.880, -1.95), 0.026, 0.034, 0.034)
    # The jacket hangs open and falls in folds.
    coat = wrinkled([(0.94, 0.176, 0.128, 0.128), (1.02, 0.168, 0.126, 0.122), (1.14, 0.172, 0.128, 0.124), (1.28, 0.186, 0.132, 0.130), (1.38, 0.184, 0.118, 0.124), (1.435, 0.140, 0.096, 0.106)],
                    folds([(1.00, 0.07, 3, 0.5), (1.20, 0.06, 2, 2.0)], 0.0036))
    sheet(p, "Body", "cloth", coat, 0.945, 1.43, 0.66, 2 * PI - 0.66, 0.002, 0.008, 22, 56, soft=0.002)
    sheet(p, "Body", "dark", coat, 0.945, 0.985, 0.66, 2 * PI - 0.66, 0.006, 0.010, 2, 56)
    sheet(p, "Body", "light", coat, 0.990, 0.996, 0.70, 2 * PI - 0.70, 0.0045, 0.004, 1, 56)
    for side in SIDES:
        sheet(p, "Body", "plate", coat, 1.00, 1.36, min(side * 0.66, side * 0.80), max(side * 0.66, side * 0.80), 0.005, 0.008, 12, 3)
    sheet(p, "Body", "plate", coat, 1.325, 1.425, 0.95, 2 * PI - 0.95, 0.006, 0.010, 5, 48, lambda a: -0.030 * abs(math.cos(a)) ** 6)
    # The harness.
    sheet(p, "Body", "gear", coat, 1.170, 1.198, lift=0.008, thick=0.012, rows=1, sides=56)
    buckle(p, "Body", coat.around(1.184, 0.0), 0.020, 0.018, 0.012)
    for side in SIDES:
        strand(p, "Body", "gear", [vec(side * 0.112, 1.185, -0.126), vec(side * 0.116, 1.33, -0.128), vec(side * 0.112, 1.425, -0.070), vec(side * 0.106, 1.440, 0.020), vec(side * 0.080, 1.36, 0.124), vec(side * 0.030, 1.20, 0.134)],
               [0.013] * 3, lambda q: unit(vec(q[0] * 0.4, max(q[1] - 1.30, 0) * 1.5, q[2])), 0.30, 26, 8, 0)
        block(p, "Body", "metal", (0.030, 0.018, 0.010), (side * 0.116, 1.285, -0.140), (0, side * -0.3, 0), 0.003)
    spine = coat.around(1.27, PI)
    plate(p, "Body", "plate", spine, [(-0.030, -0.120), (0.030, -0.120), (0.058, -0.040), (0.050, 0.070), (-0.050, 0.070), (-0.058, -0.040)], 0.026, 0.008)
    plate(p, "Body", "light", spine, [(-0.005, -0.090), (0.005, -0.090), (0.005, 0.030), (-0.005, 0.030)], 0.029, 0.001, 0.2)
    # The collar stands up and flares out, with its points in front.
    collar = Skin([(1.405, 0.112, 0.092, 0.094), (1.450, 0.112, 0.098, 0.100), (1.510, 0.138, 0.122, 0.126), (1.575, 0.168, 0.150, 0.150)])
    rise = lambda a: 0.0
    lean = lambda t, a: 0.0
    sheet(p, "Body", "cloth", collar, 1.410, 1.555, 0.72, 2 * PI - 0.72, lean, 0.006, 10, 48, lambda a: -0.020 * math.cos(a / 1.0) ** 2 if math.cos(a) < 0 else 0.0)
    sheet(p, "Body", "team", collar, 1.415, 1.557, 0.74, 2 * PI - 0.74, -0.006, 0.004, 10, 48, lambda a: -0.020 * math.cos(a / 1.0) ** 2 if math.cos(a) < 0 else 0.0)

    skull = face(p, mask=True, tilt=0.0030)
    # The mask follows the jaw, with a ridge down the middle.
    guard = Skin([(-0.1200, 0.020, 0.085, 0.0), (-0.1080, 0.044, 0.098, 0.030), (-0.0850, 0.070, 0.1080, 0.060), (-0.0600, 0.086, 0.1140, 0.080), (-0.0360, 0.097, 0.1080, 0.090)],
                 warp=lambda s, t, a: s + vec(0, 0, -0.006 * math.exp(-((s[0] / 0.012) ** 2)) if math.cos(a) > 0 else 0))
    sheet(p, "Head", "plate", guard, -0.118, -0.044, -1.62, 1.62, 0.002, 0.010, 10, 44, lambda a: 0.010 * math.cos(a) ** 8 - 0.004 * abs(math.sin(a)))
    sheet(p, "Head", "team", guard, -0.119, -0.108, -1.40, 1.40, 0.004, 0.008, 2, 40)
    for side in SIDES:
        cheek = guard.around(-0.078, side * 0.62)
        plate(p, "Head", "dark", cheek, [(-0.018, -0.014), (0.016, -0.010), (0.020, 0.014), (-0.014, 0.012)], 0.006, 0.002, 0.2)
        for i in range(3):
            stripe(p, "Head", "light", cheek, [(-0.010 + i * 0.009, -0.007), (-0.006 + i * 0.009, 0.007)], [0.0014, 0.0014], 0.0075, 0.004, 2)
        ear = Skin([(-0.024, 0.099, 0.10, 0.10), (0.03, 0.105, 0.10, 0.10)]).around(-0.020, side * (PI / 2 + 0.05))
        plate(p, "Head", "metal", ear, [(0.019 * math.sin(k * PI / 4), 0.021 * math.cos(k * PI / 4)) for k in range(8)], 0.016, 0.004, 0.2)

    # Hair in full, tapered locks.
    hair = scalp()
    cap_of_hair(p, hair, lambda a: 0.052 if abs(math.atan2(math.sin(a), math.cos(a))) < 0.9 else -0.045 if abs(math.atan2(math.sin(a), math.cos(a))) > 1.5 else 0.052 - 0.097 * (abs(math.atan2(math.sin(a), math.cos(a))) - 0.9) / 0.6)
    crown = vec(0.012, 0.128, -0.022)
    for a, tip, width, bend, tone in [(-0.86, -0.030, 0.021, -0.10, "hair"), (-0.52, 0.002, 0.024, -0.12, "hair_light"), (-0.18, -0.020, 0.023, -0.14, "hair"), (0.14, 0.012, 0.021, 0.10, "hair_light"), (0.44, -0.004, 0.023, 0.14, "hair"), (0.80, -0.034, 0.022, 0.12, "hair_light")]:
        lock(p, tone, hair, [crown, (a * 0.75, 0.100, 0.006), (a, 0.058, 0.012), (a + bend * 0.5, (0.058 + tip) / 2, 0.013), (a + bend, tip, 0.010)], [0.008, width * 0.9, width, width * 0.72, 0.0006])
    for side, end in ((-1.0, -0.185), (1.0, -0.150)):
        lock(p, "hair", hair, [crown, (side * 1.10, 0.080, 0.008), (side * 1.18, 0.010, 0.014), (side * 1.08, -0.060, 0.016), vec(side * 0.098, end * 0.70, -0.086), vec(side * 0.078, end, -0.112)], [0.008, 0.024, 0.025, 0.021, 0.013, 0.0006], steps=22)
        lock(p, "hair_dark", hair, [crown, (side * 1.45, 0.070, 0.004), (side * 1.52, 0.000, 0.008), (side * 1.50, -0.070, 0.012), vec(side * 0.108, -0.115, -0.026), vec(side * 0.100, -0.150, -0.040)], [0.008, 0.026, 0.028, 0.024, 0.014, 0.0006], steps=22)
        lock(p, "hair", hair, [crown, (side * 1.85, 0.070, 0.006), (side * 1.95, 0.000, 0.011), (side * 1.95, -0.080, 0.018), vec(side * 0.112, -0.170, 0.070), vec(side * 0.140, -0.225, 0.090)], [0.008, 0.032, 0.036, 0.032, 0.018, 0.0006], steps=22)
        lock(p, "hair_dark", hair, [crown, (side * 2.30, 0.070, 0.004), (side * 2.40, 0.000, 0.009), (side * 2.42, -0.080, 0.018), vec(side * 0.078, -0.190, 0.108), vec(side * 0.098, -0.250, 0.132)], [0.008, 0.032, 0.036, 0.032, 0.018, 0.0006], steps=22)
        lock(p, "hair", hair, [crown, (side * 2.72, 0.070, 0.007), (side * 2.80, 0.000, 0.013), (side * 2.80, -0.080, 0.022), vec(side * 0.040, -0.200, 0.128), vec(side * 0.026, -0.270, 0.160)], [0.008, 0.032, 0.036, 0.034, 0.020, 0.0006], steps=22)
    # One strand has its own will.
    strand(p, "Head", "hair", [vec(0.010, 0.124, -0.020), vec(0.036, 0.164, -0.024), vec(0.082, 0.172, -0.030), vec(0.118, 0.142, -0.038)], [0.006, 0.0075, 0.006, 0.0005], vec(0, 0.3, -1), 0.5, 16)

    for side in SIDES:
        arm = Arm(side)
        sleeve = wrinkled([(-0.25, 0.046, 0.046, 0.046), (0.0, 0.062, 0.062, 0.062), (0.4, 0.062, 0.062, 0.062), (0.9, 0.060, 0.064, 0.060), (1.25, 0.066, 0.070, 0.066), (1.50, 0.066, 0.068, 0.066), (1.62, 0.046, 0.046, 0.046)],
                          folds([(0.72, 0.17, 2, 0), (1.12, 0.15, 2, 1), (1.50, 0.10, 3, 0)], 0.0040), arm.center, arm.axes)
        body(p, "Arms", "cloth", sleeve, 44, 28)
        out = arm.outside(0.2)
        cuff = arm.skin([(1.56, 0.046, 0.046, 0.046), (1.74, 0.042, 0.042, 0.042), (1.92, 0.034, 0.034, 0.034), (2.02, 0.030, 0.030, 0.030)])
        body(p, "Arms", "dark", cuff, 10, 24, 0.004)
        sheet(p, "Arms", "light", cuff, 1.640, 1.660, lift=0.0030, thick=0.005, rows=1, sides=28)
        sheet(p, "Arms", "plate", cuff, 1.70, 1.92, arm.outside(1.8) - 1.2, arm.outside(1.8) + 1.2, 0.007, 0.009, 4, 18)
        # A pointed shoulder plate, and a strap around the sleeve.
        sheet(p, "Arms", "team", sleeve, -0.18, 0.22, out - 0.95, out + 0.95, 0.010, 0.010, 7, 20, lambda a, o=out: 0.10 * (1 - abs(a - o) / 0.95))
        sheet(p, "Arms", "dark", sleeve, 0.52, 0.60, lift=0.005, thick=0.008, rows=1, sides=30)
        buckle(p, "Arms", sleeve.around(0.56, arm.outside(0.56)), 0.012, 0.012, 0.008)
    hands(p, "dark", "plate")

    for name, side in (("L", -1.0), ("R", 1.0)):
        hip, shin = "Hip" + name, "Shin" + name
        thigh = wrinkled([(-0.450, 0.062, 0.068, 0.062), (-0.36, 0.070, 0.077, 0.070), (-0.22, 0.079, 0.088, 0.084), (-0.08, 0.087, 0.096, 0.102), (0.05, 0.088, 0.094, 0.106)],
                         folds([(-0.36, 0.05, 2, side), (-0.17, 0.05, 1, 1), (-0.02, 0.05, 1, 2)], 0.0036))
        body(p, hip, "gear", thigh, 32, 28)
        sheet(p, hip, "dark", thigh, -0.190, -0.166, lift=0.006, thick=0.009, rows=1, sides=32)
        buckle(p, hip, thigh.around(-0.178, side * 0.7), 0.014, 0.015, 0.009)
        if side > 0:
            sheet(p, hip, "dark", thigh, -0.262, -0.242, lift=0.006, thick=0.009, rows=1, sides=32)
            block(p, hip, "dark", (0.028, 0.150, 0.060), (0.096, -0.21, 0.0), (0.08, 0, 0), 0.008, 3)
            block(p, hip, "metal", (0.022, 0.050, 0.032), (0.097, -0.120, 0.018), (0.35, 0, 0), 0.007, 3)
        else:
            pouch(p, hip, "gear", thigh.around(-0.215, -PI / 2), 0.036, 0.052, 0.022)
        calf = wrinkled([(FOOT + 0.16, 0.050, 0.052, 0.058), (-0.24, 0.068, 0.068, 0.078), (-0.15, 0.070, 0.070, 0.080), (-0.06, 0.062, 0.066, 0.066), (0.045, 0.062, 0.068, 0.062)],
                        folds([(-0.21, 0.05, 3, side), (-0.08, 0.04, 2, 1)], 0.0044))
        body(p, shin, "gear", calf, 30, 28)
        plate(p, shin, "plate", calf.around(-0.005, 0.0), [(0.0, -0.070), (0.036, -0.030), (0.040, 0.030), (0.022, 0.052), (-0.022, 0.052), (-0.040, 0.030), (-0.036, -0.030)], 0.018, 0.008, 0.14)
        stripe(p, shin, "team", calf.around(-0.005, 0.0), [(-0.022, 0.020), (0.0, 0.012), (0.022, 0.020)], [0.004] * 3, 0.0195, 0.014, 6)
        boot(p, shin, FOOT, 0.215, side=side)
        tall = Skin([(FOOT + 0.10, 0.044, 0.060, 0.066), (FOOT + 0.215, 0.055, 0.062, 0.070)])
        plate(p, shin, "plate", tall.around(FOOT + 0.165, side * 1.5), [(-0.022, -0.030), (0.020, -0.034), (0.026, 0.020), (-0.020, 0.024)], 0.008, 0.003)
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
    front = torso.around(1.20, 0.0)
    for side in SIDES:
        stripe(p, "Body", "light", front, [(0.052, -0.250), (0.044, -0.160), (0.062, -0.060), (0.084, 0.010)], [0.0022] * 4, 0.0025, -0.002, 16, side)
        plate(p, "Body", "dark", front, [(0.004, -0.110), (0.034, -0.104), (0.044, -0.050), (0.030, 0.000), (0.004, -0.006)], 0.005, 0.002, 0.14, side)
        stripe(p, "Body", "dark", front, [(0.004, 0.030), (0.060, 0.010), (0.120, 0.040)], [0.0050, 0.0060, 0.0050], 0.004, -0.002, 12, side)
    # High shorts with a wide belt, and a second one that hangs lower.
    seat = wrinkled([(0.800, 0.158, 0.104, 0.118, 0.95), (0.84, 0.160, 0.107, 0.121), (0.90, 0.152, 0.106, 0.114), (0.975, 0.128, 0.094, 0.096)], folds([(0.84, 0.03, 3, 0)], 0.0016))
    body(p, "Body", "cloth", seat, 14, 44, 0.006)
    sheet(p, "Body", "dark", seat, 0.928, 0.964, lift=0.008, thick=0.012, rows=1, sides=48)
    buckle(p, "Body", seat.around(0.946, 0.0), 0.024, 0.020, 0.012)
    for a in (-0.75, 0.75, 1.6, -1.6, 2.5, -2.5):
        plate(p, "Body", "metal", seat.around(0.946, a), [(0.005 * math.sin(k * PI / 3), 0.005 * math.cos(k * PI / 3)) for k in range(6)], 0.0105, 0.001, 0)
    sheet(p, "Body", "gear", seat, 0.868, 0.892, lift=0.009, thick=0.012, rows=1, sides=48, tilt=lambda a: 0.026 * math.sin(a - 0.5))
    pouch(p, "Body", "gear", seat.around(0.855, 1.30), 0.034, 0.040, 0.038)
    pouch(p, "Body", "gear", seat.around(0.905, -1.75), 0.026, 0.030, 0.032)

    # A cropped jacket with a wide collar. Its hem is gathered.
    coat = wrinkled([(1.120, 0.158, 0.124, 0.116), (1.150, 0.174, 0.140, 0.130), (1.220, 0.182, 0.148, 0.136), (1.320, 0.186, 0.142, 0.134), (1.390, 0.178, 0.118, 0.122), (1.435, 0.134, 0.096, 0.106)],
                    folds([(1.170, 0.05, 5, 0.5), (1.27, 0.05, 2, 2.0)], 0.0038))
    sheet(p, "Body", "cloth", coat, 1.125, 1.43, 0.80, 2 * PI - 0.80, 0.002, 0.008, 18, 60, soft=0.002)
    hem = Skin([(1.085, 0.152, 0.116, 0.110), (1.135, 0.160, 0.126, 0.118)])
    sheet(p, "Body", "dark", hem, 1.088, 1.134, 0.80, 2 * PI - 0.80, 0.004, 0.010, 3, 52)
    sheet(p, "Body", "light", hem, 1.108, 1.113, 0.86, 2 * PI - 0.86, 0.0060, 0.004, 1, 52)
    for side in SIDES:
        sheet(p, "Body", "dark", coat, 1.13, 1.40, min(side * 0.80, side * 0.90), max(side * 0.80, side * 0.90), 0.005, 0.008, 10, 3)
    ruff = Skin([(1.385, 0.150, 0.108, 0.112), (1.420, 0.146, 0.110, 0.118), (1.470, 0.128, 0.112, 0.118), (1.505, 0.132, 0.118, 0.124)])
    sheet(p, "Body", "dark", ruff, 1.392, 1.500, 0.78, 2 * PI - 0.78, 0.004, 0.012, 8, 48, lambda a: -0.030 * max(math.cos(a), 0.0) ** 2, 0.003)
    sheet(p, "Body", "team", ruff, 1.476, 1.488, 0.86, 2 * PI - 0.86, 0.0060, 0.004, 1, 48, lambda a: -0.030 * max(math.cos(a), 0.0) ** 2)
    spine = coat.around(1.27, PI)
    plate(p, "Body", "plate", spine, [(-0.040, -0.075), (0.040, -0.075), (0.064, 0.010), (0.044, 0.070), (-0.044, 0.070), (-0.064, 0.010)], 0.022, 0.007)
    for side in SIDES:
        stripe(p, "Body", "light", spine, [(0.010, -0.040), (0.026, 0.000), (0.010, 0.040)], [0.0030] * 3, 0.0245, 0.018, 8, side)

    skull = face(p)
    hair = scalp()
    turn = lambda a: abs(math.atan2(math.sin(a), math.cos(a)))
    cap_of_hair(p, hair, lambda a: 0.055 if turn(a) < 0.85 else -0.070 if turn(a) > 1.4 else 0.055 - 0.125 * (turn(a) - 0.85) / 0.55)
    crown = vec(-0.014, 0.129, -0.016)
    # The fringe parts to one side, with one pale streak in it.
    for a, tip, width, bend, color in [(-0.92, -0.026, 0.021, -0.06, "hair"), (-0.60, 0.004, 0.022, -0.08, "hair_light"), (-0.30, 0.014, 0.020, -0.06, "hair"), (-0.04, 0.008, 0.018, 0.08, "streak"), (0.24, 0.010, 0.022, 0.10, "hair"), (0.56, 0.004, 0.023, 0.10, "hair_light"), (0.90, -0.030, 0.021, 0.06, "hair")]:
        lock(p, color, hair, [crown, (a * 0.8, 0.100, 0.006), (a, 0.060, 0.012), (a + bend * 0.5, (0.060 + tip) / 2, 0.014), (a + bend, tip, 0.009)], [0.008, width * 0.9, width, width * 0.80, 0.0010])
    # The bob: full at the ears, turned in at the jaw, longer in front.
    for side in SIDES:
        for a, tip, width, color, inward in [(1.16, -0.128, 0.023, "hair", 0.004), (1.48, -0.112, 0.029, "hair_dark", 0.004), (1.86, -0.104, 0.032, "hair", 0.002), (2.28, -0.098, 0.033, "hair_dark", 0.000), (2.70, -0.092, 0.033, "hair", 0.000)]:
            end = hair.at(-0.060, side * (a - 0.10), inward)
            end[1] = tip
            lock(p, color, hair, [crown, (side * a * 0.92, 0.088, 0.008), (side * a, 0.030, 0.015), (side * a, -0.030, 0.022), (side * (a - 0.02), -0.075, 0.022), end], [0.008, width * 0.95, width * 1.1, width * 1.12, width * 0.85, 0.0012], 0.44, steps=22)
        # Clips, and a small speaker over each ear.
    lock(p, "hair", hair, [crown, (PI, 0.088, 0.008), (PI, 0.030, 0.014), (PI, -0.030, 0.021), (PI, -0.066, 0.020), vec(0, -0.094, 0.082)], [0.008, 0.030, 0.034, 0.034, 0.028, 0.0012], 0.44, steps=22)
    clip = Skin([(-0.05, 0.125, 0.125, 0.125), (0.0, 0.127, 0.127, 0.127), (0.06, 0.122, 0.122, 0.122), (0.10, 0.098, 0.098, 0.098)])
    for k in range(2):
        plate(p, "Head", "team", clip.around(0.042 - k * 0.016, 1.00), [(-0.018, -0.0035), (0.018, 0.0015), (0.018, 0.0065), (-0.018, 0.0015)], 0.004, 0.001, 0.15, base=-0.010)
    for side in SIDES:
        ear = Skin([(-0.06, 0.128, 0.12, 0.12), (0.04, 0.130, 0.12, 0.12)]).around(-0.012, side * (PI / 2 - 0.02))
        plate(p, "Head", "gear", ear, [(0.022 * math.sin(k * PI / 5), 0.024 * math.cos(k * PI / 5)) for k in range(10)], 0.010, 0.004, 0.2, base=-0.030)
        plate(p, "Head", "light", ear, [(0.011 * math.sin(k * PI / 5), 0.012 * math.cos(k * PI / 5)) for k in range(10)], 0.0115, 0.001, 0.2)

    for side in SIDES:
        arm = Arm(side)
        out = arm.outside(0.3)
        if side > 0:
            # A wide sleeve, gathered into a cuff.
            sleeve = wrinkled([(-0.25, 0.044, 0.044, 0.044), (0.0, 0.060, 0.060, 0.060), (0.4, 0.063, 0.063, 0.063), (0.9, 0.064, 0.068, 0.064), (1.25, 0.072, 0.076, 0.072), (1.52, 0.074, 0.076, 0.074), (1.66, 0.048, 0.048, 0.048)],
                              folds([(0.70, 0.17, 2, 0), (1.12, 0.15, 2, 1), (1.54, 0.10, 5, 0)], 0.0042), arm.center, arm.axes)
            body(p, "Arms", "cloth", sleeve, 46, 30)
            cuff = arm.skin([(1.60, 0.046, 0.046, 0.046), (1.80, 0.044, 0.044, 0.044), (1.90, 0.038, 0.038, 0.038), (2.02, 0.029, 0.029, 0.029)])
            body(p, "Arms", "dark", cuff, 10, 24, 0.004)
            sheet(p, "Arms", "light", cuff, 1.72, 1.745, lift=0.0030, thick=0.005, rows=1, sides=28)
        else:
            # The other arm is a machine: plates around a thin core.
            sleeve = wrinkled([(-0.25, 0.044, 0.044, 0.044), (0.0, 0.060, 0.060, 0.060), (0.35, 0.066, 0.066, 0.066), (0.52, 0.064, 0.064, 0.064)], folds([(0.35, 0.14, 3, 0)], 0.0036), arm.center, arm.axes)
            body(p, "Arms", "cloth", sleeve, 16, 28)
            sheet(p, "Arms", "dark", sleeve, 0.44, 0.53, lift=0.004, thick=0.010, rows=2, sides=30)
            core = arm.skin([(0.30, 0.034, 0.034, 0.034), (0.85, 0.029, 0.029, 0.029), (1.0, 0.034, 0.034, 0.034), (1.15, 0.030, 0.030, 0.030), (1.95, 0.024, 0.024, 0.024)])
            body(p, "Arms", "metal", core, 26, 20, 0.004)
            upper = arm.skin([(0.54, 0.046, 0.046, 0.046), (0.66, 0.051, 0.051, 0.051), (0.88, 0.043, 0.043, 0.043)])
            lower = arm.skin([(1.18, 0.042, 0.042, 0.042), (1.34, 0.052, 0.052, 0.052), (1.60, 0.048, 0.048, 0.048), (1.86, 0.036, 0.036, 0.036)])
            sheet(p, "Arms", "light", core, 1.30, 1.66, lift=0.006, thick=0.006, rows=2, sides=20)
            for half in (0.0, PI):
                sheet(p, "Arms", "plate", upper, 0.56, 0.86, out + half - 1.36, out + half + 1.36, 0.0, 0.009, 6, 18)
                sheet(p, "Arms", "plate", lower, 1.20, 1.50, out + half - 1.36, out + half + 1.36, 0.0, 0.009, 6, 18, lambda a, o=out + half: 0.05 * (abs(a - o) / 1.36) ** 2)
                sheet(p, "Arms", "cloth", lower, 1.54, 1.84, out + half - 1.36, out + half + 1.36, 0.0, 0.009, 6, 18, lambda a, o=out + half: 0.05 * (abs(a - o) / 1.36) ** 2)
            middle, axis = arm.center(1.0), arm.normal
            for radius, half, color in ((0.037, 0.030, "dark"), (0.026, 0.037, "metal"), (0.012, 0.040, "light")):
                strand(p, "Arms", color, [middle - axis * half, middle, middle + axis * half], [radius] * 3, unit(np.cross(axis, vec(0, 1, 0.2))), 1.0, 4, 20, 0)
        # Shoulder pads in the team's color.
        sheet(p, "Arms", "team", sleeve, -0.18, 0.20, out - 0.95, out + 0.95, 0.009, 0.010, 7, 20, lambda a, o=out: -0.08 * (abs(a - o) / 0.95) ** 2)
    hands(p, "dark", "plate")

    for name, side in (("L", -1.0), ("R", 1.0)):
        hip, shin = "Hip" + name, "Shin" + name
        thigh = Skin([(-0.450, 0.050, 0.056, 0.052), (-0.36, 0.058, 0.066, 0.061), (-0.24, 0.071, 0.081, 0.077), (-0.10, 0.083, 0.092, 0.097), (0.05, 0.088, 0.094, 0.108)])
        body(p, hip, "dark", thigh, 24, 28)
        leg = wrinkled([(-0.155, 0.088, 0.097, 0.099), (-0.05, 0.091, 0.100, 0.107), (0.05, 0.088, 0.096, 0.108)], folds([(-0.09, 0.03, 4, side)], 0.0022))
        body(p, hip, "cloth", leg, 10, 32, 0.004)
        sheet(p, hip, "dark", leg, -0.155, -0.137, lift=0.003, thick=0.007, rows=1, sides=36)
        # Armor around the outside of the thigh, held by two straps.
        for h in (-0.200, -0.300):
            sheet(p, hip, "gear", thigh, h, h + 0.018, lift=0.005, thick=0.008, rows=1, sides=32)
        buckle(p, hip, thigh.around(-0.191, side * -0.25), 0.012, 0.013, 0.008)
        plate(p, hip, "plate", thigh.around(-0.250, side * 0.95), [(-0.034, -0.084), (0.030, -0.074), (0.054, 0.040), (0.030, 0.078), (-0.040, 0.066), (-0.050, 0.020)], 0.014, 0.005, 0.14, side)
        stripe(p, hip, "light", thigh.around(-0.250, side * 0.95), [(-0.030, 0.040), (0.0, 0.046), (0.030, 0.050)], [0.0028] * 3, 0.0155, 0.010, 6, side)
        if side < 0:
            pouch(p, hip, "gear", thigh.around(-0.235, side * 2.25), 0.028, 0.044, 0.030)
        calf = Skin([(FOOT + 0.09, 0.036, 0.040, 0.044), (-0.30, 0.040, 0.044, 0.050), (-0.22, 0.049, 0.049, 0.065), (-0.14, 0.054, 0.052, 0.073), (-0.06, 0.049, 0.053, 0.058), (0.045, 0.050, 0.056, 0.051)])
        body(p, shin, "dark", calf, 24, 28)
        plate(p, shin, "plate", calf.around(-0.002, 0.0), [(0.0, -0.060), (0.028, -0.036), (0.040, 0.010), (0.024, 0.046), (-0.024, 0.046), (-0.040, 0.010), (-0.028, -0.036)], 0.016, 0.007, 0.16)
        stripe(p, shin, "team", calf.around(-0.002, 0.0), [(-0.020, 0.018), (0.0, 0.010), (0.020, 0.018)], [0.0036] * 3, 0.0175, 0.012, 6)
        # Shin guards in three plates that overlap.
        for k in range(3):
            sheet(p, shin, "plate", calf, -0.150 - k * 0.052, -0.090 - k * 0.052, -1.25, 1.25, 0.012 - k * 0.002, 0.009, 4, 22, lambda a: 0.020 * (abs(a) / 1.25) ** 2)
        boot(p, shin, FOOT, 0.165, side=side)
    return p


if __name__ == "__main__":
    folder = sys.argv[sys.argv.index("--") + 1]
    chosen = sys.argv[sys.argv.index("--") + 2:]
    for make in (warden, specter, vesper):
        if not chosen or make.__name__ in chosen:
            make().write(folder)
