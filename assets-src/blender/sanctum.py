"""The sanctum (`environments/sanctum.glb`): a place to play in at night, modelled here and
exported whole, as the garden is.

The table top is at height 0 with the table's middle at the origin, as the client's boards expect,
and everything is in metres. In Blender's axes x is to the player's right, y away from the player
and z up; the exporter turns them to the client's.

What stands where (the player looks along +y, north):

- a round table of dark oak on a pedestal, on a round dais of one step, a stool for each seat
  (one in the file, `Stool`, which the client lays out); and, where a game's look asks for it, in
  place of them a pedestal of stone as large as the board and seats of stone (`Pedestal` and
  `Seat`, `sanctum_stone.py`), which the client draws instead;
- over it, high under the vault, a ring of candles hung on chains: the light the board lies in;
- a square room of ashlar under one groin vault, its ribs springing from a column in each
  corner, a boss where they cross;
- in the west wall, high up, a window of two lancets and a round light above them, leaded in
  diamonds, which the moon shines through onto the floor beside the dais; a single lancet in the
  east wall, lit faintly from outside;
- a great fireplace built into the north wall, across the table from the player, a fire of no
  natural color in it (`sanctum_hearth.py`);
- shelves of old books along the north, east and south walls, and in the south wall, behind the
  player, a great arched door of planks bound in iron;
- an iron candlestick at each corner of the dais, a brazier of coals on each side of the hearth,
  and a stone tomb under the west window with candles and old books on it (`sanctum_books.py`);
- mist lying low over the floor, in two layers that drift apart, and the moonlight seen in the
  air under the window.

Each part's material slot is named for a material in `assets/environments/sanctum.toml`, which
the client and the pipeline's light (`sanctum_light.py`) both read. The file is exported with no
materials of its own."""

import math
import os

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

import common
import meshkit
import sanctum_books
import sanctum_hearth
import sanctum_stone
from meshkit import Shape

# Heights: the table top is 0; the dais the table stands on, and the floor round it.
DAIS = -0.76
FLOOR = -0.92
DAIS_RADIUS = 2.15
# The room: its half width inside, its walls' thickness, where the vault springs, and the vault's
# radius (a semicircle across the room). The roof over it all keeps the moon out but at the
# window.
HALF = 4.6
WALL = 0.6
SPRING = FLOOR + 3.3
CROWN = SPRING + HALF
ROOF = CROWN + 0.6
# The ring of candles: how high its middle hangs over the table.
RING = 3.4
TABLE_RADIUS = 0.98
# The candles on the tomb: how far out from its middle each stands, how far north, and how tall it is.
TOMB_CANDLES = [(-0.20, -0.24, 0.27), (-0.27, -0.34, 0.18), (0.12, -0.86, 0.15), (0.02, -0.95, 0.22), (-0.24, 0.24, 0.23), (0.20, 0.47, 0.13), (0.13, 0.57, 0.20), (0.24, 0.62, 0.08)]


def blender(v):
    """A point in the client's axes (y up, z towards the player) in Blender's (z up)."""
    return Vector((v[0], -v[2], v[1]))


def moon_from(env):
    return blender(env["sun"]["from"]).normalized()


# --- the floor, the dais and the room ---------------------------------------------------------


def floor():
    edge = HALF + WALL
    shape = Shape()
    verts = [(-edge, -edge, FLOOR), (edge, -edge, FLOOR), (edge, edge, FLOOR), (-edge, edge, FLOOR)]
    shape.add(verts, [(0, 1, 2, 3)], [[(x, y) for x, y, _ in verts]])
    return shape.build("Floor", "floor", smooth=False)


def floor_round():
    """The same floor with a round opening in the middle, for a game's own piece built into it in place of the
    dais, which reaches a little further (`[pedestal.inlay]` of `assets/environments/sanctum.toml`)."""
    edge, r, steps = HALF + WALL, 2.6, 96
    turn = [2.0 * math.pi * i / steps for i in range(steps)]
    ring = [(r * math.cos(a), r * math.sin(a)) for a in turn]
    # Each place of the ring joined to where the way out from it meets the walls.
    far = [(x * edge / max(abs(x), abs(y)), y * edge / max(abs(x), abs(y))) for x, y in ring]
    verts = [(x, y, FLOOR) for x, y in ring + far]
    faces = [(i, i + steps, (i + 1) % steps + steps, (i + 1) % steps) for i in range(steps)]
    shape = Shape()
    shape.add(verts, faces, [[verts[i][:2] for i in face] for face in faces])
    return shape.build("Floor round", "floor", smooth=False)


def dais():
    """One step up, round, its edge worn round."""
    r = DAIS_RADIUS
    # Profiles go round anticlockwise (out along the bottom, up, in along the top), so their
    # faces look out.
    profile = [(r, FLOOR - 0.01), (r, DAIS - 0.04), (r - 0.01, DAIS - 0.01), (r - 0.04, DAIS), (0.0, DAIS)]
    shape = Shape()
    shape.add(*meshkit.lathe(profile, 96))
    obj = shape.build("Dais", "dais", sharp=50)
    return meshkit.box_uv(obj, 1.0)


