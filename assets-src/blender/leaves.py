"""The garden's leaves (`textures/garden/{maple,bamboo,pine,shrub}_albedo.png`): sprays of them, cut
out, for the cards its trees and bushes are made of (`foliage.py`).

Each picture is a sheet of square cells. In each a spray is modelled, leaf by leaf, every leaf folded
along its midrib and tipped its own way, and Cycles looks straight down on it with no light but each
leaf's own color, darker where others lie over it. So a card has depth of its own without any light in
it that would be wrong once the card is turned.

A cell's spray grows from the middle of its lower edge, but for those that lie round their middle
(`CENTRED`). What is cut away has the color of the leaves next to it, so that a smaller mip level does
not darken their edges. The same seed gives the same spray."""

import math
import os

import bpy
import numpy as np

import common
import meshkit
import previews

SCRATCH = os.path.join(common.REPO, "target", "garden")
# How much of a cell is left clear round its spray, so that no cell is seen in the next one's mip levels.
MARGIN = 0.03


class Spray:
    """What is modelled in one cell: x from -0.5 to 0.5, y from 0 at its foot to 1, z towards the eye."""

    def __init__(self, seed):
        self.rng = meshkit.rng(seed)
        self.verts, self.faces, self.colors = [], [], []

    def add(self, verts, faces, colors):
        base = len(self.verts)
        self.verts += verts
        self.faces += [tuple(base + i for i in f) for f in faces]
        self.colors += colors

    def placed(self, verts, at, turn, tip=(0.0, 0.0)):
        """Points of a leaf that grows along +y from the origin: tipped about its own two axes, turned (0
        is up the cell, positive to the right) and moved to where its stalk ends."""
        cx, sx, cy, sy = math.cos(tip[0]), math.sin(tip[0]), math.cos(tip[1]), math.sin(tip[1])
        ct, st = math.cos(turn), math.sin(turn)
        out = []
        for x, y, z in verts:
            y, z = y * cx - z * sx, y * sx + z * cx
            x, z = x * cy + z * sy, -x * sy + z * cy
            out.append((at[0] + x * ct + y * st, at[1] - x * st + y * ct, at[2] + z))
        return out

    def stalk(self, a, b, wide, color, narrow=None):
        """A stem from one point to another, as a flat strip with a lit middle."""
        narrow = wide if narrow is None else narrow
        dx, dy = b[0] - a[0], b[1] - a[1]
        length = max(math.hypot(dx, dy), 1e-6)
        nx, ny = -dy / length, dx / length
        verts, colors = [], []
        for p, w in ((a, wide), (b, narrow)):
            for side, lift in ((-1, 0.0), (0, 0.4), (1, 0.0)):
                verts.append((p[0] + nx * w / 2 * side, p[1] + ny * w / 2 * side, p[2] + lift * w))
                colors.append(tuple(c * (1.25 if side == 0 else 0.75) for c in color))
        self.add(verts, [(0, 1, 4, 3), (1, 2, 5, 4)], colors)

    def blade(self, at, turn, length, wide, color, tip=(0.0, 0.0), bend=0.0, fold=0.35, shape=None, rib=1.35, droop=0.0):
        """A leaf with one midrib: `shape` is its half width along its length, as shares."""
        shape = shape or ((0.0, 0.05), (0.15, 0.62), (0.38, 1.0), (0.65, 0.78), (0.85, 0.38), (1.0, 0.0))
        verts, colors = [], []
        for t, w in shape:
            half = wide / 2 * w
            x = bend * length * t * t
            y = length * t
            z = -droop * length * t * t
            shade = 0.86 + 0.24 * t
            for side in (-1, 0, 1):
                verts.append((x + side * half, y, z + (fold * half if side else 0.0)))
                k = shade * (rib if side == 0 else 1.0)
                colors.append(tuple(c * k for c in color))
        faces = []
        for i in range(len(shape) - 1):
            a = i * 3
            faces += [(a, a + 1, a + 4, a + 3), (a + 1, a + 2, a + 5, a + 4)]
        self.add(self.placed(verts, at, turn, tip), faces, colors)

    def maple_leaf(self, at, turn, size, color, tip):
        """Seven narrow lobes, the middle one longest, each folded along its rib and hanging at its point."""
        rng = self.rng
        lobes = [(-124, 0.40), (-80, 0.68), (-39, 0.92), (0, 1.0), (39, 0.92), (80, 0.68), (124, 0.40)]
        warm = tuple(min(1.0, c * k) for c, k in zip(color, (1.25, 2.1, 1.3)))
        verts, faces, colors = [(0.0, 0.0, 0.0)], [], [warm]
        for i, (angle, long) in enumerate(lobes):
            a = math.radians(angle + rng.uniform(-5, 5))
            long *= rng.uniform(0.92, 1.07)
            s, c = math.sin(a), math.cos(a)
            base = len(verts)
            # Along the lobe: how far, how wide to each side, and how far its edge stands over its rib.
            rows = ((0.27, 0.085), (0.45, 0.135), (0.58, 0.125), (0.74, 0.075), (1.0, 0.0))
            for t, w in rows:
                r = t * long
                hang = -0.16 * t * t * long
                w *= 0.75 + 0.35 * long
                for side in (-1, 0, 1):
                    # A toothed edge: every other row a little further out.
                    x, y = side * w, r - (0.03 if side else 0.0)
                    verts.append((x * c + y * s, -x * s + y * c, hang + (0.30 * w if side else 0.0)))
                    k = (1.0 - 0.30 * t) * (1.12 if side == 0 else 1.0)
                    mix = max(0.0, 0.55 - t) if side else max(0.0, 0.85 - t)
                    colors.append(tuple((p * (1 - mix) + q * mix) * k for p, q in zip(color, warm)))
            faces += [(0, base + 1, base), (0, base + 2, base + 1)]
            for k in range(len(rows) - 1):
                b = base + 3 * k
                faces += [(b, b + 1, b + 4, b + 3), (b + 1, b + 2, b + 5, b + 4)]
        verts = [(x * size, y * size, z * size) for x, y, z in verts]
        self.add(self.placed(verts, at, turn, tip), faces, colors)

    def pick(self, palette, low=0.78, high=1.22):
        color = palette[self.rng.randrange(len(palette))]
        k = self.rng.uniform(low, high)
        return tuple(c * k for c in color)


