"""A bag the pieces of a game are drawn from: a cloth pouch, tied closed with a drawstring.

`models/bag.glb`: a pouch of cloth 11 cm across standing on the table, full: round-bellied and
a little slumped, gathered into pleats at its neck by a drawstring pulled tight, the cloth
above the string standing up in a ruffle that closes over the mouth. The string goes once
round the neck, is tied in a bow at the front (-y here, the near side of the table in the
client), and its two ends hang down the belly onto the table, each knotted.

It stands on z = 0 about the origin (the client stands it on the table as it is, as it does a
bowl) and is two parts, each named for the material a look gives it: `cloth`, the pouch, and
`cord`, the drawstring. Both are mapped in metres from every side, as the client maps a wood,
so a woven cloth's threads are the size they are on anything else."""

import math

import bmesh
import bpy

import common
import meshkit
from meshkit import Shape

MM = 0.001
PARTS = ["cloth", "cord"]

# The pouch's outside, from the middle of its base up over its belly to the neck, out again
# through the ruffle and in to the middle of its closed mouth: (radius, height), in millimetres.
PROFILE = [
    (0, 0),
    (22, 0),
    (38, 1.5),
    (48, 8),
    (54, 20),
    (55, 34),
    (50, 49),
    (39, 62),
    (26, 71),
    (17, 76),
    (14, 80),
    (17, 84.5),
    (24, 90),
    (28, 96),
    (25, 99),
    (17, 96),
    (8, 91),
    (0, 90),
]
# Where the drawstring lies, and how thick it is.
NECK = 80 * MM
CORD = 1.5 * MM
SIDES = 8
# A knot at an end of the cord, against the cord's own thickness.
KNOT = 1.7
SEGMENTS = 96
# The pleats: how many, and how deep they are, of the radius, at the neck and in the ruffle;
# below `SMOOTH` the cloth is stretched round by what is in the bag.
PLEATS = 13
SMOOTH = 30 * MM
DEEP_NECK = 0.2
DEEP_RUFFLE = 0.24
# The slump: wider one way than the other, and its top leaning a little.
SLUMP = (1.05, 0.96)
LEAN = (3.0 * MM, -2.0 * MM)
TOP = 99 * MM


def profile():
    points = meshkit.spline([(r * MM, z * MM) for r, z in PROFILE], steps=3)
    return [(max(r, 0.0), max(z, 0.0)) for r, z in points]


def gather(angle, z):
    """How far the cloth is drawn in or pushed out at an angle round the bag and a height: the
    radius is multiplied by it. Pleats of uneven depth, deepest where the string pulls."""
    if z <= SMOOTH:
        depth = 0.0
    elif z <= NECK:
        depth = DEEP_NECK * ((z - SMOOTH) / (NECK - SMOOTH)) ** 2.2
    else:
        depth = DEEP_NECK + (DEEP_RUFFLE - DEEP_NECK) * min((z - NECK) / (12 * MM), 1.0)
    wave = 0.72 * math.cos(PLEATS * angle + 0.4) + 0.28 * math.cos((PLEATS + 6) * angle + 1.9)
    return 1.0 + depth * wave


def shaped(x, y, z):
    """A point of the round pouch, where it is on the slumped and gathered one."""
    angle = math.atan2(y, x)
    g = gather(angle, z)
    t = (z / TOP) ** 2
    return (x * g * SLUMP[0] + LEAN[0] * t, y * g * SLUMP[1] + LEAN[1] * t, z)


def surface(angle, z, outline):
    """How far out the shaped pouch's outside is at an angle and a height below the neck."""
    for (r0, z0), (r1, z1) in zip(outline, outline[1:]):
        if z0 <= z <= z1 and z1 > z0:
            r = r0 + (r1 - r0) * (z - z0) / (z1 - z0)
            x, y, _ = shaped(r * math.cos(angle), r * math.sin(angle), z)
            return math.hypot(x, y)
    return 0.0