def wall_outline():
    """A wall's outline in its own plane (s along it, z up): square to the roof, the vault's
    edge being behind it."""
    return [(-HALF - WALL, FLOOR), (HALF + WALL, FLOOR), (HALF + WALL, ROOF), (-HALF - WALL, ROOF)]


def lancet(s, width, sill, shoulder, steps=10):
    """A pointed window: straight sides to `shoulder`, then two arcs meeting at a point (an
    equilateral arch). Anticlockwise, in the wall's plane."""
    half = width / 2.0
    out = [(s - half, sill), (s + half, sill), (s + half, shoulder)]
    for i in range(1, steps):
        a = math.radians(60.0) * i / steps
        out.append((s - half + width * math.cos(a), shoulder + width * math.sin(a)))
    out.append((s, shoulder + width * math.sin(math.radians(60.0))))
    for i in range(steps - 1, 0, -1):
        a = math.radians(60.0) * i / steps
        out.append((s + half - width * math.cos(a), shoulder + width * math.sin(a)))
    out.append((s - half, shoulder))
    return out


def roundel(s, z, radius, steps=24):
    return [(s + radius * math.cos(2 * math.pi * i / steps), z + radius * math.sin(2 * math.pi * i / steps)) for i in range(steps)]


# The windows, in each wall's plane (s along the wall from the room's left as one faces it).
WEST_WINDOWS = [
    lancet(-0.4, 0.6, SPRING + 0.35, SPRING + 2.2),
    lancet(0.4, 0.6, SPRING + 0.35, SPRING + 2.2),
    roundel(0.0, SPRING + 3.25, 0.3),
]
EAST_WINDOWS = [lancet(0.0, 0.62, SPRING + 0.7, SPRING + 2.4)]


def hearth_opening():
    """The hole in the north wall that the hearth's firebox goes back through, a little wider than
    it."""
    return [(x, FLOOR + z) for x, z in sanctum_hearth.opening(0.04, sanctum_hearth.HEARTH - 0.05)]


def to_world(wall, s, z, depth=0.0):
    """A point of a wall's plane in the room: `depth` metres into the wall from its inside face."""
    if wall == "north":
        return Vector((s, HALF + depth, z))
    if wall == "south":
        return Vector((-s, -HALF - depth, z))
    if wall == "east":
        return Vector((HALF + depth, -s, z))
    return Vector((-HALF - depth, s, z))


def wall(name, side, holes=()):
    """A wall, `WALL` thick, with windows through it."""
    bm = bmesh.new()
    loops = [wall_outline()] + list(holes)
    edges = []
    for loop in loops:
        verts = [bm.verts.new(to_world(side, s, z)) for s, z in loop]
        for i in range(len(verts)):
            edges.append(bm.edges.new((verts[i], verts[(i + 1) % len(verts)])))
    bmesh.ops.triangle_fill(bm, use_beauty=True, use_dissolve=False, edges=edges)
    # Facing into the room.
    inward = -to_world(side, 0.0, 0.0, 1.0) + to_world(side, 0.0, 0.0, 0.0)
    inward.z = 0.0
    for f in bm.faces:
        f.normal_update()
        if f.normal.dot(inward) < 0:
            f.normal_flip()
    obj = meshkit.from_bmesh(bm, name, "wall", smooth=False)
    meshkit.apply_modifier(obj, "SOLIDIFY", thickness=WALL, offset=-1.0, use_rim=True, use_even_offset=True)
    meshkit.triangulate(obj)
    return meshkit.box_uv(obj, 1.0)


def walls():
    return [
        wall("West wall", "west", WEST_WINDOWS),
        wall("East wall", "east", EAST_WINDOWS),
        wall("North wall", "north", [hearth_opening()]),
        wall("South wall", "south"),
    ]


def roof():
    """Over the vault, unseen: what keeps the moon off all but the window's light."""
    edge = HALF + WALL
    return meshkit.rounded_box("Roof", (2 * edge, 2 * edge, 0.3), (0, 0, ROOF + 0.15), "vault", 0.0, 1)


def vault_height(x, y):
    """The groin vault's underside: two barrels across the room, each a semicircle, meeting along
    the diagonals."""
    a = HALF
    return SPRING + max(math.sqrt(max(a * a - y * y, 0.0)), math.sqrt(max(a * a - x * x, 0.0)))


