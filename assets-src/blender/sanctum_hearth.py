"""The sanctum's hearth: a great fireplace built into the north wall, across the table from the
player, and the fire in it, which is no fire of wood.

A breast of the walls' ashlar stands out from the wall, its opening a low pointed arch over a
raised hearth of one step; a moulded arch round the opening and a column engaged at either side
of it, a mantel on them with candles, and a hood that draws in to the wall as it climbs. Over the
arch an eye is carved, its feelers let down on either hand, as on the pedestal
(`sanctum_stone.py`). In the opening a firebox of sooty stone goes back through the wall, iron dogs
stand in it, and on them logs that the fire has charred and does not eat.

The fire is a flame material (`shading = "flame"`, the client's `flame.rs`), which the client
moves: its tongues say how high on the fire each point is and which tongue it is of (`tongues`).
A lamp of `assets/environments/sanctum.toml` is its light in the room.

Here x is along the wall to the player's right, y into the wall (0 its face, less than 0 the room)
and z up from the room's floor; `build` stands it in its place."""

import math

from mathutils import Matrix, Vector, noise

import meshkit
import sanctum_stone
from meshkit import Shape

# The breast: half its width, how far it stands out, and how high the mantel is laid on it.
HALF_WIDTH, OUT, MANTEL = 1.16, 0.34, 1.80
# The opening: half its width, where its arch springs and how high that rises, over the hearth's
# top, which is higher than the mist lies.
HALF_OPENING, SPRINGS, RISE = 0.70, 0.98, 0.44
HEARTH = 0.30
# How far into the wall the firebox goes, and how much of its width is left at its back.
DEPTH, NARROWS = 0.50, 0.78
# How far the hearth's step comes into the room.
STEP = 0.84


def arch(x):
    """How high the opening is, `x` from its middle: half round, and drawn up to a low point."""
    t = min(abs(x) / HALF_OPENING, 1.0)
    return SPRINGS + RISE * (0.62 * math.sqrt(1.0 - t * t) + 0.38 * (1.0 - t))


def opening(wider=0.0, sill=HEARTH - 0.02, steps=20):
    """The opening's outline (x, z), anticlockwise from its left foot, `wider` all round."""
    out = [(-HALF_OPENING - wider, sill), (HALF_OPENING + wider, sill)]
    for i in range(steps + 1):
        x = HALF_OPENING * math.cos(math.pi * i / steps)
        out.append((x * (1.0 + wider / HALF_OPENING), arch(x) + wider * math.sin(math.pi * i / steps)))
    return out


def stone(name, size, at, radius=0.012, segments=2, material="rib"):
    return meshkit.rounded_box(name, size, at, material, radius, segments)


def breast():
    """The masonry round the opening, its face and its sides, open behind, against the wall."""
    import bmesh

    bm = bmesh.new()
    outside = [(-HALF_WIDTH, 0.0), (HALF_WIDTH, 0.0), (HALF_WIDTH, MANTEL), (-HALF_WIDTH, MANTEL)]
    edges = []
    for loop in (outside, opening()):
        verts = [bm.verts.new((x, -OUT, z)) for x, z in loop]
        edges += [bm.edges.new((verts[i], verts[(i + 1) % len(verts)])) for i in range(len(verts))]
    bmesh.ops.triangle_fill(bm, use_beauty=True, use_dissolve=False, edges=edges)
    for f in bm.faces:
        f.normal_update()
        if f.normal.y > 0:
            f.normal_flip()
    # The face, drawn back to the wall: its sides, and the opening's.
    rim = bmesh.ops.extrude_edge_only(bm, edges=[e for e in bm.edges if len(e.link_faces) == 1])
    for v in rim["geom"]:
        if isinstance(v, bmesh.types.BMVert):
            v.co.y = 0.01
    obj = meshkit.from_bmesh(bm, "Hearth breast", "wall", smooth=False)
    meshkit.triangulate(obj)
    return meshkit.box_uv(obj, 1.0)