# --- The maple, in autumn ----------------------------------------------------------------------

CRIMSON = [(0.36, 0.018, 0.016), (0.46, 0.030, 0.018), (0.28, 0.012, 0.018), (0.55, 0.055, 0.018)]
SCARLET = [(0.52, 0.045, 0.016), (0.60, 0.085, 0.018), (0.44, 0.026, 0.016), (0.66, 0.150, 0.022)]
AMBER = [(0.62, 0.120, 0.018), (0.68, 0.210, 0.026), (0.55, 0.062, 0.016), (0.70, 0.300, 0.040)]
TWIG = (0.075, 0.045, 0.035)


def maple(palette, forks, reach):
    def make(spray):
        rng = spray.rng
        stems = []

        def grow(at, angle, length, depth):
            z = rng.uniform(0.0, 0.03)
            end = (at[0] + length * math.sin(angle), at[1] + length * math.cos(angle), z)
            spray.stalk(at, end, 0.004 + 0.0028 * depth, TWIG, 0.003 + 0.0018 * depth)
            nodes = 3 if depth else 2
            for i in range(1, nodes + 1):
                t = i / nodes
                stems.append((tuple(a + (b - a) * t for a, b in zip(at, end)), angle, i == nodes))
            if depth:
                # A maple's twigs leave in pairs, one to each side.
                for t in forks:
                    start = tuple(a + (b - a) * t for a, b in zip(at, end))
                    for side in (-1, 1):
                        grow(start, angle + side * rng.uniform(0.62, 1.02), length * rng.uniform(0.50, 0.64), depth - 1)

        grow((0.0, 0.0, 0.0), rng.uniform(-0.06, 0.06), reach, 2)
        rng.shuffle(stems)
        for (x, y, z), angle, last in stems:
            turns = [side * rng.uniform(0.55, 1.25) for side in (-1, 1)] + ([rng.uniform(-0.2, 0.2)] if last else [])
            for turn in turns:
                a = angle + turn
                size = rng.uniform(0.085, 0.128)
                stem = rng.uniform(0.030, 0.062)
                foot = (x + stem * math.sin(a), y + stem * math.cos(a), z + rng.uniform(0.0, 0.10))
                if not (-0.5 + size * 0.8 < foot[0] < 0.5 - size * 0.8 and size * 0.35 < foot[1] < 1.0 - size):
                    continue
                spray.stalk((x, y, z), foot, 0.0036, (0.30, 0.03, 0.02))
                spray.maple_leaf(foot, a + rng.uniform(-0.35, 0.35), size, spray.pick(palette), (rng.uniform(-0.65, 0.35), rng.uniform(-0.5, 0.5)))

    return make