def vault():
    """Four curved triangles, each a quarter of one barrel, between the diagonals: mapped along
    the barrel and round it, in metres, so the courses of stone run true."""
    n, m = 28, 28
    shape = Shape()
    a = HALF
    for quarter in range(4):
        turn = Matrix.Rotation(math.pi / 2 * quarter, 4, "Z")
        verts, uvs_at = [], []
        for i in range(n + 1):
            t = a * i / n  # along the barrel, from the crown to the wall
            for j in range(m + 1):
                s = -t + 2 * t * j / m if t > 0 else 0.0
                p = Vector((t, s, SPRING + math.sqrt(max(a * a - s * s, 0.0))))
                verts.append(tuple(turn @ p))
                uvs_at.append((t, a * math.asin(max(-1.0, min(1.0, s / a)))))
        faces, uvs = [], []
        for i in range(n):
            for j in range(m):
                p0, p1 = i * (m + 1) + j, i * (m + 1) + j + 1
                p2, p3 = (i + 1) * (m + 1) + j + 1, (i + 1) * (m + 1) + j
                # Facing down, into the room.
                f = (p0, p1, p2, p3)
                faces.append(f)
                uvs.append([uvs_at[k] for k in f])
        shape.add(verts, faces, uvs)
    obj = shape.build("Vault", "vault", sharp=30)
    meshkit.apply_modifier(obj, "WELD", merge_threshold=0.002)
    return obj


def ribs():
    """The diagonal ribs where the barrels meet, an arch against each wall, and a boss at the
    crown."""
    shape = Shape()
    steps = 40
    for sign in (1, -1):
        pts, radii = [], []
        for i in range(steps + 1):
            t = -HALF + 2 * HALF * i / steps
            pts.append((t, sign * t, SPRING + math.sqrt(max(HALF * HALF - t * t, 0.0)) - 0.06))
            radii.append(0.12)
        shape.add(*meshkit.tube(pts, radii, 6, v_scale=1.0, cap_end=False))
    for side in ("north", "south", "east", "west"):
        pts = []
        for i in range(steps + 1):
            s = -HALF + 2 * HALF * i / steps
            pts.append(tuple(to_world(side, s, SPRING + math.sqrt(max(HALF * HALF - s * s, 0.0)) - 0.05, -0.08)))
        shape.add(*meshkit.tube(pts, [0.14] * len(pts), 6, v_scale=1.0, cap_end=False))
    obj = shape.build("Ribs", "rib", sharp=50)
    boss = Shape()
    boss.add(*meshkit.lathe([(0.0, -0.26), (0.16, -0.24), (0.27, -0.14), (0.30, 0.0), (0.0, 0.0)], 16))
    b = boss.build("Boss", "rib", sharp=50)
    meshkit.box_uv(b, 1.0)
    b.location = Vector((0, 0, CROWN))
    return [obj, b]


def columns():
    """A column in each corner, the ribs springing from its capital."""
    shape = Shape()
    r = 0.27
    profile = [
        (0.0, FLOOR),
        (r + 0.12, FLOOR),
        (r + 0.12, FLOOR + 0.18),
        (r + 0.05, FLOOR + 0.24),
        (r + 0.03, FLOOR + 0.30),
        (r, FLOOR + 0.34),
        (r, SPRING - 0.42),
        (r + 0.03, SPRING - 0.38),
        (r + 0.02, SPRING - 0.33),
        (r + 0.10, SPRING - 0.18),
        (r + 0.16, SPRING - 0.12),
        (r + 0.16, SPRING + 0.02),
        (0.0, SPRING + 0.02),
    ]
    one = meshkit.lathe(profile, 16)
    inset = HALF - 0.22
    for sx in (-1, 1):
        for sy in (-1, 1):
            shape.add(*one, Matrix.Translation((sx * inset, sy * inset, 0.0)))
    obj = shape.build("Columns", "wall", sharp=40)
    return meshkit.box_uv(obj, 1.0)


# --- the table and the stools -----------------------------------------------------------------


def table():
    """Round and heavy: a thick top with a moulded edge, an apron under it, a turned pedestal on
    four feet."""
    r = TABLE_RADIUS
    shape = Shape()
    shape.add(
        *meshkit.lathe(
            [(0.0, -0.068), (r - 0.03, -0.068), (r - 0.012, -0.06), (r, -0.045), (r + 0.006, -0.025), (r, -0.008), (r - 0.02, 0.0), (0.0, 0.0)],
            128,
        )
    )
    shape.add(*meshkit.lathe([(r - 0.29, -0.068), (r - 0.29, -0.15), (r - 0.25, -0.15), (r - 0.25, -0.068)], 96))
    foot = DAIS + 0.14
    shape.add(
        *meshkit.lathe(
            [
                (0.0, foot),
                (0.24, foot),
                (0.15, foot + 0.02),
                (0.19, -0.56),
                (0.16, -0.52),
                (0.11, -0.44),
                (0.12, -0.34),
                (0.15, -0.26),
                (0.13, -0.18),
                (0.17, -0.13),
                (0.30, -0.10),
                (0.30, -0.068),
                (0.0, -0.068),
            ],
            32,
        )
    )
    obj = shape.build("Table", "table", sharp=55)
    meshkit.box_uv(obj, 1.0, detail=True)
    feet = []
    for k in range(4):
        a = math.pi / 4 + k * math.pi / 2
        # They stop short of the middle, under the pedestal, clear of one another.
        f = meshkit.rounded_box("Foot", (0.56, 0.13, 0.12), (0.0, 0.0, 0.0), "table", 0.02, 2, detail=True)
        f.location = Vector((0.36 * math.cos(a), 0.36 * math.sin(a), DAIS + 0.06))
        f.rotation_euler = (0, 0, a)
        meshkit.apply_transform(f)
        feet.append(f)
    meshkit.box_uv(meshkit.join(feet, "Feet"), 1.0, detail=True)
    return obj