def mouldings():
    """What is cut finer than the walls: the arch round the opening, the columns beside it, the
    hearth's step and the mantel."""
    shape = Shape()
    face = -OUT
    # The arch: a roll at the opening's edge and a lesser one outside it, down to the hearth.
    for wider, thick, stands in ((0.035, 0.050, 0.012), (0.120, 0.022, 0.004)):
        line = opening(wider)
        points = [(line[1][0], face - stands, HEARTH - 0.05)] + [(x, face - stands, z) for x, z in line[2:]] + [(line[0][0], face - stands, HEARTH - 0.05)]
        shape.add(*meshkit.tube(points, [thick] * len(points), 8, v_scale=1.0, cap_end=False))
    # The columns: a base on the hearth, a shaft, and a capital under the mantel.
    r, foot, top = 0.075, HEARTH - 0.02, MANTEL + 0.01
    profile = [
        (r + 0.050, foot), (r + 0.050, foot + 0.09), (r + 0.030, foot + 0.12), (r + 0.036, foot + 0.15), (r + 0.010, foot + 0.18),
        (r, foot + 0.21), (r, top - 0.30), (r + 0.018, top - 0.285), (r + 0.018, top - 0.265), (r + 0.004, top - 0.25),
        (r + 0.020, top - 0.16), (r + 0.060, top - 0.09), (r + 0.064, top - 0.02), (r + 0.064, top),
    ]  # fmt: skip
    for hand in (-1, 1):
        shape.add(*meshkit.lathe(profile, 16), Matrix.Translation((hand * 0.985, face - 0.02, 0.0)))
    obj = shape.build("Hearth mouldings", "rib", sharp=50)
    meshkit.box_uv(obj, 1.0)
    # The hearth's step, its top laid over it, and the mantel over a course that carries it out.
    wide, deep = 2 * HALF_WIDTH, STEP
    parts = [
        obj,
        stone("Step", (wide + 0.10, deep - 0.05, HEARTH - 0.07), (0, -(deep - 0.05) / 2, (HEARTH - 0.07) / 2)),
        stone("Hearthstone", (wide + 0.20, deep + 0.02, 0.08), (0, -deep / 2, HEARTH - 0.04), 0.022, 3),
        stone("Course", (wide + 0.08, OUT + 0.13, 0.07), (0, -(OUT + 0.13) / 2 + 0.01, MANTEL + 0.035), 0.016),
        stone("Mantel", (wide + 0.24, OUT + 0.23, 0.09), (0, -(OUT + 0.23) / 2 + 0.01, MANTEL + 0.110), 0.022, 3),
    ]
    return meshkit.join(parts, "Hearth mouldings")


def hood():
    """Over the mantel, the smoke's way up: it draws in to the wall as it climbs."""
    shape = Shape()
    rings = []
    for z, half, out in ((MANTEL + 0.12, 0.98, 0.32), (MANTEL + 0.30, 0.95, 0.31), (MANTEL + 1.10, 0.70, 0.20), (MANTEL + 2.30, 0.46, 0.09), (MANTEL + 2.95, 0.40, -0.03)):
        rings.append([(half, 0.03, z), (half, -out, z), (-half, -out, z), (-half, 0.03, z)])
    verts = [p for ring in rings for p in ring]
    faces = []
    for i in range(len(rings) - 1):
        for s in range(3):
            faces.append((i * 4 + s + 1, i * 4 + s, (i + 1) * 4 + s, (i + 1) * 4 + s + 1))
    shape.add(verts, faces)
    obj = shape.build("Hearth hood", "wall", smooth=False)
    return meshkit.box_uv(obj, 1.0)


def firebox():
    """The inside, going back through the wall and drawn in towards its back, black with soot."""
    shape = Shape()
    line = [(x, z if i > 1 else HEARTH + 0.006) for i, (x, z) in enumerate(opening(0.012))]
    n = len(line)
    front, back = -OUT + 0.05, DEPTH
    verts = [(x, front, z) for x, z in line] + [(x, 0.0, z) for x, z in line]
    verts += [(x * NARROWS, back, HEARTH + 0.006 + (z - HEARTH - 0.006) * 0.94) for x, z in line]
    faces = []
    for ring in range(2):
        for i in range(n):
            j = (i + 1) % n
            a, b = ring * n, (ring + 1) * n
            # Looking in.
            faces.append((a + i, a + j, b + j, b + i))
    middle = len(verts)
    verts.append((0.0, back, HEARTH + 0.5))
    faces += [(2 * n + i, 2 * n + (i + 1) % n, middle) for i in range(n)]
    shape.add(verts, faces)
    obj = shape.build("Firebox", "soot", smooth=True, sharp=40)
    meshkit.box_uv(obj, 1.0)
    # The masonry behind it, never seen: it keeps the moon out, which shines on the wall's far side.
    return [obj, stone("Chimney", (1.9, 0.20, 1.7), (0, DEPTH + 0.14, 0.86), 0.0, 1, "soot")]