def fallen(spray):
    """Single leaves, three rows of three, as they lie on the ground: each a third of the cell."""
    for j in range(3):
        for i in range(3):
            palette = (CRIMSON, SCARLET, AMBER)[(i + j) % 3]
            at = ((i - 1) / 3, (j + 0.40) / 3, 0.0)
            spray.maple_leaf(at, spray.rng.uniform(-0.4, 0.4), 0.150, spray.pick(palette, 0.7, 1.0), (spray.rng.uniform(-0.3, 0.3), spray.rng.uniform(-0.3, 0.3)))
            spray.stalk(at, (at[0] + 0.01, at[1] - 0.10, 0.0), 0.006, (0.28, 0.05, 0.03))


# --- Bamboo ------------------------------------------------------------------------------------

BAMBOO = [(0.085, 0.190, 0.030), (0.120, 0.235, 0.038), (0.060, 0.145, 0.026), (0.190, 0.265, 0.050)]
LANCE = ((0.0, 0.10), (0.08, 0.72), (0.28, 1.0), (0.55, 0.86), (0.80, 0.46), (1.0, 0.0))


def bamboo(stalks, fan):
    def make(spray):
        rng = spray.rng
        for k in range(stalks):
            lean = (k - (stalks - 1) / 2) * 0.42 + rng.uniform(-0.15, 0.15)
            length = rng.uniform(0.46, 0.66)
            points = [(0.0, 0.0, 0.0)]
            angle = lean * 0.4
            for i in range(5):
                angle += lean * 0.16
                x, y, _ = points[-1]
                points.append((x + length / 5 * math.sin(angle), y + length / 5 * math.cos(angle), 0.01 * k))
                spray.stalk(points[-2], points[-1], 0.007, (0.16, 0.20, 0.06), 0.005)
            for i in (2, 3, 4, 5):
                x, y, z = points[i]
                for m in range(fan if i == 5 else 2):
                    spread = (m - (fan - 1) / 2) * 0.42 if i == 5 else (-1) ** m * rng.uniform(0.55, 1.0)
                    a = angle + spread + rng.uniform(-0.14, 0.14)
                    # The outer leaves hang.
                    a += 0.25 * math.copysign(min(abs(a), 1.0), a)
                    long = rng.uniform(0.22, 0.33)
                    ex, ey = x + long * math.sin(a), y + long * math.cos(a)
                    if not (abs(ex) < 0.48 and 0.02 < ey < 0.98):
                        long *= 0.62
                    spray.blade((x, y, z + rng.uniform(0.0, 0.08)), a, long, long * rng.uniform(0.125, 0.165), spray.pick(BAMBOO), (rng.uniform(-0.4, 0.2), rng.uniform(-0.6, 0.6)), bend=rng.uniform(-0.12, 0.12), shape=LANCE, droop=rng.uniform(0.0, 0.25))

    return make


# --- The pine ----------------------------------------------------------------------------------

NEEDLES = [(0.030, 0.088, 0.036), (0.045, 0.118, 0.042), (0.022, 0.066, 0.032), (0.070, 0.145, 0.045)]
NEEDLE = ((0.0, 0.8), (0.5, 1.0), (0.9, 0.6), (1.0, 0.0))


def pine_tuft(spray):
    """A shoot looked at from its end: needles all round, the middle ones towards the eye."""
    rng = spray.rng
    for i in range(210):
        a = i * 2.39996 + rng.uniform(-0.2, 0.2)
        up = rng.uniform(0.0, 1.15)
        color = spray.pick(NEEDLES)
        spray.blade((0.012 * math.sin(a), 0.5 + 0.012 * math.cos(a), 0.02 * up), a, rng.uniform(0.40, 0.47), 0.0125, color, (up, 0.0), shape=NEEDLE, fold=0.0, rib=1.2)
    for i in range(26):
        a = i * 2.39996
        spray.blade((0.0, 0.5, 0.40), a, 0.035, 0.018, (0.20, 0.11, 0.05), (0.6, 0.0))