def stool():
    """A stool for a seat: a round seat on four splayed legs, standing on z = 0 about the origin;
    the client lays one out for each seat."""
    seat_h = 0.47
    shape = Shape()
    shape.add(
        *meshkit.lathe(
            [(0.0, seat_h - 0.045), (0.19, seat_h - 0.045), (0.205, seat_h - 0.035), (0.205, seat_h - 0.01), (0.19, seat_h), (0.0, seat_h)],
            32,
        )
    )
    for k in range(4):
        a = math.pi / 4 + k * math.pi / 2
        top = Vector((0.11 * math.cos(a), 0.11 * math.sin(a), seat_h - 0.045))
        bottom = Vector((0.19 * math.cos(a), 0.19 * math.sin(a), 0.0))
        shape.add(*meshkit.tube([bottom, top], [0.022, 0.026], 8, v_scale=1.0))
    # A ring of rails between the legs.
    pts = []
    for i in range(17):
        a = 2 * math.pi * i / 16
        pts.append((0.165 * math.cos(a), 0.165 * math.sin(a), 0.16))
    shape.add(*meshkit.tube(pts, [0.012] * len(pts), 6, v_scale=1.0, cap_end=False))
    obj = shape.build("Stool", "timber", sharp=50)
    meshkit.box_uv(obj, 1.0, detail=True)
    return obj


# --- light ------------------------------------------------------------------------------------


def candle(shape_wax, shape_flame, at, height, radius=0.022, rng=None):
    """A candle standing at `at`, burnt down to `height`, with wax run down it and a flame."""
    x, y, z = at
    drips = [(radius, 0.0), (radius, height - 0.012), (radius * 0.92, height - 0.004), (radius * 0.55, height), (0.0, height - 0.004)]
    w = meshkit.lathe(drips, 10)
    shape_wax.add(*w, Matrix.Translation((x, y, z)))
    flame = [(0.0, 0.0), (0.006, 0.006), (0.0095, 0.016), (0.008, 0.028), (0.004, 0.040), (0.0, 0.050)]
    shape_flame.add(*meshkit.lathe(flame, 8), Matrix.Translation((x, y, z + height + 0.004)))
    return Vector((x, y, z + height + 0.025))


def chandelier():
    """A ring of iron hung from the crown on three chains, eight candles on its rim."""
    iron, wax, flame = Shape(), Shape(), Shape()
    z = RING
    for radius, thick in ((0.62, 0.022), (0.30, 0.016)):
        pts = [(radius * math.cos(2 * math.pi * i / 48), radius * math.sin(2 * math.pi * i / 48), z) for i in range(49)]
        iron.add(*meshkit.tube(pts, [thick] * len(pts), 6, v_scale=1.0, cap_end=False))
    for k in range(8):
        a = 2 * math.pi * k / 8
        iron.add(*meshkit.tube([(0.30 * math.cos(a), 0.30 * math.sin(a), z), (0.62 * math.cos(a), 0.62 * math.sin(a), z)], [0.012, 0.012], 5, v_scale=1.0))
        cx, cy = 0.62 * math.cos(a + math.pi / 8), 0.62 * math.sin(a + math.pi / 8)
        # A drip pan, and its candle.
        iron.add(*meshkit.lathe([(0.0, z + 0.015), (0.05, z + 0.015), (0.055, z + 0.03), (0.045, z + 0.028), (0.0, z + 0.025)], 10), Matrix.Translation((cx, cy, 0.0)))
        candle(wax, flame, (cx, cy, z + 0.025), 0.11 + 0.05 * ((k * 5) % 3) / 2)
    # Chains: from three points on the ring to a hook under the boss, link by link.
    hook = Vector((0, 0, CROWN - 0.30))
    for k in range(3):
        a = 2 * math.pi * k / 3
        start = Vector((0.62 * math.cos(a), 0.62 * math.sin(a), z))
        length = (hook - start).length
        links = int(length / 0.1)
        for i in range(links):
            c = start.lerp(hook, (i + 0.5) / links)
            d = (hook - start).normalized()
            side = d.cross(Vector((0, 0, 1))).normalized() if i % 2 else d.cross(Vector((0, 0, 1))).normalized().cross(d)
            ring = []
            for j in range(7):
                t = 2 * math.pi * j / 6
                ring.append(tuple(c + d * 0.055 * math.cos(t) + side * 0.022 * math.sin(t)))
            iron.add(*meshkit.tube(ring, [0.006] * len(ring), 3, v_scale=1.0, cap_end=False))
    iron.add(*meshkit.tube([tuple(hook), (0, 0, CROWN - 0.24)], [0.03, 0.03], 8, v_scale=1.0))
    return [
        iron.build("Ring of candles", "iron", sharp=50),
        wax.build("Ring candles", "wax", sharp=60),
        flame.build("Ring flames", "flame"),
    ]


