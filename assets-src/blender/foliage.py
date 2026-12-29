"""The garden's trees and bushes: a maple in autumn, a pine clipped into clouds, bamboo, clipped shrubs,
ferns, sedge and iris, and the leaves that have fallen (`garden.py` stands them in their places).

A tree's trunk and limbs are one skin, made by Sculta (`assets-src/sculta/{maple,pine}.sculta`); its boughs and
twigs are tubes laid here along them; and its leaves are cards, each with a spray from a sheet of them
(`leaves.py`), bent, so that none is ever a line.

Three things about a card are not the card's own, but the crown's it belongs to:

- its normals, which look outwards from the crown, so the light falls across a tree as on one round
  thing and not on each card for itself;
- its color (`Tint`), darker the deeper it is in the crown, where less of the sky reaches it;
- how the wind moves it (the second set of texture coordinates, `Sway`): u how much it flutters, none
  where its stalk holds it, and v how far the bough under it swings, in metres. The wood of a tree has
  the same v at the same place, so that a leaf stays on its twig."""

import math
import os
import re

import bpy
from mathutils import Matrix, Vector, noise

import meshkit

CELLS = {"maple": 2, "bamboo": 2, "pine": 2, "shrub": 4}
# The cells of a sheet, as `leaves.SHEETS` lists them.
CRIMSON, SCARLET, AMBER, FALLEN = range(4)
TUFT, SHOOT, SHOOTS, PAIR = range(4)
AZALEA, FLAME, CAMELLIA, FERNS, SEDGE, IRIS = (0, 1, 2, 3), (4, 5, 6), (7, 8, 9), (10, 11), (12, 13), (14, 15)
UP = Vector((0, 0, 1))


def mix(a, b, t):
    return a + (b - a) * t


def ramp(low, high, x):
    t = min(1.0, max(0.0, (x - low) / (high - low)))
    return t * t * (3.0 - 2.0 * t)