def pine_shoot(count, bushy):
    """Shoots seen from the side, their needles leaving them forwards and up."""

    def make(spray):
        rng = spray.rng
        for k in range(count):
            lean = (k - (count - 1) / 2) * 0.60 + rng.uniform(-0.1, 0.1)
            length = rng.uniform(0.50, 0.64) * (1.0 if count == 1 else 0.9)
            end = (length * math.sin(lean), length * math.cos(lean), 0.02 * k)
            spray.stalk((0.0, 0.0, 0.0), end, 0.022, (0.085, 0.055, 0.035), 0.012)
            for i in range(bushy):
                t = 0.22 + 0.78 * (i / bushy) ** 0.8
                x, y = end[0] * t, end[1] * t
                side = 1 if i % 2 else -1
                a = lean + side * rng.uniform(0.12, 1.05) * (1.25 - 0.55 * t)
                spray.blade((x, y, rng.uniform(-0.02, 0.06)), a, rng.uniform(0.24, 0.33), 0.0115, spray.pick(NEEDLES), (rng.uniform(-0.5, 0.8), 0.0), shape=NEEDLE, fold=0.0, rib=1.2)

    return make


# --- Bushes, and what grows low ----------------------------------------------------------------

AZALEA = [(0.040, 0.108, 0.022), (0.058, 0.140, 0.026), (0.030, 0.082, 0.020), (0.092, 0.172, 0.034)]
FLAME = [(0.40, 0.030, 0.016), (0.52, 0.070, 0.016), (0.30, 0.020, 0.018), (0.60, 0.150, 0.022)]
CAMELLIA = [(0.022, 0.070, 0.020), (0.032, 0.090, 0.024), (0.016, 0.052, 0.016), (0.050, 0.112, 0.026)]
PETAL = [(0.74, 0.20, 0.30), (0.80, 0.28, 0.38), (0.66, 0.13, 0.23)]
FERN = [(0.070, 0.165, 0.028), (0.095, 0.205, 0.036), (0.052, 0.128, 0.024)]
SEDGE = [(0.110, 0.200, 0.036), (0.160, 0.245, 0.046), (0.075, 0.150, 0.030), (0.250, 0.270, 0.080)]
IRIS = [(0.060, 0.150, 0.045), (0.085, 0.190, 0.055), (0.045, 0.115, 0.036)]


def whorls(palette, shoots, size, wide):
    """A clipped bush looked at from outside: shoots that end at its surface, each a whorl of leaves,
    over darker ones further in."""

    def make(spray):
        rng = spray.rng
        for layer, (count, dark, depth) in enumerate(((shoots, 0.45, 0.0), (shoots, 0.75, 0.12), (shoots, 1.0, 0.24))):
            for i in range(count):
                r = 0.36 * math.sqrt((i + 0.5) / count)
                a = i * 2.39996 + layer * 1.1
                x, y = r * math.sin(a) + rng.uniform(-0.03, 0.03), 0.5 + r * math.cos(a) + rng.uniform(-0.03, 0.03)
                turn = rng.uniform(0, 6.28)
                leaves = rng.choice((5, 6, 6, 7))
                own = spray.pick(palette)
                for k in range(leaves):
                    b = turn + 2 * math.pi * k / leaves + rng.uniform(-0.2, 0.2)
                    long = size * rng.uniform(0.75, 1.1)
                    color = tuple(c * dark * rng.uniform(0.85, 1.15) for c in own)
                    spray.blade((x, y, depth + 0.02 * k / leaves), b, long, long * wide, color, (rng.uniform(0.15, 0.75), rng.uniform(-0.3, 0.3)))

    return make


def flower(spray, at, size):
    """A camellia: two rounds of petals about a boss of stamens."""
    rng = spray.rng
    round_petal = ((0.0, 0.25), (0.25, 0.78), (0.55, 1.0), (0.82, 0.86), (0.95, 0.5), (1.0, 0.12))
    own = spray.pick(PETAL)
    for ring, (count, long, up) in enumerate(((6, 1.0, 0.18), (5, 0.74, 0.55))):
        for k in range(count):
            a = 2 * math.pi * k / count + ring * 0.5 + rng.uniform(-0.12, 0.12)
            color = tuple(c * rng.uniform(0.92, 1.08) for c in own)
            spray.blade((at[0], at[1], at[2] + 0.012 * ring), a, size * long, size * long * 0.98, color, (up, 0.0), fold=-0.12, shape=round_petal, rib=0.94)
    for k in range(34):
        a = k * 2.39996
        spray.blade((at[0], at[1], at[2] + 0.06), a, size * 0.30 * math.sqrt((k + 1) / 34), size * 0.055, (0.80, 0.50, 0.07), (0.35, 0.0), shape=NEEDLE, fold=0.0)