def carving():
    """Over the arch, a lidded eye, and the feelers that hang from it across the stone."""
    shape = Shape()
    face, z = -OUT, 1.615
    sanctum_stone.ball(shape, (0, face, z), (0.120, 0.055, 0.078), 20, 10)
    turn = Vector((0, -1, 0)).to_track_quat("Z", "Y").to_matrix().to_4x4()
    ring = meshkit.lathe([(0.042, -0.010), (0.046, 0.004), (0.041, 0.011), (0.034, 0.006), (0.031, -0.006)], 28)
    shape.add(ring[0], ring[1], None, Matrix.Translation((0, face - 0.043, z)) @ turn)
    sanctum_stone.ball(shape, (0, face - 0.047, z), (0.008, 0.009, 0.036), 8, 6)
    for up in (-1, 1):
        points, sizes = [], []
        for i in range(11):
            t = i / 10
            lift = math.sin(math.pi * t)
            points.append((-0.175 + 0.35 * t, face - 0.004 - 0.040 * lift, z + up * 0.082 * lift**0.9))
            sizes.append(0.009 + 0.014 * lift)
        sanctum_stone.limb(shape, points, sizes, 3, 8, wrinkle=0.0)
    # Three feelers on either hand: along under the mantel, over the arch, and down beside it.
    lines = [
        ([(0.17, 1.63), (0.30, 1.70), (0.46, 1.71), (0.62, 1.66), (0.74, 1.68), (0.82, 1.735), (0.79, 1.765), (0.755, 1.745)], 0.034),
        ([(0.16, 1.60), (0.29, 1.60), (0.43, 1.56), (0.56, 1.50), (0.68, 1.51), (0.755, 1.575), (0.72, 1.625), (0.672, 1.600)], 0.040),
        ([(0.36, 1.575), (0.52, 1.47), (0.655, 1.36), (0.775, 1.22), (0.845, 1.05), (0.835, 0.90), (0.795, 0.845), (0.775, 0.895)], 0.036),
    ]
    for hand in (-1, 1):
        for k, (points, thick) in enumerate(lines):
            # The right hand's are not quite the left's.
            sway = 0.010 * hand * (k - 1)
            at = [(hand * x, face - 0.006, h + sway * math.sin(9.0 * x)) for x, h in points]
            sizes = [thick * (1.0 - 0.74 * i / (len(at) - 1)) for i in range(len(at))]
            frames = sanctum_stone.limb(shape, at, sizes, 5, 9)
            for i in range(3, len(frames) - 8, 2):
                p, _, _, way, r = frames[i]
                look = (Vector((0, -1, 0)) + way.cross(Vector((0, 1, 0))) * 0.35 * (1 if i % 4 == 1 else -1)).normalized()
                sanctum_stone.stud(shape, p + look * r * 0.92, look, r * 0.40, 7)
    obj = shape.build("Hearth carving", "carved", sharp=48)
    return meshkit.box_uv(obj, 1.0)


def dogs():
    """Two fire dogs of iron, a bar across behind them, and a low basket's rail in front."""
    iron = Shape()
    floor = HEARTH
    for hand in (-1, 1):
        x = hand * 0.40
        # An upright on two splayed feet with a ball on it, and the bar that the logs lie on.
        for foot in (-0.09, 0.09):
            iron.add(*meshkit.tube([(x + foot, -0.27, floor), (x + foot * 0.5, -0.255, floor + 0.075), (x, -0.25, floor + 0.12)], [0.015, 0.014, 0.017], 6, v_scale=1.0))
        iron.add(*meshkit.lathe([(0.017, floor + 0.10), (0.014, floor + 0.30), (0.024, floor + 0.315), (0.014, floor + 0.33), (0.026, floor + 0.355), (0.030, floor + 0.378), (0.020, floor + 0.402), (0.0, floor + 0.410)], 10), Matrix.Translation((x, -0.25, 0.0)))
        iron.add(*meshkit.tube([(x, -0.25, floor + 0.115), (x, 0.24, floor + 0.115), (x, 0.26, floor)], [0.014, 0.014, 0.014], 6, v_scale=1.0))
    for z in (0.135, 0.205):
        iron.add(*meshkit.tube([(-0.40, -0.25, floor + z), (0.40, -0.25, floor + z)], [0.009, 0.009], 6, v_scale=1.0))
    return iron.build("Fire dogs", "iron", sharp=50)