def candlestick(at):
    """A tall iron candlestick on three feet, three candles on a bar at the top."""
    x, y = at
    iron, wax, flame = Shape(), Shape(), Shape()
    top = 0.55
    for k in range(3):
        a = 2 * math.pi * k / 3
        iron.add(
            *meshkit.tube(
                [(x + 0.24 * math.cos(a), y + 0.24 * math.sin(a), FLOOR), (x + 0.12 * math.cos(a), y + 0.12 * math.sin(a), FLOOR + 0.10), (x, y, FLOOR + 0.24)],
                [0.018, 0.016, 0.02],
                6,
                v_scale=1.0,
            )
        )
    iron.add(*meshkit.lathe([(0.03, FLOOR + 0.2), (0.025, top - 0.08), (0.045, top - 0.05), (0.02, top - 0.03), (0.02, top)], 10), Matrix.Translation((x, y, 0.0)))
    toward = Vector((x, y, 0)).normalized()
    bar = toward.cross(Vector((0, 0, 1)))
    iron.add(*meshkit.tube([tuple(Vector((x, y, top)) - bar * 0.2), tuple(Vector((x, y, top)) + bar * 0.2)], [0.014, 0.014], 6, v_scale=1.0))
    for k, (along, height) in enumerate(((-0.2, 0.14), (0.0, 0.19), (0.2, 0.11))):
        c = Vector((x, y, top)) + bar * along
        iron.add(*meshkit.lathe([(0.0, 0.0), (0.045, 0.0), (0.05, 0.02), (0.035, 0.018), (0.0, 0.016)], 10), Matrix.Translation(c))
        candle(wax, flame, (c.x, c.y, c.z + 0.016), height, 0.026)
    return [iron.build("Candlestick", "iron", sharp=50), wax.build("Candles", "wax", sharp=60), flame.build("Flames", "flame")]


def brazier(at):
    """A bowl of iron on three legs, heaped with glowing coals."""
    x, y = at
    iron, coals = Shape(), Shape()
    rim = FLOOR + 0.92
    iron.add(*meshkit.lathe([(0.0, rim - 0.22), (0.12, rim - 0.21), (0.26, rim - 0.12), (0.33, rim), (0.35, rim + 0.02), (0.32, rim + 0.02), (0.30, rim - 0.01), (0.24, rim - 0.11), (0.0, rim - 0.18)], 20), Matrix.Translation((x, y, 0.0)))
    for k in range(3):
        a = 2 * math.pi * k / 3 + 0.3
        iron.add(
            *meshkit.tube(
                [(x + 0.38 * math.cos(a), y + 0.38 * math.sin(a), FLOOR), (x + 0.30 * math.cos(a), y + 0.30 * math.sin(a), FLOOR + 0.35), (x + 0.24 * math.cos(a), y + 0.24 * math.sin(a), rim - 0.08)],
                [0.022, 0.02, 0.02],
                6,
                v_scale=1.0,
            )
        )
    # Within the bowl: a wider heap came out through its side, a thin line that flickered.
    heap = meshkit.mound(meshkit.blob_outline(meshkit.rng(int(x * 10) + 3), 0.235, 0.1, 24), 0.08, 4, rng=meshkit.rng(int(x * 10) + 5), roughness=0.5)
    coals.add(*heap, Matrix.Translation((x, y, rim - 0.07)))
    return [iron.build("Brazier", "iron", sharp=50), coals.build("Coals", "coals", sharp=30)]


# --- books, the door and the tomb -------------------------------------------------------------

SHELF_WIDTH, SHELF_HEIGHT, SHELF_DEPTH = 1.3, 2.55, 0.40
LEVELS = 6
SPINES = 15
# How far a book that leans on the one before it does, in radians.
LEAN = 0.32