class Growth(meshkit.Shape):
    """A `Shape` whose vertices have a normal, a color and a share in the wind each."""

    def __init__(self):
        super().__init__()
        self.normals, self.tints, self.sways = [], [], []

    def put(self, verts, faces, uvs, normals, tints, sways):
        self.add(verts, faces, uvs)
        self.normals += normals
        self.tints += tints
        self.sways += sways

    def card(self, sheet, cell, foot, up, face, size, out=None, turned=0.65, tint=(1, 1, 1), droop=0.12, fold=0.10, flutter=1.0, swing=lambda p: 0.0):
        """A spray that grows from `foot` along `up`, its face to `face`: bent down along its length by
        `droop` and hollow across it by `fold`, both as shares of its size. Its normals are turned from its
        own towards `out` by `turned`."""
        up = Vector(up).normalized()
        right = up.cross(Vector(face)).normalized()
        face = right.cross(up).normalized()
        n = CELLS[sheet]
        u0, v0 = (cell % n) / n, (n - 1 - cell // n) / n
        verts, uvs, normals, sways = [], [], [], []
        for t in (0.0, 0.5, 1.0):
            for s in (-0.5, 0.0, 0.5):
                p = Vector(foot) + up * (size * t) + right * (size * s) + face * (size * ((abs(s) * 2 - 0.5) * fold - droop * t * t))
                own = (face + up * (2 * droop * t) - right * (s * 4 * fold)).normalized()
                normals.append(tuple(own.lerp(out, turned).normalized() if out else own))
                verts.append(tuple(p))
                uvs.append((u0 + (s + 0.5) / n, v0 + t / n))
                sways.append((flutter * t, swing(p)))
        faces = [(0, 1, 4, 3), (1, 2, 5, 4), (3, 4, 7, 6), (4, 5, 8, 7)]
        self.put(verts, faces, [[uvs[i] for i in f] for f in faces], normals, [tuple(tint)] * 9, sways)

    def boss(self, sheet, cell, at, out, spin, size, tint=(1, 1, 1), dome=0.18, flutter=0.6, about=None):
        """A spray that lies round its middle, on the surface of a crown: raised there by `dome`."""
        out = Vector(out).normalized()
        right = out.orthogonal().normalized()
        right.rotate(Matrix.Rotation(spin, 3, out))
        up = out.cross(right)
        n = CELLS[sheet]
        u0, v0 = (cell % n) / n, (n - 1 - cell // n) / n
        verts, uvs, normals, sways = [], [], [], []
        for x, y in ((0, 0), (-1, -1), (1, -1), (1, 1), (-1, 1)):
            middle = x == 0
            p = Vector(at) + (right * x + up * y) * (size / 2) + out * (size * (dome if middle else -dome * 0.4))
            verts.append(tuple(p))
            normals.append(tuple((out + (right * x + up * y) * 0.28).normalized()))
            uvs.append((u0 + (x + 1) / 2 / n, v0 + (y + 1) / 2 / n))
            sways.append((flutter * (0.3 if middle else 1.0), 0.0))
        faces = [(0, 1, 2), (0, 2, 3), (0, 3, 4), (0, 4, 1)]
        self.put(verts, faces, [[uvs[i] for i in f] for f in faces], normals, [tuple(tint)] * 5, sways)

    def tube(self, points, radii, sides, swing=lambda p: 0.0, tint=(1, 1, 1), v_scale=0.7, u_repeats=0.5):
        verts, faces, uvs = meshkit.tube(points, radii, sides, v_scale=v_scale, u_repeats=u_repeats, cap_end=False)
        normals = []
        for i, p in enumerate(points):
            normals += [tuple((Vector(verts[i * sides + s]) - Vector(p)).normalized()) for s in range(sides)]
        self.put(verts, faces, uvs, normals, [tuple(tint)] * len(verts), [(0.0, swing(Vector(v))) for v in verts])

    def mesh(self, name, material):
        """The mesh of it, kept out of the scene."""
        obj = self.build(name, material, sharp=None)
        mesh = obj.data
        bpy.data.objects.remove(obj)
        dress(mesh, self.tints, self.sways)
        mesh.normals_split_custom_set_from_vertices(self.normals)
        return mesh


def dress(mesh, tints, sways):
    """Gives a mesh its vertices' colors and their share in the wind."""
    colors = mesh.color_attributes.new("Tint", "FLOAT_COLOR", "POINT")
    colors.data.foreach_set("color", [c for t in tints for c in (*t, 1.0)])
    mesh.color_attributes.active_color = colors
    layer = mesh.uv_layers.new(name="Sway")
    for loop in mesh.loops:
        layer.data[loop.index].uv = sways[loop.vertex_index]
    mesh.uv_layers.active_index = 0


def stand(mesh, name, at, yaw=0.0, scale=1.0, tilt=(0.0, 0.0)):
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    meshkit.place(obj, at, yaw, scale)
    obj.rotation_euler = (tilt[0], tilt[1], yaw)
    return obj


# --- Wood --------------------------------------------------------------------------------------

LIMB = re.compile(r"^_(\w+) = limb\(\[(.+?)\], \([^()]*\), ([\d.]+), ([\d.]+)\)", re.M)


def limbs(name):
    """The lines a tree's limbs run along, read from its Sculta file: for each, its points in metres and
    its radius at each of them."""
    with open(os.path.join(meshkit.SHAPES, f"{name}.sculta"), encoding="utf-8") as f:
        text = f.read()
    out = {}
    for limb, path, a, b in LIMB.findall(text):
        points = [Vector([float(c) / 100 for c in p.split(",")]) for p in re.findall(r"\(([^()]*)\)", path)]
        line = [Vector(p) for p in meshkit.spline(points, 8)]
        a, b = float(a) / 100, float(b) / 100
        out[limb] = (line, [mix(a, b, i / (len(line) - 1)) for i in range(len(line))])
    if not out:
        raise SystemExit(f"{name}.sculta: no limb was found in it")
    return out


def skin(name, lines, material, tint, swing):
    """A tree's trunk and limbs as Sculta made them, mapped as bark: round the limb each face is nearest to,
    and along it."""
    mesh = next(iter(meshkit.sculpt(name).values()))
    mesh.name = f"{name} wood"
    mesh.shade_smooth()
    axes = []
    for points, radii in lines.values():
        along, side = 0.0, (points[1] - points[0]).orthogonal().normalized()
        turns = max(1, round(2 * math.pi * radii[0] / 0.55))
        for i in range(len(points) - 1):
            step = points[i + 1] - points[i]
            t = step.normalized()
            side = (side - t * side.dot(t)).normalized()
            axes.append((points[i], t, step.length, along, side, t.cross(side), radii[i], turns))
            along += step.length

    def nearest(p):
        def off(axis):
            t = min(axis[2], max(0.0, (p - axis[0]).dot(axis[1])))
            return (p - axis[0] - axis[1] * t).length - axis[6]

        return min(axes, key=off)

    while mesh.uv_layers:
        mesh.uv_layers.remove(mesh.uv_layers[0])
    while mesh.color_attributes:
        mesh.color_attributes.remove(mesh.color_attributes[0])
    layer = mesh.uv_layers.new(name="UVMap")
    for poly in mesh.polygons:
        start, t, _, along, side, over, _, turns = nearest(poly.center)
        middle = None
        for loop in poly.loop_indices:
            d = mesh.vertices[mesh.loops[loop].vertex_index].co - start
            a = math.atan2(d.dot(over), d.dot(side)) / (2 * math.pi)
            # All of a face on one side of where the bark's picture meets itself.
            middle = a if middle is None else middle
            a += round(middle - a)
            layer.data[loop].uv = (a * turns, (along + d.dot(t)) / 0.7)
    mesh.materials.clear()
    mesh.materials.append(meshkit.slot(material))
    dress(mesh, [tint(v.co, v.normal) for v in mesh.vertices], [(0.0, swing(v.co)) for v in mesh.vertices])
    return mesh


def mossy(p, n):
    """Bark: moss at its foot and on what looks up, and darker under the crown."""
    green = ramp(0.55, 0.0, p.z + 0.25 * noise.noise(p * 5.0)) * ramp(-0.3, 0.5, n.z + 0.4 * noise.noise(p * 9.0))
    shade = mix(0.72, 1.0, ramp(-0.8, 0.6, n.z)) * mix(1.0, 0.85, ramp(1.2, 2.6, p.z))
    return tuple(mix(a, b, green) * shade for a, b in zip((1.0, 1.0, 1.0), (0.62, 0.92, 0.36)))


# --- The maple ---------------------------------------------------------------------------------


def maple(at):
    """A maple: from every limb boughs leave to both sides, spread flat, and each carries a tier of leaves, one
    over another with air between them."""
    rng = meshkit.rng(5)
    lines = limbs("maple")
    middle, half = Vector((-0.02, -0.04, 1.95)), Vector((3.5, 3.6, 1.75))

    def swing(p):
        out = math.hypot(p.x, p.y)
        return 0.030 * ramp(0.3, 3.6, out + max(0.0, p.z - 2.4))

    wood, leaves = Growth(), Growth()
    places = []

    def bough(start, direction, length, radius, depth):
        points, radii = [Vector(start)], [radius]
        d = Vector(direction).normalized()
        steps = 4 if depth else 5
        for i in range(steps):
            d = (d + Vector((rng.uniform(-0.17, 0.17), rng.uniform(-0.17, 0.17), rng.uniform(-0.07, 0.07)))).normalized()
            d.z = mix(d.z, 0.02 - 0.10 * i / steps, 0.35)
            points.append(points[-1] + d.normalized() * (length / steps))
            radii.append(mix(radius, radius * 0.35, (i + 1) / steps))
        wood.tube(points, radii, 5 if depth == 0 else 3, swing, tint=(0.62, 0.55, 0.52))
        for i in range(1, steps + 1):
            along = (points[i] - points[i - 1]).normalized()
            places.append((points[i], along, depth, i == steps))
        if depth < 1:
            for i in range(1, steps):
                for side in (-1, 1):
                    if rng.random() < 0.80:
                        along = (points[i + 1] - points[i]).normalized()
                        turn = Matrix.Rotation(side * rng.uniform(0.60, 1.0), 3, "Z") @ along
                        bough(points[i], turn, length * rng.uniform(0.34, 0.50), radii[i] * 0.62, depth + 1)

    for name, (points, radii) in lines.items():
        if name == "trunk":
            continue
        last = len(points) - 1
        count = 7 if name == "top" else 6
        for k in range(count):
            t = mix(0.42 if name == "top" else 0.40, 0.96, k / (count - 1))
            i = min(last - 1, int(t * last))
            along = (points[i + 1] - points[i]).normalized()
            if name == "top":
                a = k * 2.4 + rng.uniform(-0.3, 0.3)
                d = Vector((math.cos(a), math.sin(a), 0.22))
            else:
                d = Matrix.Rotation((-1) ** k * rng.uniform(0.62, 1.05), 3, "Z") @ Vector((along.x, along.y, 0.16)).normalized()
            bough(points[i], d, rng.uniform(0.95, 1.30) * mix(1.0, 0.72, t), max(0.009, radii[i] * 0.52), 0)
        bough(points[-1], points[-1] - points[-2], rng.uniform(0.6, 0.8), radii[-1], 0)

    for p, along, depth, end in places:
        for k in range(2 if end else 1 + (rng.random() < 0.30)):
            size = rng.uniform(0.42, 0.58)
            up = Vector((along.x, along.y, 0.0)).normalized()
            up = Matrix.Rotation(rng.uniform(-0.95, 0.95) * (0.4 if end and k == 0 else 1.0 + 0.5 * k), 3, "Z") @ up
            up.z = rng.uniform(-0.42, 0.16)
            # A tier lies flat, near enough; a few of its sprays hang from its edge.
            hangs = rng.random() < 0.24
            if hangs:
                up.z = rng.uniform(-1.3, -0.7)
            foot = p + Vector((0, 0, rng.uniform(-0.03, 0.09))) - up * size * 0.06
            centre = foot + up.normalized() * size * 0.55
            rel = Vector([(c - m) / h for c, m, h in zip(centre, middle, half)])
            # Leaves turn to the light: at the top of the crown upwards, round its sides outwards.
            side = Vector((rel.x, rel.y, 0.0))
            side = side.normalized() * ramp(0.35, 1.0, side.length) if side.length > 0.01 else side
            face = (UP * (0.35 if hangs else 0.75) + side * 0.95 + Vector((rng.uniform(-0.5, 0.5), rng.uniform(-0.5, 0.5), 0))).normalized()
            if hangs:
                up = (up - face * up.dot(face) * 0.7).normalized()
            out = Vector((rel.x / half.x, rel.y / half.y, rel.z / half.z + 0.16)).normalized()
            # Less of the sky reaches a leaf the deeper it is and the more there is over it.
            deep = ramp(0.30, 0.95, rel.length) * mix(0.72, 1.0, ramp(-0.7, 0.5, rel.z))
            shade = mix(0.46, 1.06, deep) * rng.uniform(0.92, 1.08)
            ripe = rel.x * 0.35 + rel.z * 0.55 + rng.uniform(-0.55, 0.55)
            cell = AMBER if ripe > 0.62 else SCARLET if ripe > 0.05 else CRIMSON
            leaves.card("maple", cell, foot, up, face, size, out, 0.70, (shade,) * 3, droop=rng.uniform(0.06, 0.20), fold=rng.uniform(0.04, 0.14), swing=swing)

    at = (at[0], at[1], at[2])
    return [
        stand(skin("maple", lines, "maple_bark", mossy, swing), "Maple", at),
        stand(wood.mesh("Maple boughs", "maple_bark"), "Maple boughs", at),
        stand(leaves.mesh("Maple leaves", "maple_leaves"), "Maple leaves", at),
    ]


# --- The pine ----------------------------------------------------------------------------------


def cloud(core, needles, rng, at, rx, ry, rz, swing=0.0):
    """One of a trained pine's clouds: a flat dome of shoots, close over a dark middle, open beneath."""
    at = Vector(at)
    rows, around = 3, 11
    verts = [tuple(at + Vector((0, 0, rz * 0.76)))]
    for r in range(1, rows + 1):
        a0 = math.pi / 2 * r / rows
        for i in range(around):
            a = 2 * math.pi * i / around
            wide = math.sin(a0) * 0.66 * (1 + 0.10 * math.sin(3 * a + at.x * 9))
            verts.append(tuple(at + Vector((rx * wide * math.cos(a), ry * wide * math.sin(a), rz * 0.70 * math.cos(a0) + 0.012 * (r - 1)))))
    verts.append(tuple(at + Vector((0, 0, 0.055))))
    foot = len(verts) - 1
    faces = [(0, 1 + i, 1 + (i + 1) % around) for i in range(around)]
    for r in range(rows - 1):
        for i in range(around):
            j = (i + 1) % around
            a = 1 + r * around
            faces.append((a + i, a + around + i, a + around + j, a + j))
    faces += [(foot, 1 + (rows - 1) * around + (i + 1) % around, 1 + (rows - 1) * around + i) for i in range(around)]
    normals = [tuple(Vector(((v[0] - at.x) / rx, (v[1] - at.y) / ry, (v[2] - at.z) / rz + 0.05)).normalized()) for v in verts]
    normals[foot] = (0, 0, -1)
    core.put(verts, faces, [[(verts[k][0], verts[k][1]) for k in f] for f in faces], normals, [(1, 1, 1)] * len(verts), [(0.0, swing)] * len(verts))

    count = int(30 + 95 * rx * ry * 4)
    # What hangs beneath, seen from below: shoots lying flat, in the shade.
    for i in range(int(5 + 40 * rx * ry * 2)):
        a = i * 2.39996
        r = 0.80 * math.sqrt((i + 0.5) / int(5 + 40 * rx * ry * 2))
        way = Vector((math.cos(a), math.sin(a), rng.uniform(-0.30, 0.0)))
        foot = at + Vector((rx * r * math.cos(a), ry * r * math.sin(a), rng.uniform(-0.01, 0.035))) - way * 0.06
        needles.card("pine", rng.choice((SHOOTS, PAIR)), foot, way, Vector((rng.uniform(-0.4, 0.4), rng.uniform(-0.4, 0.4), -1)), rng.uniform(0.16, 0.22), (way - UP * 0.5).normalized(), 0.8, (0.50, 0.50, 0.46), droop=0.05, flutter=0.35, swing=lambda _: swing)
    for i in range(count):
        # Even over the dome, and thinner towards its foot.
        z = 1.0 - (i + 0.5) / count * 1.12
        a = i * 2.39996 + rng.uniform(-0.25, 0.25)
        r = math.sqrt(max(0.0, 1 - z * z))
        n = Vector((r * math.cos(a) / rx, r * math.sin(a) / ry, z / rz)).normalized()
        p = at + Vector((rx * r * math.cos(a), ry * r * math.sin(a), rz * max(z, -0.02))) * rng.uniform(0.84, 0.97)
        size = rng.uniform(0.155, 0.215)
        light = mix(0.48, 1.18, ramp(-0.1, 0.85, z)) * rng.uniform(0.85, 1.12)
        tint = (light * rng.uniform(0.95, 1.12), light, light * 0.95)
        leaning = (n + Vector((rng.uniform(-0.35, 0.35), rng.uniform(-0.35, 0.35), 0.35))).normalized()
        if z > 0.30 or i % 3 == 0:
            needles.boss("pine", TUFT, p, leaning, rng.uniform(0, 6.28), size, tint, dome=-0.16, flutter=0.35)
        if z <= 0.55:
            # Round the edge shoots stand out, turning up.
            up = (Vector((n.x, n.y, 0)).normalized() + UP * rng.uniform(0.25, 0.75)).normalized()
            face = up.cross(Vector((-n.y, n.x, 0)))
            face.rotate(Matrix.Rotation(rng.uniform(-0.8, 0.8), 3, up))
            needles.card("pine", rng.choice((SHOOT, SHOOTS, PAIR)), p - up * size * 0.45, up, face, size * 1.15, n, 0.8, tint, droop=-0.05, fold=0.10, flutter=0.35, swing=lambda _: swing)


# Where a cloud sits: the limb it is at the end of, or how far along one, and how large it is.
CLOUDS = [
    ("reach", 1.0, 0.44, 0.36, 0.17), ("reach", 0.62, 0.36, 0.30, 0.15), ("back", 1.0, 0.38, 0.36, 0.16), ("back", 0.55, 0.26, 0.25, 0.12),
    ("low", 1.0, 0.38, 0.32, 0.15), ("low", 0.60, 0.28, 0.24, 0.12), ("side", 1.0, 0.34, 0.29, 0.15), ("side", 0.55, 0.25, 0.24, 0.12),
    ("left", 1.0, 0.36, 0.31, 0.15), ("left", 0.55, 0.25, 0.23, 0.12), ("high", 1.0, 0.30, 0.27, 0.14), ("trunk", 1.0, 0.42, 0.40, 0.24),
]


def pine(at, yaw=0.0, scale=1.0):
    rng = meshkit.rng(61)
    lines = limbs("pine")
    core, needles, wood = Growth(), Growth(), Growth()

    def swing(p):
        return 0.012 * ramp(0.3, 2.0, math.hypot(p.x, p.y) + max(0.0, p.z - 1.4))

    for limb, along, rx, ry, rz in CLOUDS:
        points, radii = lines[limb]
        i = round(along * (len(points) - 1))
        p = points[i] + Vector((0, 0, 0.045))
        cloud(core, needles, rng, p, rx, ry, rz, swing(p))
        # The twigs that hold it, seen from beneath.
        for k in range(7):
            a = 2 * math.pi * k / 7 + rng.uniform(-0.3, 0.3)
            end = p + Vector((rx * 0.68 * math.cos(a), ry * 0.68 * math.sin(a), -0.035))
            start = points[max(0, i - 2)]
            wood.tube([start, start.lerp(end, 0.5) + Vector((0, 0, -0.02)), end], [radii[i] * 0.5, radii[i] * 0.36, 0.004], 4, swing, tint=(0.7, 0.62, 0.56))
    out = []
    for mesh, name in (
        (skin("pine", lines, "pine_bark", mossy, swing), "Pine"),
        (wood.mesh("Pine twigs", "pine_bark"), "Pine twigs"),
        (core.mesh("Pine clouds", "leaf_core"), "Pine clouds"),
        (needles.mesh("Pine needles", "pine_needles"), "Pine needles"),
    ):
        out.append(stand(mesh, name, at, yaw, scale))
    return out


# --- Bamboo ------------------------------------------------------------------------------------


def bamboo_canes(count=4):
    """Canes to stand many times over: jointed, bowing at the top under their leaves, which hang from
    thin side shoots at every joint above a man's height."""
    rng = meshkit.rng(29)
    out = []
    for k in range(count):
        height = 5.2 + 0.75 * k
        bend = Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), 0)).normalized() * rng.uniform(0.7, 1.25)

        def line(t, height=height, bend=bend):
            return Vector((0, 0, height * (t - 0.05 * t**4))) + bend * t**2.6

        def swing(p, height=height):
            return 0.16 * max(0.0, p.z / height) ** 2.2

        cane, leaves = Growth(), Growth()
        joints, z = [], 0.0
        while z < height * 0.97:
            joints.append(z / height)
            z += mix(0.24, 0.40, ramp(0.0, 1.6, z))
        points, radii, tints = [], [], []
        for i, t in enumerate(joints):
            r = 0.035 * (1.0 - 0.80 * t)
            # A joint: a pale ring under a dark line, a little proud of the cane.
            near = t * height < 2.9
            for dt, wide, shade in ((-0.0035, 1.0, 1.0), (0.0, 1.17, 0.50), (0.0035, 1.0, 1.42)) if near else ((0.0, 1.1, 0.7),):
                if t + dt >= 0:
                    points.append(line(t + dt))
                    radii.append(r * wide)
                    tints.append(shade)
        points.append(line(1.0))
        radii.append(0.004)
        tints.append(1.0)
        sides = 6 if k < 2 else 5
        cane.tube(points, radii, sides, swing, v_scale=0.96, u_repeats=1.0)
        yellow = rng.uniform(0.0, 0.5)
        cane.tints = [(t * mix(1.0, 1.35, yellow), t, t * 0.9) for t in tints for _ in range(sides)]
        for i, t in enumerate(joints):
            if t < 0.30:
                continue
            start = line(t)
            for side in range(2 if t > 0.42 else 1):
                a = i * 2.2 + side * math.pi * 0.8 + rng.uniform(-0.4, 0.4)
                out_way = Vector((math.cos(a), math.sin(a), 0))
                long = rng.uniform(0.42, 0.85) * mix(1.0, 0.55, t)
                tip = start + out_way * long * 0.86 + UP * long * rng.uniform(0.12, 0.42)
                bow = start.lerp(tip, 0.5)
                cane.tube([start, tip], [0.0055, 0.002], 3, swing, tint=(0.8, 0.95, 0.7))
                for at, big in ((bow, 0.9), (tip, 1.0), (start.lerp(bow, 0.6), 0.75))[: 3 if t > 0.5 else 2]:
                    size = rng.uniform(0.52, 0.78) * big
                    up = Matrix.Rotation(rng.uniform(-0.7, 0.7), 3, "Z") @ out_way
                    up.z = rng.uniform(-0.95, 0.10)
                    face = Matrix.Rotation(rng.uniform(-1.0, 1.0), 3, up.normalized()) @ UP
                    outward = (up.normalized() + UP * 0.75).normalized()
                    light = mix(0.62, 1.05, ramp(0.25, 0.95, t)) * rng.uniform(0.86, 1.12)
                    leaves.card("bamboo", rng.randrange(4), at, up, face, size, outward, 0.6, (light * rng.uniform(0.95, 1.2), light, light), droop=rng.uniform(0.12, 0.34), fold=0.06, flutter=1.0, swing=swing)
        out.append((cane.mesh(f"Cane {k}", "bamboo_cane"), leaves.mesh(f"Cane leaves {k}", "bamboo_leaves")))
    return out