def in_flower(spray):
    whorls(CAMELLIA, 13, 0.21, 0.52)(spray)
    for x, y, size in ((-0.15, 0.62, 0.150), (0.19, 0.38, 0.135)):
        flower(spray, (x, y, 0.42), size)


def fern(spray):
    """One frond, feathered twice: it grows from the foot of the cell."""
    rng = spray.rng
    spray.stalk((0.0, 0.0, 0.0), (0.02, 0.94, 0.0), 0.012, (0.11, 0.13, 0.04), 0.003)
    for i in range(34):
        t = 0.10 + 0.86 * i / 34
        side = 1 if i % 2 else -1
        long = 0.30 * min(1.0, 0.35 + 2.6 * t) * (1.0 - t) ** 0.75 * 1.25
        a = side * (1.30 - 0.40 * t)
        own = spray.pick(FERN)
        x, y = 0.02 * t, 0.94 * t
        for k in range(11):
            s = (k + 0.6) / 11
            px, py = x + long * s * math.sin(a), y + long * s * math.cos(a)
            for turn in (-1.0, 1.0):
                spray.blade((px, py, 0.01 * (i % 3)), a + turn, long * 0.235 * (1.08 - 0.85 * s), long * 0.085, own, (rng.uniform(-0.2, 0.2), 0.0))


def tuft(palette, count, long, wide, spread, bend):
    """Blades from one foot, arching over to both sides, none of them past its cell's edge."""

    def make(spray):
        rng = spray.rng
        shape = ((0.0, 0.7), (0.3, 1.0), (0.6, 0.85), (0.85, 0.45), (1.0, 0.0))
        for i in range(count):
            lean = rng.uniform(-1, 1)
            a, over = lean * spread, lean * bend
            length = long * rng.uniform(0.62, 1.0) * (1.0 - 0.22 * abs(lean))
            reach = max(abs(t * math.sin(a) + over * t * t * math.cos(a)) for t in (0.5, 0.75, 1.0))
            length = min(length, 0.44 / max(reach, 1e-6))
            spray.blade((lean * 0.04, 0.0, rng.uniform(0.0, 0.2)), a, length, wide * rng.uniform(0.75, 1.2), spray.pick(palette), (0.0, rng.uniform(-0.6, 0.6)), bend=over, shape=shape, fold=0.25)

    return make


# A sheet: how many cells each way, how large it is, and what is in each, row by row from the top. The
# cells of `foliage.py` are named in the same order there.
SHEETS = {
    "maple": (2, 2048, [maple(CRIMSON, (0.42, 0.74), 0.60), maple(SCARLET, (0.36, 0.70), 0.62), maple(AMBER, (0.45, 0.78), 0.58), fallen]),
    "bamboo": (2, 1024, [bamboo(3, 5), bamboo(2, 6), bamboo(4, 4), bamboo(1, 7)]),
    "pine": (2, 1024, [pine_tuft, pine_shoot(1, 150), pine_shoot(3, 90), pine_shoot(2, 110)]),
    "shrub": (
        4,
        2048,
        [
            whorls(AZALEA, 22, 0.145, 0.46),
            whorls(AZALEA, 26, 0.130, 0.50),
            whorls(AZALEA, 18, 0.160, 0.44),
            whorls(AZALEA, 30, 0.115, 0.52),
            whorls(FLAME, 22, 0.145, 0.46),
            whorls(FLAME, 26, 0.130, 0.48),
            whorls(FLAME + AZALEA[:1], 20, 0.150, 0.46),
            whorls(CAMELLIA, 13, 0.215, 0.52),
            whorls(CAMELLIA, 15, 0.200, 0.50),
            in_flower,
            fern,
            fern,
            tuft(SEDGE, 70, 0.95, 0.020, 0.55, 0.55),
            tuft(SEDGE, 54, 0.90, 0.024, 0.70, 0.70),
            tuft(IRIS, 15, 0.97, 0.058, 0.26, 0.10),
            tuft(IRIS, 11, 0.95, 0.064, 0.34, 0.18),
        ],
    ),
}