def log(shape, a, b, radius, seed, sides=11, steps=14):
    """A log from a to b, burnt uneven, its ends rough."""
    a, b = Vector(a), Vector(b)
    points, radii = [], []
    for i in range(steps + 1):
        t = i / steps
        p = a.lerp(b, t)
        bend = noise.noise_vector(Vector((seed * 7.3, t * 1.7, 0.0))) * 0.022
        points.append(tuple(p + bend))
        radii.append(radius * (1.0 + 0.16 * noise.noise(Vector((t * 5.0, seed * 3.1, 1.0)))) * (0.90 if i in (0, steps) else 1.0))
    verts, faces, uvs = meshkit.tube(points, radii, sides, v_scale=0.5)
    # Checked and split, as charcoal is.
    out = []
    for i, v in enumerate(verts[:-1]):
        p = Vector(points[i // sides])
        d = Vector(v) - p
        s = i % sides
        split = 0.10 * noise.noise(Vector((s * 1.9, (i // sides) * 0.8, seed * 5.0))) - (0.10 if (s + (i // sides) // 3) % 4 == 0 else 0.0)
        out.append(tuple(p + d * (1.0 + split)))
    out.append(verts[-1])
    # The other end, closed too.
    out.append(points[0])
    near = [((s + 1) % sides, s, len(out) - 1) for s in range(sides)]
    shape.add(out, faces + near, uvs + [[(0.6, 0.4), (0.4, 0.4), (0.5, 0.6)]] * sides)


# A rough block: its corners, and its sides looking out.
CORNERS = [(-1, -1, -1), (1, -1, -1), (1, 1, -1), (-1, 1, -1), (-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)]
SIDES = [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]


def logs():
    """Logs laid across the dogs, charred black, and the embers under them."""
    shape = Shape()
    z = HEARTH + 0.13
    for i, (a, b, r) in enumerate(
        (
            ((-0.53, -0.13, z + 0.055), (0.50, -0.16, z + 0.060), 0.062),
            ((-0.49, 0.06, z + 0.070), (0.53, 0.03, z + 0.066), 0.073),
            ((-0.45, -0.07, z + 0.165), (0.41, 0.01, z + 0.180), 0.056),
            ((-0.32, 0.13, z + 0.120), (0.26, -0.21, z + 0.225), 0.044),
        )
    ):
        log(shape, a, b, r, i + 1)
    char = shape.build("Hearth logs", "char", sharp=60)
    bed = Shape()
    outline = [(x, y * 0.42) for x, y in meshkit.blob_outline(meshkit.rng(17), 0.52, 0.10, 34)]
    heap = meshkit.mound(outline, 0.115, 7, rng=meshkit.rng(18), roughness=0.34, skirt=0.004)
    bed.add(*heap, Matrix.Translation((0.0, 0.0, HEARTH + 0.008)))
    # Lumps of char over them, dark, the glow between.
    lumps = Shape()
    rng = meshkit.rng(23)
    for _ in range(340):
        a, far = rng.uniform(0, 2 * math.pi), math.sqrt(rng.random())
        x, y = 0.55 * far * math.cos(a), 0.235 * far * math.sin(a)
        size = rng.uniform(0.014, 0.034) * (1.0 - 0.30 * far)
        turn = Matrix.Rotation(rng.uniform(0, math.pi), 4, Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(-1, 1))).normalized())
        corners = [Vector((sx * rng.uniform(0.7, 1.2), sy * rng.uniform(0.6, 1.0), sz * rng.uniform(0.5, 0.9))) * size for sx, sy, sz in CORNERS]
        at = Matrix.Translation((x, y, HEARTH + 0.012 + 0.105 * (1.0 - far * far) ** 1.5)) @ turn
        uvs = [[(0.0, 0.0), (0.05, 0.0), (0.05, 0.05), (0.0, 0.05)]] * 6
        lumps.add([tuple(c) for c in corners], SIDES, uvs, at)
    return [char, bed.build("Hearth embers", "embers", sharp=25), lumps.build("Hearth cinders", "char", smooth=False)]


def tongue(shape, said, root, height, width, who, tallest, rng, sides=12, rings=18):
    """One tongue of the fire, standing at `root`: full low down, drawn out to a point, and turned
    a little on itself. `said` is told of each vertex which tongue it is of and how far up it."""
    base = len(shape.verts)
    lean = rng.uniform(-0.10, 0.10), rng.uniform(-0.05, 0.05)
    phase, twist = rng.uniform(0, 2 * math.pi), rng.uniform(-1.4, 1.4)
    verts, uv = [], []
    for i in range(rings + 1):
        t = i / rings
        # Its girth: from a narrow foot to its widest a quarter of the way up, then away to nothing.
        girth = width * (0.42 + 0.58 * math.sin(math.pi * min(t / 0.26, 1.0) / 2)) * (1.0 - max(t - 0.14, 0.0) / 0.86) ** 1.25
        swing = 0.055 * height * math.sin(phase + 4.2 * t) * t
        cx, cy = root[0] + lean[0] * height * t * t + swing, root[1] + lean[1] * height * t * t
        for s in range(sides):
            a = 2 * math.pi * s / sides + twist * t
            # Not round: a blade, broader along the wall.
            verts.append((cx + girth * math.cos(a), cy + 0.72 * girth * math.sin(a), root[2] + height * t))
            uv.append((s / sides, (root[2] + height * t) / tallest))
            said.append((who, t))
    faces, uvs = [], []
    for i in range(rings):
        for s in range(sides):
            n = (s + 1) % sides
            f = (i * sides + s, i * sides + n, (i + 1) * sides + n, (i + 1) * sides + s)
            faces.append(f)
            st = [uv[k] for k in f]
            if n == 0:
                # Once round: its last corner is at 1, not back at 0.
                st[1], st[2] = (1.0, st[1][1]), (1.0, st[2][1])
            # The file has a texture's v upside down.
            uvs.append([(u, 1.0 - v) for u, v in st])
    shape.add(verts, faces, uvs)
    assert len(shape.verts) == base + len(verts)


def fire():
    """The fire's tongues, its origin the hearth under it: the client leans each by how high over
    that it stands."""
    rng = meshkit.rng(29)
    shape, said = Shape(), []
    tongues = [
        (0.00, 0.02, 0.92, 0.165), (-0.17, 0.02, 0.76, 0.150), (0.18, 0.04, 0.82, 0.150), (-0.32, 0.03, 0.56, 0.125),
        (0.33, 0.01, 0.60, 0.125), (-0.09, -0.10, 0.62, 0.115), (0.10, -0.11, 0.54, 0.115), (-0.25, -0.10, 0.42, 0.100),
        (0.26, -0.10, 0.46, 0.100), (-0.43, -0.01, 0.34, 0.085), (0.44, 0.01, 0.38, 0.085), (0.02, -0.17, 0.36, 0.085),
        (-0.36, -0.15, 0.26, 0.070), (0.37, -0.15, 0.28, 0.070),
    ]  # fmt: skip
    tallest = max(h for _, _, h, _ in tongues) + 0.10
    for k, (x, y, height, width) in enumerate(tongues):
        # From among the embers, so each comes up between the logs.
        tongue(shape, said, (x, y, 0.10), height, width, (k + 0.5) / len(tongues), tallest, rng)
    obj = shape.build("Hearth fire", "witchfire", sharp=None)
    sanctum_stone.grown(obj, said)
    obj.location = Vector((0.0, 0.0, HEARTH))
    return obj


def build(wall, floor, candle):
    """The whole hearth, in the wall `wall` metres north of the room's middle, on a floor `floor`
    high; `candle` stands one on the mantel (`sanctum.candle`)."""
    wax, flame = Shape(), Shape()
    for x, y, tall, thick in ((-1.02, -0.36, 0.21, 0.030), (-0.90, -0.42, 0.13, 0.026), (-0.79, -0.35, 0.08, 0.028), (0.86, -0.40, 0.17, 0.028), (0.99, -0.35, 0.10, 0.030)):
        candle(wax, flame, (x, y, MANTEL + 0.153), tall, thick)
    parts = [
        breast(), mouldings(), hood(), *firebox(), carving(), dogs(), *logs(), fire(),
        wax.build("Mantel candles", "wax", sharp=60), flame.build("Mantel flames", "flame"),
    ]  # fmt: skip
    for obj in parts:
        obj.location += Vector((0.0, wall, floor))
    return parts
