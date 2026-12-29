"""The garden (`environments/garden.glb`): a place to play in, modelled here and exported whole.

The table top is at height 0 with the table's middle at the origin, as the client's boards expect,
and everything is in metres. In Blender's axes x is to the player's right, y away from the player
and z up; the exporter turns them to the client's.

What stands where (the player looks along +y, north), the ground itself being `yard.py`'s:

- under the table, a platform of planks with four and a half tatami mats, a cushion for each seat
  (one in the file, `Cushion`, which the client lays out), on posts;
- west and north, nearly half of the yard, a pond that runs in under the platform, rocks all round its
  edge, with lilies, lotus, irises and horsetail growing in it and carp under them (`water.py`);
- east and south, a rock garden: raked gravel, fifteen rocks in five groups with the furrows going round
  them, and nothing that grows; stepping stones cross a corner of it from the gate;
- along the fence and in the north-east corner, moss, planted close: a maple in autumn between the
  table and the low sun, so its shade falls across the platform, a trained pine leaning over the water,
  bamboo, clipped shrubs, ferns; a stone lantern on the far bank, and a stone basin fed by a bamboo spout;
- round it all a bamboo fence, on a terrace. Beyond is only the sky, which the client makes (`clouds.rs`).

Each part's material slot is named for a material in `assets/environments/garden.toml`, which the
client and the previews here both read. The file is exported with no materials of its own."""

import math
import os

import bpy
from mathutils import Matrix, Vector, noise

import common
import foliage
import matlib
import meshkit
import water
import yard
from meshkit import Shape
from yard import DECK, FENCE, GROUND

# Heights: the tatami's top (the floor one sits on) and the planks' top; the gravel's is `yard.GROUND`.
FLOOR = -0.33
PLANKS = FLOOR - 0.014
MAT = 0.91
FENCE_HEIGHT = 1.75
# The gate: the middle of the panel it takes the place of, on the south side.
GATE = 2 * FENCE / 7
# One copy of the gravel's furrows covers this (`surfaces.py`), eight furrows.
GRAVEL = 0.64

MAPLE = (3.55, 4.45)
PINE = (-5.45, 5.35)
LANTERN = (-0.75, 5.98)
BASIN = (2.92, 2.86)
# The rock garden's groups: where each is, how far its rocks reach, and the rocks: which of the set's, where
# from the group's middle, how deep it is sunk, which way it is turned and how large it is (the set's are two or
# three metres across). Fifteen in all, and from the platform one is always behind another.
GROUPS = [
    ((4.45, 0.25), 0.92, [(3, -0.05, 0.10, 0.10, 0.4, 0.50), (0, 0.62, -0.42, 0.08, 2.1, 0.25), (5, -0.62, -0.30, 0.05, 4.0, 0.20), (1, 0.45, 0.62, 0.06, 5.0, 0.17), (2, -0.50, 0.52, 0.04, 0.7, 0.13)]),
    ((3.25, -1.95), 0.42, [(4, -0.05, 0.05, 0.06, 1.2, 0.22), (2, 0.30, -0.22, 0.04, 3.3, 0.12)]),
    ((5.30, -2.75), 0.68, [(0, 0.05, 0.10, 0.10, 1.0, 0.42), (5, -0.52, -0.25, 0.05, 2.6, 0.18), (2, 0.45, -0.42, 0.05, 1.9, 0.15)]),
    ((3.55, -4.35), 0.40, [(1, 0.0, 0.05, 0.05, 2.2, 0.21), (5, 0.32, -0.20, 0.04, 0.9, 0.12)]),
    ((5.35, -5.25), 0.58, [(4, 0.05, 0.05, 0.08, 3.9, 0.30), (3, -0.42, -0.18, 0.05, 1.4, 0.15), (2, 0.38, 0.32, 0.04, 5.2, 0.12)]),
]
RINGS = 5
# The largest rocks at the water's edge.
ROUND_POND = [
    (-4.45, 5.30), (-2.55, 5.66), (0.75, 5.72), (2.32, 4.55), (2.45, 3.35), (0.62, -3.10), (0.02, -4.75), (-2.35, -6.02), (-4.95, -5.72),
    (-6.02, -3.1), (-6.10, -0.6), (-6.06, 1.7), (-5.85, 3.95),
]
# The stone one steps down onto, at the platform's south side.
STEP = (1.35, -DECK / 2 - 0.40)