def sheet(name):
    """Models a sheet's sprays and has Cycles look down on them. Returns it as a picture: linear light,
    not multiplied by the alpha beside it."""
    cells, size, sprays = SHEETS[name]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    verts, faces, colors = [], [], []
    for k, make in enumerate(sprays):
        spray = Spray(sum(name.encode()) + 17 * k)
        make(spray)
        i, j = k % cells, cells - 1 - k // cells
        base = len(verts)
        fit = (1.0 - 2 * MARGIN) / cells
        verts += [((i + 0.5) / cells + x * fit, (j + MARGIN) / cells + y * fit, z * fit) for x, y, z in spray.verts]
        faces += [tuple(base + v for v in f) for f in spray.faces]
        colors += spray.colors
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.color_attributes.new("Tint", "FLOAT_COLOR", "POINT").data.foreach_set("color", np.array([(*c, 1.0) for c in colors], np.float32).ravel())
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)

    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    tint = nodes.new("ShaderNodeVertexColor")
    tint.layer_name = "Tint"
    hidden = nodes.new("ShaderNodeAmbientOcclusion")
    hidden.samples = 16
    hidden.inputs["Distance"].default_value = 0.16 / cells
    # How much of a leaf's own color is left where nothing of the sky over it is seen; and a leaf that
    # tips away from the eye is a little darker than one that lies flat.
    shade = nodes.new("ShaderNodeMapRange")
    shade.inputs["To Min"].default_value = 0.30
    facing = nodes.new("ShaderNodeLayerWeight")
    facing.inputs["Blend"].default_value = 0.35
    tip = nodes.new("ShaderNodeMapRange")
    tip.inputs["To Min"].default_value = 1.06
    tip.inputs["To Max"].default_value = 0.70
    both = nodes.new("ShaderNodeMath")
    both.operation = "MULTIPLY"
    glow, out = nodes.new("ShaderNodeEmission"), nodes.new("ShaderNodeOutputMaterial")
    links.new(hidden.outputs["AO"], shade.inputs["Value"])
    links.new(facing.outputs["Facing"], tip.inputs["Value"])
    links.new(shade.outputs["Result"], both.inputs[0])
    links.new(tip.outputs["Result"], both.inputs[1])
    links.new(tint.outputs["Color"], glow.inputs["Color"])
    links.new(both.outputs["Value"], glow.inputs["Strength"])
    links.new(glow.outputs["Emission"], out.inputs["Surface"])
    mesh.materials.append(mat)

    cam = bpy.data.objects.new("Camera", bpy.data.cameras.new("Camera"))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = 1.0
    cam.location = (0.5, 0.5, 4.0)
    s = bpy.context.scene
    s.collection.objects.link(cam)
    s.camera = cam
    s.render.film_transparent = True
    s.render.image_settings.file_format = "OPEN_EXR"
    s.render.image_settings.color_mode = "RGBA"
    s.render.image_settings.color_depth = "32"
    os.makedirs(SCRATCH, exist_ok=True)
    path = os.path.join(SCRATCH, f"{name}.exr")
    previews.render(path, samples=96, size=(size, size))
    pixels = common.read_image(path)
    return spread(pixels[..., :3], pixels[..., 3])


def spread(color, alpha):
    """Colors multiplied by their alpha, as Cycles gives them, brought back to the leaves' own; and where
    there is no leaf, the color of the nearest ones, blurred the further away they are."""
    alpha = np.clip(alpha, 0.0, 1.0)
    levels = [(color.astype(np.float64), alpha.astype(np.float64))]
    while min(levels[-1][1].shape) > 1:
        c, a = levels[-1]
        h, w = a.shape[0] // 2, a.shape[1] // 2
        levels.append((c.reshape(h, 2, w, 2, 3).mean((1, 3)), a.reshape(h, 2, w, 2).mean((1, 3))))
    c, a = levels[-1]
    filled = c / np.maximum(a, 1e-6)[..., None]
    for c, a in reversed(levels[:-1]):
        filled = filled.repeat(2, 0).repeat(2, 1)
        own = c / np.maximum(a, 1e-6)[..., None]
        known = np.clip(a * 4.0, 0.0, 1.0)[..., None]
        filled = own * known + filled * (1.0 - known)
    return filled, alpha


def run(only=None):
    for name in only or SHEETS:
        color, alpha = sheet(name)
        rgba = np.concatenate([common.linear_to_srgb(color), alpha[..., None]], -1)
        common.write_png(common.output("textures", "garden", f"{name}_albedo.png"), rgba, as_given=True)