def shelf_frame():
    """A case of shelves, its back at y = 0 and its front to -y, standing on z = 0 about x = 0.
    Its sides and its back end inside the cornice, the back between the sides, and the cornice is
    narrower than from one case to the next: no two boards lie in one plane over each other."""
    w, h, d = SHELF_WIDTH, SHELF_HEIGHT, SHELF_DEPTH
    parts = []
    for sx in (-1, 1):
        parts.append(meshkit.rounded_box("Side", (0.05, d, h - 0.03), (sx * (w / 2 - 0.025), -d / 2, (h - 0.03) / 2), "timber", 0.006, 1, detail=True))
    parts.append(meshkit.rounded_box("Back", (w - 0.06, 0.02, h - 0.05), (0, -0.01, (h - 0.05) / 2), "timber", 0.0, 1, detail=True))
    parts.append(meshkit.rounded_box("Cornice", (w + 0.04, d + 0.05, 0.08), (0, -(d + 0.05) / 2, h - 0.04), "timber", 0.01, 2, detail=True))
    parts.append(meshkit.rounded_box("Plinth", (w + 0.02, d + 0.02, 0.10), (0, -(d + 0.02) / 2, 0.05), "timber", 0.006, 1, detail=True))
    for k in range(1, LEVELS):
        z = 0.10 + k * (h - 0.18) / LEVELS
        parts.append(meshkit.rounded_box("Shelf", (w - 0.1, d - 0.02, 0.03), (0, -(d - 0.02) / 2, z), "timber", 0.004, 1, detail=True))
    obj = meshkit.join(parts, "Shelves")
    return meshkit.box_uv(obj, 1.0, detail=True)


def book_box(shape, x0, x1, z0, height, depth, column, lean=0.0, pivot=None, lying=False):
    """One book standing on z0 between x0 and x1, its spine to the front (-y). The spine is a
    column of the books' picture; its top is the pages'. `lying` on its side, the spine is that
    column turned, and its cover is on top (upright, the picture's height would be squeezed into
    the book's thickness, too fine to be drawn still)."""
    u0, u1 = column / (SPINES + 1), (column + 1) / (SPINES + 1)
    p0, p1 = SPINES / (SPINES + 1), 1.0
    front = -SHELF_DEPTH + 0.03
    back = front + depth
    v = [
        (x0, front, z0), (x1, front, z0), (x1, front, z0 + height), (x0, front, z0 + height),
        (x0, back, z0), (x1, back, z0), (x1, back, z0 + height), (x0, back, z0 + height),
    ]
    if lean:
        m = Matrix.Translation(pivot) @ Matrix.Rotation(lean, 4, "Y") @ Matrix.Translation(-Vector(pivot))
        v = [tuple(m @ Vector(p)) for p in v]
    faces = [(0, 1, 2, 3), (3, 2, 6, 7), (0, 3, 7, 4), (1, 5, 6, 2)]
    e = 0.2 * (u1 - u0)
    uvs = [
        [(u0, 0.0), (u1, 0.0), (u1, 1.0), (u0, 1.0)],
        [(p0, 0.0), (p1, 0.0), (p1, 0.3), (p0, 0.3)],
        [(u0, 0.0), (u0, 1.0), (u0 + e, 1.0), (u0 + e, 0.0)],
        [(u1, 0.0), (u1 - e, 0.0), (u1 - e, 1.0), (u1, 1.0)],
    ]
    if lying:
        pages = [(p0, 0.0), (p1, 0.0), (p1, 0.3), (p0, 0.3)]
        uvs = [[(u1, 0.0), (u1, 1.0), (u0, 1.0), (u0, 0.0)], [(u0, 0.0), (u0, 1.0), (u0 + e, 1.0), (u0 + e, 0.0)], pages, pages]
    shape.add(v, faces, uvs)


def books(seed):
    """The books for one case of shelves: rows of them standing, some leaning on the one before, a
    few lying in a pile. Every spine is in one plane, the shelf's front, so no book may stand or
    lie in another: where two spines overlap they flicker, first the one drawn and then the other
    (`environment::tests::nothing_in_the_sanctum_flickers`)."""
    rng = meshkit.rng(seed)
    shape = Shape()
    w, h = SHELF_WIDTH, SHELF_HEIGHT
    gap = (h - 0.18) / LEVELS
    for k in range(LEVELS):
        z = 0.10 + k * gap + (0.015 if k else 0.0)
        x = -w / 2 + 0.06
        end = w / 2 - 0.06
        tallest = gap - 0.06
        # How tall the book just before this is, if one stands there.
        before = None
        while x < end - 0.03:
            r = rng.random()
            if r < 0.06:
                x += rng.uniform(0.05, 0.16)
                before = None
                continue
            if r < 0.10 and end - x > 0.3:
                # A pile lying on its side, each on the one under it.
                top = z
                for _ in range(rng.randint(2, 4)):
                    t = rng.uniform(0.03, 0.05)
                    length = rng.uniform(0.18, 0.26)
                    book_box(shape, x, x + length, top, t, rng.uniform(0.17, 0.24), rng.randrange(SPINES), lying=True)
                    top += t
                x += 0.28
                before = None
                continue
            t = rng.uniform(0.022, 0.07)
            height = min(tallest, rng.uniform(0.19, 0.33))
            if x + t > end:
                break
            if r > 0.93 and before:
                # Leaning on the one before: against its top edge, or its own top against that
                # one's side, so its foot stands that far out.
                foot = x + min(before * math.tan(LEAN), height * math.sin(LEAN)) + 0.002
                if foot + t < end:
                    book_box(shape, foot, foot + t, z, height, rng.uniform(0.16, 0.26), rng.randrange(SPINES), -LEAN, (foot, 0, z))
                    x = foot + t * math.cos(LEAN) + 0.002
                    before = None
                    continue
            book_box(shape, x, x + t, z, height, rng.uniform(0.16, 0.26), rng.randrange(SPINES))
            x += t + rng.uniform(0.0, 0.004)
            before = height
    return shape.build(f"Books {seed}", "books", smooth=False)