def pouch(outline):
    obj = meshkit.turned("Bag", PARTS[0], outline, SEGMENTS)
    for v in obj.data.vertices:
        v.co = shaped(*v.co)
    obj.data.update()
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return obj


def bead(shape, at, radius):
    """A knot: a small ball."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=2, radius=radius)
    verts = [(v.co.x + at[0], v.co.y + at[1], v.co.z + at[2]) for v in bm.verts]
    faces = [tuple(v.index for v in f.verts) for f in bm.faces]
    bm.free()
    shape.add(verts, faces, None)


def drawstring(outline):
    shape = Shape()
    # Once round the neck, lying in the pleats' hollows a little.
    ring = []
    for i in range(SEGMENTS + 1):
        a = 2 * math.pi * i / SEGMENTS
        r = surface(a, NECK, outline) + CORD * 0.55
        ring.append((r * math.cos(a), r * math.sin(a), NECK + 0.6 * MM * math.sin(3 * a)))
    shape.add(*meshkit.tube(ring, [CORD] * len(ring), SIDES, cap_end=False))
    # The knot at the front, and the two ends hanging from it down the belly onto the table.
    front = -math.pi / 2
    reach = surface(front, NECK, outline) + CORD * 1.6
    knot = (reach * math.cos(front), reach * math.sin(front), NECK)
    bead(shape, knot, CORD * 2.3)
    # A bow: a loop to either side of the knot, drooping.
    for side in (1.0, -1.0):
        loop = [
            knot,
            (knot[0] + side * 8 * MM, knot[1] - 4 * MM, knot[2] + 3 * MM),
            (knot[0] + side * 15 * MM, knot[1] - 6 * MM, knot[2] - 3 * MM),
            (knot[0] + side * 9 * MM, knot[1] - 5 * MM, knot[2] - 8 * MM),
            (knot[0] + side * 1 * MM, knot[1] - 1 * MM, knot[2] - 1 * MM),
        ]
        line = meshkit.spline(loop, steps=5)
        shape.add(*meshkit.tube(line, [CORD] * len(line), SIDES))
    for side, length, drop in ((1.0, 26 * MM, 0.30), (-1.0, 17 * MM, 0.22)):
        points = [knot]
        steps = 9
        for i in range(1, steps + 1):
            z = NECK - (NECK - CORD) * i / steps
            a = front + side * drop * i / steps
            r = surface(a, z, outline) + CORD * 1.25
            points.append((r * math.cos(a), r * math.sin(a), z))
        # Along the table, away from the bag.
        a = front + side * drop
        out = (math.cos(a + side * 0.35), math.sin(a + side * 0.35))
        x, y, _ = points[-1]
        # Its end is knotted: the knot lies on the table, and lifts the cord's end a little.
        for k, z in ((0.45, CORD), (1.0, CORD * KNOT)):
            points.append((x + out[0] * length * k, y + out[1] * length * k, z))
        # On the table, never in it.
        line = [(x, y, max(z, CORD)) for x, y, z in meshkit.spline(points, steps=4)]
        shape.add(*meshkit.tube(line, [CORD] * len(line), SIDES))
        bead(shape, line[-1], CORD * KNOT)
    obj = shape.build("Drawstring", PARTS[1], sharp=None)
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return obj


def bag():
    outline = profile()
    obj = meshkit.join([pouch(outline), drawstring(outline)], "Bag")
    names = [m.name for m in obj.data.materials]
    if names != PARTS:
        raise SystemExit(f"the bag's parts are {names}, not {PARTS}")
    meshkit.triangulate(obj)
    for poly in obj.data.polygons:
        poly.use_smooth = True
    return meshkit.box_uv(obj, 1.0, detail=True)


def run():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    obj = bag()
    path = common.output("models", "bag.glb")
    meshkit.export_glb(obj, path, materials=True)
    meshkit.check_parts(path, PARTS)
    print(f"   bag: {meshkit.height(obj) * 1000:.0f} mm tall")