# --- Bushes and what grows low -----------------------------------------------------------------


def bushes(kind, cells, count=3, cards=92, size=(0.40, 0.56), seed=37, height=0.66, greens=1.0):
    """Clipped shrubs of one kind, about a metre in radius: a dark middle and a close skin of leaves."""
    rng = meshkit.rng(seed)
    out = []
    for k in range(count):
        shift = Vector((k * 7.0 + seed, 0, 0))

        def surface(n):
            lump = 1.0 + 0.17 * noise.noise(n * 1.7 + shift) + 0.06 * noise.noise(n * 4.5 + shift)
            return Vector((n.x * lump, n.y * lump, n.z * height * lump))

        core, leaves = Growth(), Growth()
        rows, around = 4, 12
        verts = [tuple(surface(UP) * 0.86)]
        for r in range(1, rows + 1):
            tilt = r / rows * 1.72
            for i in range(around):
                a = 2 * math.pi * i / around
                verts.append(tuple(surface(Vector((math.sin(tilt) * math.cos(a), math.sin(tilt) * math.sin(a), math.cos(tilt)))) * 0.86))
        faces = [(0, 1 + i, 1 + (i + 1) % around) for i in range(around)]
        for r in range(rows - 1):
            for i in range(around):
                j, a = (i + 1) % around, 1 + r * around
                faces.append((a + i, a + around + i, a + around + j, a + j))
        core.put(verts, faces, [[(verts[v][0], verts[v][1]) for v in f] for f in faces], [tuple(Vector((v[0], v[1], v[2] / height + 0.1)).normalized()) for v in verts], [(greens,) * 3] * len(verts), [(0.0, 0.0)] * len(verts))
        for i in range(cards):
            z = 1.0 - (i + 0.5) / cards * 1.06
            a = i * 2.39996 + rng.uniform(-0.15, 0.15)
            r = math.sqrt(max(0.0, 1 - z * z))
            n = Vector((r * math.cos(a), r * math.sin(a), z))
            p = surface(n) * rng.uniform(0.90, 0.985)
            out_way = Vector((n.x, n.y, n.z / height + 0.12)).normalized()
            lean = (out_way + Vector((rng.uniform(-0.3, 0.3), rng.uniform(-0.3, 0.3), rng.uniform(-0.1, 0.3)))).normalized()
            light = mix(0.40, 1.10, ramp(-0.15, 0.80, z)) * rng.uniform(0.84, 1.14)
            leaves.boss("shrub", rng.choice(cells), p, lean, rng.uniform(0, 6.28), rng.uniform(*size), (light, light, light), dome=0.16, flutter=0.35)
        out.append((core.mesh(f"{kind} core {k}", "leaf_core"), leaves.mesh(f"{kind} {k}", "shrub_leaves")))
    return out