def library():
    """Cases of shelves along the north, east and south walls, two sets of books between them."""
    frame = shelf_frame().data
    sets = [books(51).data, books(52).data, books(53).data]
    for name in ("Shelves", "Books 51", "Books 52", "Books 53"):
        bpy.data.objects.remove(bpy.data.objects[name])
    out = []
    # (wall, s): along each wall, from the room's left as one faces it.
    places = [("north", s) for s in (-3.35, -2.0, 2.0, 3.35)]
    places += [("east", s) for s in (-2.7, -1.35, 0.0, 1.35, 2.7)]
    places += [("south", s) for s in (-3.35, -2.0, 2.0, 3.35)]
    for i, (side, s) in enumerate(places):
        at = to_world(side, s, FLOOR, 0.0)
        yaw = {"north": 0.0, "east": -math.pi / 2, "south": math.pi, "west": math.pi / 2}[side]
        for mesh, name in ((frame, "Shelves"), (sets[i % 3], "Books")):
            obj = bpy.data.objects.new(name, mesh)
            bpy.context.scene.collection.objects.link(obj)
            obj.location = at
            obj.rotation_euler = (0, 0, yaw)
            out.append(obj)
    return out


def door():
    """A great arched door in the south wall: planks in a frame of stone, bound in iron."""
    width, spring = 1.7, FLOOR + 2.1
    outline = [(-width / 2, FLOOR), (width / 2, FLOOR)]
    for i in range(25):
        a = math.pi * i / 24
        outline.append((width / 2 * math.cos(a), spring + width / 2 * math.sin(a)))
    bm = bmesh.new()
    verts = [bm.verts.new(to_world("south", s, z, -0.03)) for s, z in outline]
    bm.faces.new(verts)
    planks = meshkit.from_bmesh(bm, "Door", "timber", smooth=False)
    meshkit.apply_modifier(planks, "SOLIDIFY", thickness=0.06, offset=1.0)
    meshkit.triangulate(planks)
    meshkit.box_uv(planks, 1.0, detail=True)
    frame = Shape()
    pts = [tuple(to_world("south", s * 1.08, FLOOR + (z - FLOOR) * 1.03 if z > spring else z, -0.06)) for s, z in outline]
    frame.add(*meshkit.tube(pts, [0.12] * len(pts), 6, v_scale=1.0))
    stone = frame.build("Door frame", "rib", sharp=50)
    iron = Shape()
    for z in (FLOOR + 0.35, FLOOR + 1.1, FLOOR + 1.85):
        iron.add(*meshkit.tube([tuple(to_world("south", -width / 2 + 0.04, z, -0.1)), tuple(to_world("south", width / 2 - 0.04, z, -0.1))], [0.03, 0.03], 4, v_scale=1.0))
    ring = [tuple(to_world("south", 0.35 + 0.08 * math.cos(2 * math.pi * i / 16), FLOOR + 1.0 + 0.08 * math.sin(2 * math.pi * i / 16), -0.13)) for i in range(17)]
    iron.add(*meshkit.tube(ring, [0.011] * len(ring), 6, v_scale=1.0, cap_end=False))
    return [planks, stone, iron.build("Door irons", "iron", sharp=50)]


def tomb():
    """A stone tomb under the west window, its lid overhanging: candles on it in pools of their own wax, in
    three groups, whose lamps are in `sanctum.toml`, and old books between them (`sanctum_books.py`)."""
    x, top = -HALF + 0.75, FLOOR + 0.90
    body = meshkit.rounded_box("Tomb", (0.85, 2.1, 0.78), (x, 0.0, FLOOR + 0.39), "rib", 0.02, 2)
    lid = meshkit.rounded_box("Tomb lid", (0.97, 2.24, 0.12), (x, 0.0, FLOOR + 0.84), "rib", 0.03, 3)
    meshkit.box_uv(lid, 1.0)
    wax, flame = Shape(), Shape()
    for out, y, height in TOMB_CANDLES:
        wax.add(*meshkit.lathe([(0.0, 0.0008), (0.052, 0.0008), (0.050, 0.004), (0.036, 0.007), (0.0, 0.008)], 14), Matrix.Translation((x + out, y, top)))
        candle(wax, flame, (x + out, y, top + 0.004), height, 0.026)
    sanctum_books.build(x, 0.0, top)
    return [body, lid, wax.build("Tomb candles", "wax", sharp=60), flame.build("Tomb flames", "flame")]


# --- the window's glass, its light in the air, and the mist ------------------------------------