def table():
    """Low and square: a thick top on four short legs, with a rail between them."""
    size, top, leg = 0.94, 0.042, 0.065
    parts = [meshkit.rounded_box("Table", (size, size, top), (0, 0, -top / 2), "table", 0.008, 3, detail=True)]
    inset = size / 2 - 0.10
    height = -FLOOR - top
    for sx in (-1, 1):
        for sy in (-1, 1):
            parts.append(
                meshkit.rounded_box(
                    "Leg", (leg, leg, height), (sx * inset, sy * inset, -top - height / 2), "table", 0.006, 2, detail=True
                )
            )
    rail = 0.05
    for along_x in (True, False):
        for s in (-1, 1):
            length = 2 * inset - leg
            dims = (length, 0.022, rail) if along_x else (0.022, length, rail)
            at = (0, s * inset, -top - rail / 2 - 0.004) if along_x else (s * inset, 0, -top - rail / 2 - 0.004)
            parts.append(meshkit.rounded_box("Rail", dims, at, "table", 0.003, 1, detail=True))
    return meshkit.join(parts, "Table")


def cushion():
    """A floor cushion: square, plump, stitched down in the middle. It stands on z = 0 about the
    origin; the client lays one out for each seat."""
    size, height, n = 0.56, 0.085, 18
    shape = Shape()

    def surface(sign):
        verts = []
        for j in range(n + 1):
            for i in range(n + 1):
                u, v = i / n * 2 - 1, j / n * 2 - 1
                # A pillow: full in the middle of each side, drawn in at the corners.
                edge = (1 - abs(u) ** 4) ** 0.5 * (1 - abs(v) ** 4) ** 0.5
                pinch = 1.0 - 0.45 * math.exp(-(u * u + v * v) / 0.03)
                z = height / 2 * (1 + sign * edge**0.6 * pinch)
                corner = 1.0 - 0.06 * (abs(u) * abs(v)) ** 2
                verts.append((u * size / 2 * corner, v * size / 2 * corner, z))
        return verts

    for sign in (1, -1):
        verts = surface(sign)
        faces, uvs = [], []
        for j in range(n):
            for i in range(n):
                a, b = j * (n + 1) + i, j * (n + 1) + i + 1
                c, d = (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i
                f = (a, b, c, d) if sign > 0 else (a, d, c, b)
                faces.append(f)
                uvs.append([(verts[k][0], verts[k][1]) for k in f])
        shape.add(verts, faces, uvs)
    obj = shape.build("Cushion", "cushion", sharp=None)
    meshkit.apply_modifier(obj, "WELD", merge_threshold=0.0005)
    return obj


def mats():
    """Four and a half mats, laid as a tea room's are: four round a half mat, no four corners
    meeting. A mat's rush runs across it and its cloth borders along its long sides."""
    h = MAT / 2
    # (x0, y0, x1, y1): the long side first decides which way the borders run.
    layout = [
        (-3 * h, h, h, 3 * h),
        (h, -h, 3 * h, 3 * h),
        (-h, -3 * h, 3 * h, -h),
        (-3 * h, -3 * h, -h, h),
        (-h, -h, h, h),
    ]
    thick = FLOOR - PLANKS
    rush, cloth = Shape(), Shape()
    gap, border = 0.002, 0.03
    for x0, y0, x1, y1 in layout:
        x0, y0, x1, y1 = x0 + gap, y0 + gap, x1 - gap, y1 - gap
        long_x = (x1 - x0) >= (y1 - y0)
        verts = [(x0, y0, FLOOR), (x1, y0, FLOOR), (x1, y1, FLOOR), (x0, y1, FLOOR)]

        # The scan holds two mats one above the other with their borders: one mat's rush is the
        # band between them, its long side along u.
        def st(x, y):
            along, across = (x - x0, (y - y0) / (y1 - y0)) if long_x else (y - y0, (x - x0) / (x1 - x0))
            return (along / 1.9, 0.04 + 0.42 * across)

        rush.add(verts, [(0, 1, 2, 3)], [[st(x, y) for x, y, _ in verts]])
        # Its sides, down to the planks.
        low = [(x, y, PLANKS) for x, y, _ in verts]
        for i in range(4):
            j = (i + 1) % 4
            rush.add([verts[i], verts[j], low[j], low[i]], [(3, 2, 1, 0)], [[(0.1, 0.1)] * 4])
        # The borders: along the long sides, a hair above the rush.
        z = FLOOR + 0.0008
        for side in (0, 1):
            if long_x:
                ya = y0 if side == 0 else y1 - border
                strip = [(x0, ya, z), (x1, ya, z), (x1, ya + border, z), (x0, ya + border, z)]
            else:
                xa = x0 if side == 0 else x1 - border
                strip = [(xa, y0, z), (xa + border, y0, z), (xa + border, y1, z), (xa, y1, z)]
            cloth.add(strip, [(0, 1, 2, 3)], [[(x, y) for x, y, _ in strip]])
    return [rush.build("Mats", "tatami", smooth=False), cloth.build("Mat borders", "tatami_border", smooth=False)]


def deck():
    """The platform: planks, a beam round its edge, short posts on stones, and a stone to step
    down onto on the two sides a path leaves from."""
    half, thick = DECK / 2, 0.045
    parts = [
        meshkit.rounded_box(
            "Planks", (DECK, DECK, thick), (0, 0, PLANKS - thick / 2), "deck", 0.004, 1, metres=1.0
        )
    ]
    beams = []
    beam = 0.13
    for along_x in (True, False):
        for s in (-1, 1):
            dims = (DECK + 0.04, 0.07, beam) if along_x else (0.07, DECK + 0.04, beam)
            at = (0, s * (half - 0.02), PLANKS - thick - beam / 2 + 0.01)
            at = at if along_x else (at[1], 0, at[2])
            beams.append(meshkit.rounded_box("Beam", dims, at, "timber", 0.006, 1))
    post_top = PLANKS - thick - beam + 0.02
    stones = []
    for ix in (-1, 0, 1):
        for iy in (-1, 0, 1):
            x, y = ix * (half - 0.12), iy * (half - 0.12)
            # In the pond, a post stands on a rough stone that comes up out of the water.
            wet = yard.pond(x, y) > 0.05
            foot = yard.LEVEL + 0.03 if wet else GROUND + 0.09
            low = yard.bed(x, y) - 0.05 if wet else GROUND - 0.02
            height = post_top - foot + 0.02
            beams.append(
                meshkit.rounded_box("Post", (0.11, 0.11, height), (x, y, post_top - height / 2), "timber", 0.006, 1)
            )
            wide = 0.34 if wet else 0.26
            footing = meshkit.rounded_box("Footing", (wide, wide, foot + 0.01 - low), (x, y, (foot + 0.01 + low) / 2), "stone", 0.05 if wet else 0.03, 2, metres=1.0)
            stones.append(roughen(footing, 0.03, 5.0, seed=ix + 3 * iy) if wet else footing)
    # Stepping down: a long flat stone before the south side, at the end of the path.
    for at, dims in (((STEP[0], STEP[1], GROUND + 0.11), (1.15, 0.60, 0.26)),):
        step = meshkit.rounded_box("Step", dims, at, "stone", 0.06, 3, metres=1.0)
        roughen(step, 0.012, 2.5)
        stones.append(step)
    return [parts[0], meshkit.join(beams, "Posts and beams"), meshkit.join(stones, "Footings")]


def roughen(obj, amount, scale, seed=0.0):
    """Moves each vertex in and out a little by noise, so cut stone is not machined."""
    for v in obj.data.vertices:
        n = noise.noise(Vector((v.co.x, v.co.y, v.co.z + seed)) * scale)
        v.co += v.normal * n * amount
    obj.data.update()
    return obj


def gravel():
    """The rock garden's gravel, its furrows running the length of it, north and south; and round each group of
    rocks rings of them, as a rake drawn round it leaves: laid a hair over the straight ones."""
    flat = yard.fill("Gravel", "gravel", 0.8, lambda x, y: yard.sand(x, y) > 0, lambda x, y: GROUND, uv=lambda x, y: (y, x), reach=FENCE + 0.12, smooth=False)
    rings = Shape()
    pitch = GRAVEL / 8.0
    width = RINGS * pitch
    for n, ((x, y), radius, _) in enumerate(GROUPS):
        outline = meshkit.blob_outline(meshkit.rng(11 + n), radius, 0.13, 48)
        count = len(outline)
        around = max(1, round(2 * math.pi * (radius + width / 2) / GRAVEL))
        # From well under the rocks out to the last furrow.
        reaches = [-0.45 * radius, -0.05, width / 2, width]
        verts, faces, uvs = [], [], []
        for d in reaches:
            for px, py in outline:
                r = math.hypot(px, py)
                verts.append((x + px * (r + d) / r, y + py * (r + d) / r, GROUND + 0.004))
        for s in range(len(reaches) - 1):
            for i in range(count):
                j = (i + 1) % count
                f = (s * count + i, (s + 1) * count + i, (s + 1) * count + j, s * count + j)
                if any(yard.sand(verts[k][0], verts[k][1]) < 0.02 or max(abs(verts[k][0]), abs(verts[k][1])) > FENCE for k in f):
                    continue
                # u goes round a whole number of times; v counts furrows outwards (in metres).
                u0, u1 = i / count * around * GRAVEL, (i + 1) / count * around * GRAVEL
                faces.append(f)
                uvs.append([(u0, reaches[s]), (u0, reaches[s + 1]), (u1, reaches[s + 1]), (u1, reaches[s])])
        rings.add(verts, faces, uvs)
    return [flat, rings.build("Raked rings", "gravel", smooth=False)]


def moss():
    """The planted ground."""
    return yard.fill("Moss", "moss", 0.24, lambda x, y: yard.moss(x, y) > 0, lambda x, y: GROUND + yard.moss_height(x, y))


def rock_meshes():
    """The scanned rocks, each made lighter (a few thousand triangles) and stood on its base
    about its own middle. Returns their meshes, largest first as the set has them."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=common.source("rock_moss_set_01/rock_moss_set_01_2k.gltf"))
    rocks = sorted((o for o in bpy.data.objects if o not in before and o.type == "MESH"), key=lambda o: o.name)
    meshes = []
    for obj in rocks:
        obj.parent = None
        meshkit.apply_transform(obj)
        tris = sum(len(p.vertices) - 2 for p in obj.data.polygons)
        meshkit.apply_modifier(obj, "DECIMATE", ratio=min(1.0, 2600.0 / tris))
        xs = [v.co.x for v in obj.data.vertices]
        ys = [v.co.y for v in obj.data.vertices]
        zs = [v.co.z for v in obj.data.vertices]
        middle = Vector(((min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2, min(zs)))
        for v in obj.data.vertices:
            v.co -= middle
        meshkit.finish(obj, "rock", sharp=None)
        obj.data.name = obj.name.replace("rock_moss_set_01_", "Rock ")
        meshes.append(obj.data)
    for obj in rocks:
        bpy.data.objects.remove(obj)
    for o in list(bpy.data.objects):
        if o not in before:
            bpy.data.objects.remove(o)
    return meshes


def put(mesh, name, at, yaw=0.0, scale=1.0, tilt=(0.0, 0.0)):
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    obj.location = Vector(at)
    obj.rotation_euler = (tilt[0], tilt[1], yaw)
    obj.scale = (scale, scale, scale) if not isinstance(scale, (tuple, list)) else scale
    return obj


def lighter(mesh, share):
    """A copy of a mesh with this share of its triangles."""
    obj = bpy.data.objects.new(mesh.name, mesh.copy())
    bpy.context.scene.collection.objects.link(obj)
    meshkit.apply_modifier(obj, "DECIMATE", ratio=share)
    mesh = obj.data
    bpy.data.objects.remove(obj)
    return mesh


def rocks(meshes):
    """The rocks: the rock garden's fifteen; the largest of those round the pond, among the river stones
    (`water.stones`); and three in the moss."""
    out = []
    # The small ones have no use for a large one's detail.
    light = [lighter(mesh, 0.38) for mesh in meshes]
    for (gx, gy), _, group in GROUPS:
        for m, x, y, sink, yaw, scale in group:
            out.append(put((meshes if scale > 0.24 else light)[m], "Rock", (gx + x, gy + y, GROUND - sink), yaw, scale))
    for m, x, y, sink, yaw, scale in ((4, 4.95, 3.55, 0.03, 1.2, 0.24), (2, 2.55, 5.95, 0.0, 3.3, 0.17), (5, -6.0, -5.75, 0.0, 0.7, 0.17)):
        out.append(put(light[m], "Rock", (x, y, yard.height(x, y) - sink), yaw, scale))
    rng = meshkit.rng(23)
    for (x, y), m, scale in zip(ROUND_POND, (3, 0, 4, 5, 1, 2, 0, 4, 3, 5, 1, 4, 0), (0.30, 0.24, 0.25, 0.19, 0.21, 0.20, 0.28, 0.20, 0.24, 0.21, 0.19, 0.24, 0.20)):
        out.append(put(light[m], "Pond rock", (x, y, GROUND - 0.12 - rng.uniform(0, 0.05)), rng.uniform(0, 2 * math.pi), (scale, scale, scale * rng.uniform(0.8, 1.15))))
    return out


def stepping_stones():
    """Flat stones to walk on, three shapes of them, along the paths that leave the platform."""
    rng = meshkit.rng(17)
    variants = []
    for k in range(3):
        outline = meshkit.blob_outline(rng, 0.24 + 0.04 * k, 0.14, 20, lobes=(2, 3, 4))
        verts, faces, uvs = meshkit.mound(outline, 0.022, 3)
        shape = Shape().add(verts, faces, uvs, Matrix.Translation((0, 0, 0.07)))
        # Its side, down into the ground.
        n = len(outline)
        side = [(x, y, 0.07) for x, y in outline] + [(x * 0.94, y * 0.94, -0.03) for x, y in outline]
        faces = [(i, n + i, n + (i + 1) % n, (i + 1) % n) for i in range(n)]
        shape.add(side, faces, [[(side[v][0] + side[v][2], side[v][1]) for v in f] for f in faces])
        obj = shape.build(f"Stepping stone {k}", "stone", sharp=50)
        meshkit.apply_modifier(obj, "WELD", merge_threshold=0.0005)
        variants.append(obj.data)
        bpy.data.objects.remove(obj)
    paths = [
        # From the gate to the step, wandering.
        [(1.95, -6.1), (1.62, -5.52), (2.02, -4.95), (1.66, -4.38), (1.95, -3.80), (1.55, -3.26)],
    ]
    out = []
    for path in paths:
        for x, y in path:
            mesh = variants[rng.randrange(3)]
            out.append(put(mesh, "Stepping stone", (x, y, GROUND), rng.uniform(0, 6.28), rng.uniform(0.9, 1.15)))
    return out


def lantern(at):
    """A stone lantern: a base, a shaft, a platform, the box the light is in between its posts,
    a roof with upturned eaves and a jewel on top. Its paper glows."""
    stone, glow = Shape(), Shape()
    six = lambda profile, **kw: meshkit.lathe(profile, 6, **kw)
    z = 0.0
    stone.add(*six([(0.0, z), (0.30, z), (0.30, z + 0.07), (0.23, z + 0.12), (0.0, z + 0.12)]))
    z += 0.12
    stone.add(*meshkit.lathe([(0.15, z), (0.10, z + 0.05), (0.085, z + 0.10), (0.085, z + 0.70), (0.11, z + 0.76)], 12))
    z += 0.76
    stone.add(*six([(0.0, z), (0.16, z), (0.27, z + 0.06), (0.27, z + 0.10), (0.0, z + 0.10)]))
    z += 0.10
    box = 0.24
    # The light's box: six posts, and the paper within.
    for i in range(6):
        a = math.pi / 3 * i
        x, y = 0.17 * math.cos(a), 0.17 * math.sin(a)
        post = meshkit.lathe([(0.0, 0.0), (0.024, 0.0), (0.024, box), (0.0, box)], 4)
        stone.add(*post, Matrix.Translation((x, y, z)) @ Matrix.Rotation(a + math.pi / 4, 4, "Z"))
    glow.add(*six([(0.0, z + 0.01), (0.155, z + 0.01), (0.155, z + box - 0.01), (0.0, z + box - 0.01)]))
    z += box
    stone.add(*six([(0.0, z), (0.20, z), (0.40, z - 0.015), (0.41, z + 0.02), (0.24, z + 0.11), (0.10, z + 0.19), (0.06, z + 0.22), (0.0, z + 0.22)]))
    z += 0.22
    stone.add(*meshkit.lathe([(0.0, z), (0.05, z), (0.085, z + 0.05), (0.06, z + 0.11), (0.015, z + 0.16), (0.0, z + 0.17)], 10))
    obj = stone.build("Lantern", "stone", sharp=35)
    meshkit.box_uv(obj, 1.0)
    roughen(obj, 0.004, 9.0)
    paper = glow.build("Lantern light", "lantern_glow", smooth=False)
    for o in (obj, paper):
        o.location = Vector((at[0], at[1], yard.height(*at) - 0.02))
        o.rotation_euler = (0, 0, 0.3)
    return [obj, paper]


def basin(at):
    """A stone basin of water, a bamboo spout running into it, and a ladle laid across."""
    x, y = at
    stone = Shape()
    stone.add(
        *meshkit.lathe(
            [(0.0, -0.05), (0.27, -0.05), (0.32, 0.12), (0.30, 0.30), (0.26, 0.36), (0.21, 0.36), (0.19, 0.26), (0.0, 0.24)],
            18,
        )
    )
    bowl = stone.build("Basin", "stone", sharp=60)
    meshkit.box_uv(bowl, 1.0)
    roughen(bowl, 0.018, 4.0, seed=3.0)
    base = yard.height(x, y) - 0.02
    bowl.location = Vector((x, y, base))

    cane = Shape()
    post = (-0.42, 0.18)
    top = 0.78
    cane.add(*meshkit.tube([(post[0], post[1], -0.1), (post[0], post[1], top)], [0.032, 0.03], 10, v_scale=0.96))
    # The spout: from the post out over the water, tipping down.
    end = water.SPOUT
    start = (post[0] - 0.05, post[1] + 0.02, top - 0.10)
    cane.add(*meshkit.tube([start, end], [0.019, 0.017], 8, v_scale=0.96))
    # The ladle: a cup on a long handle, across the rim.
    cane.add(*meshkit.tube([(0.30, -0.16, 0.375), (-0.10, 0.10, 0.385)], [0.006, 0.006], 6, v_scale=0.96))
    cane.add(*meshkit.lathe([(0.0, 0.0), (0.034, 0.0), (0.034, 0.055), (0.030, 0.055), (0.030, 0.006), (0.0, 0.006)], 10), Matrix.Translation((-0.13, 0.12, 0.36)))
    pipes = cane.build("Spout", "bamboo", sharp=50)
    pipes.location = Vector((x, y, base))

    return [bowl, pipes, *water.basin(at, base)]


def bamboo():
    """Bamboo in groves along the fence: a few canes modelled, each with its leaves, and stood many times
    over."""
    rng = meshkit.rng(29)
    variants = foliage.bamboo_canes()
    # Groves: (from, to, how many canes, how far they stray from that line).
    groves = [
        ((-3.9, 6.18), (-1.75, 6.20), 13, 0.10), ((0.3, 6.22), (2.3, 6.20), 11, 0.10), ((5.3, 6.15), (6.15, 4.9), 8, 0.22),
        ((-6.27, 3.2), (-6.28, -0.4), 12, 0.05), ((-6.25, -4.6), (-5.4, -6.22), 9, 0.10),
    ]
    out, stood = [], []
    for (x0, y0), (x1, y1), count, stray in groves:
        for k in range(count):
            for _ in range(30):
                t = (k + rng.uniform(0.0, 1.0)) / count
                x, y = x0 + (x1 - x0) * t + rng.gauss(0, stray), y0 + (y1 - y0) * t + rng.gauss(0, stray)
                x, y = (max(-FENCE + 0.12, min(FENCE - 0.12, v)) for v in (x, y))
                if yard.moss(x, y) > 0.08 and all(math.hypot(x - a, y - b) > 0.11 for a, b in stood):
                    break
            stood.append((x, y))
            yaw, scale = rng.uniform(0, 2 * math.pi), rng.uniform(0.72, 1.05)
            cane, leaves = variants[rng.randrange(len(variants))]
            at = (x, y, yard.height(x, y) - 0.02)
            out.append(foliage.stand(cane, "Bamboo", at, yaw, scale))
            out.append(foliage.stand(leaves, "Bamboo leaves", at, yaw, scale))
    return out


def planting():
    """What grows in the moss, close together: clipped shrubs, azalea and red enkianthus and camellia in
    flower, tallest by the fence; ferns between them and in the shade; sedge towards the water."""
    rng = meshkit.rng(37)
    kinds = {
        "green": foliage.bushes("Azalea", foliage.AZALEA, 3, seed=37),
        "red": foliage.bushes("Enkianthus", foliage.FLAME, 2, seed=38, height=0.74),
        "flower": foliage.bushes("Camellia", foliage.CAMELLIA, 2, size=(0.44, 0.60), seed=39, height=0.92),
    }
    ferns = foliage.tufts("Fern", foliage.FERNS, 2, 9, (0.40, 0.62), (0.6, 1.5), 81)
    sedge = foliage.tufts("Sedge", foliage.SEDGE, 2, 5, (0.36, 0.52), (0.05, 0.45), 82)
    # What stands there already, and how much room it wants.
    taken = [(*MAPLE, 0.62), (*PINE, 0.40), (*LANTERN, 0.42), (*BASIN, 0.52), (BASIN[0] - 0.42, BASIN[1] + 0.18, 0.15), (4.95, 3.55, 0.45), (2.55, 5.95, 0.30), (-6.0, -5.75, 0.3)]
    taken += [(x, y, 0.34) for x, y in ROUND_POND]
    out = []
    shrubs = []
    for _ in range(9000):
        x, y = rng.uniform(-FENCE, FENCE), rng.uniform(-FENCE, FENCE)
        edge = yard.moss(x, y)
        wall = FENCE - max(abs(x), abs(y))
        if edge < 0.10 or len(shrubs) > 62:
            continue
        # Large where there is room, and by the fence; small at the edges.
        size = min(rng.uniform(0.24, 0.62), edge + 0.16)
        if wall < 0.7:
            size = max(size, min(0.42, edge + 0.22))
        # Between the lantern and the platform, nothing that hides it.
        if math.hypot(x - LANTERN[0], y - LANTERN[1]) < 0.9 and y < LANTERN[1]:
            size = min(size, 0.20)
        if any(math.hypot(x - a, y - b) < size * 0.92 + r for a, b, r in taken) or any(math.hypot(x - a, y - b) < (size + r) * 0.80 for a, b, r in shrubs):
            continue
        shrubs.append((x, y, size))
        kind = rng.choice(("green", "green", "green", "red", "flower") if size > 0.3 else ("green", "green", "red"))
        scale = (size * rng.uniform(0.92, 1.12), size * rng.uniform(0.92, 1.12), size * rng.uniform(0.85, 1.15))
        yaw = rng.uniform(0, 2 * math.pi)
        for mesh in kinds[kind][rng.randrange(len(kinds[kind]))]:
            out.append(foliage.stand(mesh, "Shrub", (x, y, yard.height(x, y) - 0.02), yaw, scale))

    def room(x, y):
        return (
            yard.moss(x, y) > 0.06
            and all(math.hypot(x - a, y - b) > r * 0.86 for a, b, r in shrubs)
            and all(math.hypot(x - a, y - b) > r * 0.80 for a, b, r in taken)
        )

    for x, y, gap in yard.scatter(rng, room, lambda x, y: rng.uniform(0.26, 0.46), 6000):
        near = -yard.pond(x, y)
        which = sedge if near < 0.35 or rng.random() < 0.22 else ferns
        size = gap * rng.uniform(1.5, 2.0)
        out.append(foliage.stand(which[rng.randrange(2)], "Low growth", (x, y, yard.height(x, y)), rng.uniform(0, 2 * math.pi), size))
    print(f"  {len(shrubs)} shrubs, {len(out) - 2 * len(shrubs)} ferns and sedges")
    return out


def fallen_leaves():
    """What the maple has let go: thickest on the moss under it, a few on the planks, and some on the pond. The
    gravel has been raked: hardly any there."""
    rng = meshkit.rng(47)
    places = []
    planks = DECK / 2
    while len(places) < 300:
        x, y = MAPLE[0] + rng.gauss(-0.2, 1.8), MAPLE[1] + rng.gauss(-0.1, 1.5)
        if max(abs(x), abs(y)) > FENCE - 0.2:
            continue
        wet = yard.pond(x, y)
        z = yard.height(x, y)
        tip = rng.uniform(0.05, 0.40)
        if yard.under(x, y, -0.12):
            # On the planks, not on the mats; and none on the edge of them.
            if not yard.under(x, y, 0.06) or max(abs(x), abs(y)) < 1.62 or rng.random() < 0.5:
                continue
            z = PLANKS
        elif wet > 0.0:
            if wet < 0.18:
                continue
            z, tip = yard.LEVEL, 0.0
        elif yard.sand(x, y) > 0.0 and rng.random() < 0.85:
            continue
        places.append(((x, y, z), rng.uniform(0.060, 0.105), tip))
    # And those that have drifted over the water.
    count = 0
    while count < 46:
        x, y = rng.uniform(-5.6, 2.2), rng.uniform(-5.4, 5.4)
        if yard.pond(x, y) > 0.2 and not yard.under(x, y, -0.05) and rng.random() < 0.25 + 0.75 * foliage.ramp(-3.0, 4.0, y):
            places.append(((x, y, yard.LEVEL), rng.uniform(0.055, 0.090), 0.0))
            count += 1
    return foliage.fallen(places)


def fence():
    """A bamboo fence round the garden: panels of upright canes between posts, under a rail. On the south side a
    gate takes one panel's place: a door between two taller posts, under a little roof."""
    panels, frame = Shape(), Shape()
    count = 7
    span = 2 * FENCE / count
    for side in range(4):

        def at(t, z, d=0.0, side=side):
            f = FENCE - d
            return ((t, f, z), (f, -t, z), (-t, -f, z), (-f, t, z))[side]

        for i in range(count):
            a, b = -FENCE + i * span, -FENCE + (i + 1) * span
            x, y, _ = at(a, 0)
            tall = 0.12
            if side == 2 and abs((a + b) / 2 + GATE) < 0.5:
                # The door, a hand's breadth nearer, and the taller posts and the bars across it.
                verts = [at(a + 0.06, GROUND + 0.04, 0.07), at(b - 0.06, GROUND + 0.04, 0.07), at(b - 0.06, GROUND + 1.62, 0.07), at(a + 0.06, GROUND + 1.62, 0.07)]
                panels.add(verts, [(0, 1, 2, 3)], [[(0, 0), (1, 0), (1, 1), (0, 1)]])
                for z in (0.22, 0.85, 1.50):
                    frame.add(*meshkit.tube([at(a, GROUND + z, 0.10), at(b, GROUND + z, 0.10)], [0.026, 0.026], 6, v_scale=0.96))
                for t in (a + 0.05, b - 0.05, (a + b) / 2):
                    top = GROUND + (1.62 if t == (a + b) / 2 else FENCE_HEIGHT + 0.46)
                    r = 0.024 if t == (a + b) / 2 else 0.062
                    frame.add(*meshkit.tube([at(t, GROUND - 0.1, 0.09), at(t, top, 0.09)], [r, r], 8, v_scale=0.96))
            else:
                verts = [at(a, GROUND), at(b, GROUND), at(b, GROUND + FENCE_HEIGHT), at(a, GROUND + FENCE_HEIGHT)]
                # Seen from inside: the scan's canes stand upright.
                panels.add(verts, [(0, 1, 2, 3)], [[(0, 0), (1, 0), (1, 1), (0, 1)]])
                # The rail along the top, and one low down.
                for z, r in ((FENCE_HEIGHT - 0.06, 0.03), (0.35, 0.022)):
                    frame.add(*meshkit.tube([at(a, GROUND + z, 0.035), at(b, GROUND + z, 0.035)], [r, r], 6, v_scale=0.96))
            frame.add(*meshkit.tube([(x, y, GROUND - 0.1), (x, y, GROUND + FENCE_HEIGHT + tall)], [0.045, 0.045], 8, v_scale=0.96))
    roof = []
    for lean in (-1, 1):
        slope = meshkit.rounded_box("Gate roof", (span + 0.55, 0.52, 0.045), (0, 0, 0), "timber", 0.008, 1)
        slope.rotation_euler = (-lean * 0.42, 0, 0)
        slope.location = (GATE, -FENCE + 0.09 + lean * 0.225, GROUND + FENCE_HEIGHT + 0.52)
        roof.append(slope)
    ridge = meshkit.rounded_box("Gate ridge", (span + 0.62, 0.10, 0.09), (GATE, -FENCE + 0.09, GROUND + FENCE_HEIGHT + 0.635), "timber", 0.012, 1)
    bpy.context.view_layer.update()
    for slope in roof:
        meshkit.apply_transform(slope)
    return [panels.build("Fence", "bamboo_fence", smooth=False), frame.build("Fence frame", "bamboo", sharp=50), meshkit.join([*roof, ridge], "Gate roof")]


def terrace():
    """What the garden stands on, seen only by who flies out over the fence: a kerb and a wall down into the
    cloud."""
    wall = Shape()
    a, b = FENCE + 0.02, FENCE + 0.32
    rows = [(a, GROUND + 0.01), (b, GROUND + 0.01), (b + 0.05, GROUND - 0.3), (b + 0.9, GROUND - 6.0)]
    for side in range(4):
        verts, faces, uvs = [], [], []
        run = 0.0
        for k, (d, z) in enumerate(rows):
            run += math.hypot(d - rows[k - 1][0], z - rows[k - 1][1]) if k else 0.0
            for t in (-d, d):
                verts.append(((t, d, z), (d, -t, z), (-t, -d, z), (-d, t, z))[side])
                uvs.append((t, run))
        for k in range(len(rows) - 1):
            faces.append((2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2))
        wall.add(verts, faces, [[uvs[k] for k in f] for f in faces])
    obj = wall.build("Terrace", "terrace", smooth=False)
    return obj


def build():
    """The whole garden, in an empty scene. Returns the cushion, which is a pattern for the
    client to lay out rather than a thing in its place."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    table()
    seat = cushion()
    mats()
    deck()
    gravel()
    moss()
    water.pond()
    water.stones(ROUND_POND)
    water.edging()
    water.lilies()
    water.growing()
    water.carp()
    rocks(rock_meshes())
    stepping_stones()
    lantern(LANTERN)
    basin(BASIN)
    foliage.maple((*MAPLE, yard.height(*MAPLE) - 0.03))
    foliage.pine((*PINE, yard.height(*PINE) - 0.02), 0.0, 1.0)
    bamboo()
    planting()
    fallen_leaves()
    fence()
    terrace()
    return seat


def export(path):
    bpy.ops.object.select_all(action="DESELECT")
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        export_yup=True,
        export_apply=True,
        export_tangents=True,
        # What the leaves carry of their crown (`foliage.py`).
        export_vertex_color="ACTIVE",
        export_materials="EXPORT",
        export_image_format="NONE",
        export_extras=False,
        export_cameras=False,
        export_lights=False,
        export_animations=False,
    )
    print(
        f"wrote {os.path.relpath(path, common.REPO)} ({os.path.getsize(path) // 1024} KiB, "
        f"{meshkit.triangles()} triangles in {len(bpy.data.meshes)} meshes, {len(bpy.data.objects)} objects)"
    )


def seats(cushion_object, count=2, distance=0.86):
    """For a picture: the cushion laid out as the client lays it for a game of two."""
    cushion_object.location = Vector((0, -distance, FLOOR))
    for i in range(1, count):
        a = 2 * math.pi * i / count
        meshkit.instance(cushion_object, "Cushion", (distance * math.sin(a), -distance * math.cos(a), FLOOR), a)


def run():
    build()
    export(common.output("environments", "garden.glb"))