def tufts(kind, cells, count, blades, size, lean, seed):
    """What grows from one foot: a fern's fronds, a tuft of sedge, iris leaves."""
    rng = meshkit.rng(seed)
    out = []
    for k in range(count):
        leaves = Growth()
        for i in range(blades):
            a = 2 * math.pi * (i + rng.uniform(-0.25, 0.25)) / blades
            way = Vector((math.cos(a), math.sin(a), 0))
            up = (way * rng.uniform(*lean) + UP).normalized()
            long = rng.uniform(*size)
            face = up.cross(Vector((-way.y, way.x, 0))) * (1 if rng.random() < 0.5 or kind == "Fern" else -1)
            if face.z < 0:
                face = -face
            light = rng.uniform(0.80, 1.12)
            leaves.card("shrub", rng.choice(cells), way * 0.02 - UP * 0.02, up, face, long, (way * 0.4 + UP).normalized(), 0.7, (light,) * 3, droop=0.34 if kind == "Fern" else 0.10, fold=0.08, flutter=1.0 if kind != "Iris" else 0.5)
        out.append(leaves.mesh(f"{kind} {k}", "shrub_leaves"))
    return out


# --- Fallen leaves -----------------------------------------------------------------------------


def fallen(places, name="Fallen leaves"):
    """Maple leaves where they have come down: for each its place, how large it is, and how far it may be
    tipped."""
    rng = meshkit.rng(71)
    leaves = Growth()
    for (x, y, z), size, tip in places:
        a = rng.uniform(0, 2 * math.pi)
        up = Vector((math.cos(a), math.sin(a), rng.uniform(-tip, tip)))
        right = up.cross(Vector((rng.uniform(-tip, tip), rng.uniform(-tip, tip), 1))).normalized()
        i, j = rng.randrange(3), rng.randrange(3)
        n = CELLS["maple"]
        # The last cell of the sheet, a ninth of it to a leaf, inside the margin round them all.
        at = lambda s, t: ((FALLEN % n + 0.03 + 0.94 * (i + s) / 3) / n, (0.03 + 0.94 * (j + t) / 3) / n)
        lift = Vector((x, y, z + 0.004 + size * tip * 0.55))
        corners = [lift + (right * s + up.normalized() * t) * size / 2 for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        light = rng.uniform(0.75, 1.05)
        leaves.put([tuple(c) for c in corners], [(0, 1, 2, 3)], [[at(0, 0), at(1, 0), at(1, 1), at(0, 1)]], [(0, 0, 1)] * 4, [(light,) * 3] * 4, [(0.0, 0.0)] * 4)
    return stand(leaves.mesh(name, "maple_leaves"), name, (0, 0, 0))