def window_panes(side, windows):
    """In each window, glass at the middle of the wall's depth, and the leading in front of it."""
    glass, lead = Shape(), Shape()
    for loop in windows:
        for depth, shape, toward_room in ((WALL * 0.5, glass, 0.0), (WALL * 0.5 - 0.01, lead, 0.0)):
            verts = [tuple(to_world(side, s, z, depth)) for s, z in loop]
            n = len(verts)
            centre = tuple(sum((Vector(v) for v in verts), Vector()) / n)
            pts = verts + [centre]
            faces, uvs = [], []
            for i in range(n):
                f = (n, (i + 1) % n, i)
                faces.append(f)
                st = [(loop[k][0] / 0.36, loop[k][1] / 0.36) if k < n else (sum(p[0] for p in loop) / n / 0.36, sum(p[1] for p in loop) / n / 0.36) for k in f]
                uvs.append(st)
            shape.add(pts, faces, uvs)
    out = [glass.build(f"{side.title()} glass", "glass", smooth=False), lead.build(f"{side.title()} leading", "lattice", smooth=False)]
    for obj in out:
        # Facing into the room.
        inward = to_world(side, 0, 0, 0) - to_world(side, 0, 0, 1)
        if obj.data.polygons[0].normal.dot(inward) < 0:
            for p in obj.data.polygons:
                p.flip()
            obj.data.update()
    return out


def moonbeam(env):
    """The moonlight in the air: for each light of the west window, two cards along the light's
    way from the glass to the floor, crossed, bright down their middles (`beam`)."""
    d = -moon_from(env)
    shape = Shape()
    for loop in WEST_WINDOWS:
        ss = [s for s, _ in loop]
        zs = [z for _, z in loop]
        mid = to_world("west", (min(ss) + max(ss)) / 2, (min(zs) + max(zs)) / 2, WALL * 0.5)
        reach = (mid.z - FLOOR) / -d.z
        across = [
            (to_world("west", max(ss), 0, 0) - to_world("west", min(ss), 0, 0)),
            Vector((0, 0, max(zs) - min(zs))),
        ]
        for span in across:
            a0, a1 = mid - span / 2, mid + span / 2
            b0, b1 = a0 + d * reach, a1 + d * reach
            verts = [tuple(a0), tuple(a1), tuple(b1), tuple(b0)]
            uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            shape.add(verts, [(0, 1, 2, 3), (3, 2, 1, 0)], [uv, uv[::-1]])
    obj = shape.build("Moonbeam", "moonbeam", smooth=False)
    return obj


def mist():
    """Two sheets of mist over the floor, the lower round the dais and the higher over it."""
    edge = HALF
    out = []
    for name, material, z in (("Mist low", "mist_low", FLOOR + 0.07), ("Mist high", "mist_high", DAIS + 0.10)):
        shape = Shape()
        n = 6
        verts, faces, uvs = [], [], []
        for j in range(n + 1):
            for i in range(n + 1):
                x, y = -edge + 2 * edge * i / n, -edge + 2 * edge * j / n
                verts.append((x, y, z))
        for j in range(n):
            for i in range(n):
                f = (j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i)
                faces.append(f)
                uvs.append([(verts[k][0], verts[k][1]) for k in f])
        shape.add(verts, faces, uvs)
        out.append(shape.build(name, material, smooth=False))
    return out


# --- the whole ---------------------------------------------------------------------------------


def build(env):
    """The whole sanctum, in an empty scene. Returns the stool, which is a pattern for the client
    to lay out rather than a thing in its place. The stone furniture is in it too, for the client
    to draw in place of the wooden, and is left out of a picture."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    seat = stool()
    for other in (sanctum_stone.pedestal(), sanctum_stone.seat()):
        other.hide_render = True
    floor()
    floor_round()
    dais()
    walls()
    roof()
    vault()
    ribs()
    columns()
    table()
    chandelier()
    r = 3.25 / math.sqrt(2.0)
    for sx in (-1, 1):
        for sy in (-1, 1):
            candlestick((sx * r, sy * r))
    for sx in (-1, 1):
        brazier((sx * 2.6, 3.6))
    sanctum_hearth.build(HALF, FLOOR, candle)
    library()
    door()
    tomb()
    window_panes("west", WEST_WINDOWS)
    window_panes("east", EAST_WINDOWS)
    moonbeam(env)
    mist()
    return seat


def export(path):
    bpy.ops.object.select_all(action="DESELECT")
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        export_yup=True,
        export_apply=True,
        export_tangents=True,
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


def seats(stool_object, count=4, distance=1.25):
    """For a picture: the stool laid out as the client lays it, for a game of `count`."""
    stool_object.location = Vector((0, -distance, DAIS))
    for i in range(1, count):
        a = 2 * math.pi * i / count
        meshkit.instance(stool_object, "Stool", (distance * math.sin(a), -distance * math.cos(a), DAIS), a)


def environment():
    import matlib

    return matlib.environment("sanctum")


def run():
    build(environment())
    export(common.output("environments", "sanctum.glb"))
