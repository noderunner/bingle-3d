"""The sanctum's furniture of stone, for a game whose look asks for it (`[environment] pedestal`):
a pedestal cut to the board, which then has no table round it, and a seat for each player.

`pedestal` stands in its place, its top at height 0: the client draws it as wide and as deep as
the board's slab (`[pedestal] size` in `assets/environments/sanctum.toml` is what it is modelled
at). A slab moulded round its edge over a studded band; a body drawn in under it, on each long
side a lidded eye among its feelers in a carved frame and on each end a feeler coiled up; a stepped
foot; and at each corner a tentacle that climbs from the foot and takes the slab's weight.

`seat` stands on z = 0 about the origin, its sitter looking along +y (to the table): a block of
stone on a step, its back one great living tentacle that comes out of the floor behind it, rises
over the sitter's head and curls forward, suckers down its front (`hide`, which the client draws in
the paint of whoever sits there), and slime hanging about it in strands (`slime`). The client
moves it (`limbs.rs`), by the second texture coordinates (`grown`): how far along its limb a point
is, and which limb it is of; or, for slime, how far along the back each end of its strand is.

The stone is `carved` (`sanctum_surfaces.py`), as three materials that
`assets/environments/sanctum.toml` tints: the seats, the pedestal, and the pedestal's relief; the
tentacles are its `hide`, mapped round and along each (`limb`'s `belly`)."""

import math

from mathutils import Matrix, Vector, noise

import meshkit
from meshkit import Shape

# How large the pedestal is modelled: the slab's outline, and how round its corners are.
SIZE = (1.05, 0.60)
CORNER = 0.075


def outline(inset, z, across=10, down=6, round_=6):
    """The slab's outline drawn in by `inset`, at height z: as many points whatever the inset."""
    hx, hy = SIZE[0] / 2 - inset, SIZE[1] / 2 - inset
    r = max(CORNER - 0.45 * inset, 0.02)
    out = []
    corners = [(1, -1, -math.pi / 2), (1, 1, 0.0), (-1, 1, math.pi / 2), (-1, -1, math.pi)]
    for k, (sx, sy, start) in enumerate(corners):
        cx, cy = sx * (hx - r), sy * (hy - r)
        for i in range(round_ + 1):
            a = start + math.pi / 2 * i / round_
            out.append((cx + r * math.cos(a), cy + r * math.sin(a), z))
        # Along the side to the next corner.
        nx, ny, _ = corners[(k + 1) % 4]
        a = start + math.pi / 2
        x0, y0 = cx + r * math.cos(a), cy + r * math.sin(a)
        x1, y1 = nx * (hx - r) + r * math.cos(a), ny * (hy - r) + r * math.sin(a)
        steps = across if abs(x1 - x0) > abs(y1 - y0) else down
        for i in range(1, steps):
            t = i / steps
            out.append((x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, z))
    return out


def loft(shape, rings, cap_first=False, cap_last=False):
    """Skins rings of as many points each, one after another, anticlockwise from outside."""
    n = len(rings[0])
    verts = [p for ring in rings for p in ring]
    faces = []
    for i in range(len(rings) - 1):
        for s in range(n):
            t = (s + 1) % n
            faces.append((i * n + s, i * n + t, (i + 1) * n + t, (i + 1) * n + s))
    for cap, ring, flip in ((cap_first, 0, True), (cap_last, len(rings) - 1, False)):
        if cap:
            middle = sum((Vector(p) for p in rings[ring]), Vector()) / n
            verts.append(tuple(middle))
            at = len(verts) - 1
            for s in range(n):
                a, b = ring * n + s, ring * n + (s + 1) % n
                faces.append((b, a, at) if flip else (a, b, at))
    shape.add(verts, faces)


def limb(shape, points, sizes, steps=6, sides=12, flat=1.0, across=None, wrinkle=0.03, belly=None):
    """A tentacle along a smooth line: `sizes` its half width at each point, `flat` its depth
    against that; `across` the way its width lies, else any. It ends in a point. With `belly`
    (which way its underside looks, or a function of the point that says) it is mapped for the
    skin `hide`: u once round from the middle of its underside, v along it at the same scale."""
    line = meshkit.spline([(*p, s) for p, s in zip(points, sizes)], steps)
    at = [Vector(p[:3]) for p in line]
    half = [p[3] for p in line]
    rings, frames = [], []
    side = Vector(across) if across else (at[1] - at[0]).orthogonal()
    for i, p in enumerate(at):
        way = (at[min(i + 1, len(at) - 1)] - at[max(i - 1, 0)]).normalized()
        side = (side - way * side.dot(way)).normalized()
        up = way.cross(side)
        r = half[i] * (1.0 + wrinkle * math.sin(i * 2.4))
        rings.append([tuple(p + (side * math.cos(a) + up * math.sin(a) * flat) * r) for a in (2 * math.pi * s / sides for s in range(sides))])
        frames.append((p, side.copy(), up.copy(), way, r))
    tip = at[-1] + (at[-1] - at[-2]) * 0.5
    if belly is None:
        loft(shape, rings, cap_first=True)
        uvs = None
    else:
        skin(shape, rings, frames, belly, flat)
        uvs = [[(s / sides, 0.0), ((s + 1) / sides, 0.0), ((s + 0.5) / sides, 0.1)] for s in range(sides)]
    base = len(shape.verts)
    last = rings[-1]
    shape.add([*last, tuple(tip)], [(s, (s + 1) % sides, sides) for s in range(sides)], uvs)
    assert len(shape.verts) == base + sides + 1
    return frames


def skin(shape, rings, frames, belly, flat):
    """Skins a tentacle's rings as `loft` does, mapped for `hide`."""
    n = len(rings[0])
    faces, uvs = [], []
    # Where round each ring its underside is, and how far along it is, in turns of its own girth.
    turns, along = [], [0.0]
    for i, (p, side, up, _, r) in enumerate(frames):
        out = Vector(belly(p) if callable(belly) else belly)
        a = math.atan2(out.dot(up) / flat, out.dot(side)) / (2 * math.pi)
        if turns:
            a += round(turns[-1] - a)
            q, _, _, _, r0 = frames[i - 1]
            along.append(along[-1] + (p - q).length / (math.pi * (r + r0) * (1 + flat) / 2))
        turns.append(a)
    for i in range(len(rings) - 1):
        for s in range(n):
            t = (s + 1) % n
            faces.append((i * n + s, i * n + t, (i + 1) * n + t, (i + 1) * n + s))
            u0, u1 = s / n, (s + 1) / n
            a, b = turns[i], turns[i + 1]
            uvs.append([(u0 - a, along[i]), (u1 - a, along[i]), (u1 - b, along[i + 1]), (u0 - b, along[i + 1])])
    shape.add([p for ring in rings for p in ring], faces, uvs)


# A sucker: from where it grows out of the skin, over its lip and down into its cup, by its size.
SUCKER = [(1.22, -0.16), (1.05, 0.16), (0.95, 0.36), (0.80, 0.44), (0.66, 0.38), (0.56, 0.22), (0.0, 0.12)]


def sucker(shape, at, out, size, segments=12):
    """A fleshy cup on a surface at `at` that looks `out`, mapped for the skin `cup`: u once round
    it, v from its root to its middle."""
    turned = meshkit.lathe([(r * size, z * size) for r, z in SUCKER], segments)
    turn = Vector(out).to_track_quat("Z", "Y").to_matrix().to_4x4()
    top = len(SUCKER) - 1
    uvs = []
    for i in range(top):
        for s in range(segments):
            u0, u1, v0, v1 = s / segments, (s + 1) / segments, i / top, (i + 1) / top
            uvs.append([(u0, v0), (u1, v0), (u1, v1), (u0, v1)])
    shape.add(turned[0], turned[1], uvs, Matrix.Translation(Vector(at)) @ turn)


def stud(shape, at, out, size, segments=9):
    """A sucker as a mason cuts one: a cup with a raised rim, on a surface at `at` that looks `out`."""
    profile = [(1.0, -0.30), (1.02, 0.14), (0.78, 0.34), (0.42, 0.04), (0.0, -0.02)]
    turned = meshkit.lathe([(r * size, z * size) for r, z in profile], segments)
    turn = Vector(out).to_track_quat("Z", "Y").to_matrix().to_4x4()
    shape.add(turned[0], turned[1], None, Matrix.Translation(Vector(at)) @ turn)


def ball(shape, at, size, segments=10, rings=6):
    """An ellipsoid, half `size` each way."""
    profile = [(math.cos(a), math.sin(a)) for a in (-math.pi / 2 + math.pi * i / rings for i in range(rings + 1))]
    turned = meshkit.lathe([(max(r, 0.0), z) for r, z in profile], segments)
    shape.add(turned[0], turned[1], None, Matrix.Translation(Vector(at)) @ Matrix.Diagonal((*size, 1.0)))


def rough(obj, by, scale=9.0):
    """Works the surface a little uneven, as a mason leaves it."""
    for v in obj.data.vertices:
        n = noise.noise_vector(v.co * scale)
        v.co += Vector((n.x, n.y, n.z)) * by
    return obj


# --- the pedestal ---------------------------------------------------------------------------------

# Its profile: how far in from the slab's edge, and how high, from the top down.
PROFILE = [
    (0.022, 0.000), (0.012, -0.004), (0.008, -0.014), (0.008, -0.046), (0.013, -0.055), (0.026, -0.058),
    (0.030, -0.066), (0.046, -0.082), (0.072, -0.094), (0.080, -0.100), (0.080, -0.106),
    (0.074, -0.110), (0.074, -0.142), (0.080, -0.146), (0.096, -0.152),
    (0.108, -0.20), (0.120, -0.28), (0.126, -0.37), (0.124, -0.46), (0.112, -0.545),
    (0.096, -0.556), (0.078, -0.566), (0.070, -0.582), (0.078, -0.598), (0.094, -0.606),
    (0.090, -0.616), (0.064, -0.622), (0.058, -0.630), (0.058, -0.676), (0.064, -0.684),
    (0.034, -0.690), (0.026, -0.698), (0.026, -0.775),
]  # fmt: skip


def eye(shape, side):
    """A lidded eye on a long side (`side` -1 the player's, 1 the far one), feelers round it."""
    y = side * (SIZE[1] / 2 - 0.124)
    z = -0.355
    out = Vector((0, side, 0))
    ball(shape, (0, y, z), (0.082, 0.030, 0.050), 16, 8)
    # The iris, and the slit across it.
    turn = out.to_track_quat("Z", "Y").to_matrix().to_4x4()
    ring = meshkit.lathe([(0.031, -0.006), (0.034, 0.003), (0.030, 0.008), (0.025, 0.004), (0.023, -0.004)], 24)
    shape.add(ring[0], ring[1], None, Matrix.Translation((0, y + side * 0.026, z)) @ turn)
    ball(shape, (0, y + side * 0.029, z), (0.006, 0.006, 0.026), 8, 6)
    # Its lids.
    for up in (-1, 1):
        points, sizes = [], []
        for i in range(9):
            t = i / 8
            x = -0.125 + 0.25 * t
            arch = math.sin(math.pi * t)
            points.append((x, y + side * (0.002 + 0.024 * arch), z + up * 0.058 * arch**0.9))
            sizes.append(0.006 + 0.010 * arch)
        limb(shape, points, sizes, 2, 6, wrinkle=0.0)
    # Feelers, curling away from it at either hand.
    for hand in (-1, 1):
        for start, bend, reach in ((0.35, 1.0, 1.0), (-0.35, -1.0, 1.0), (0.0, 0.55, 1.35)):
            points = []
            sizes = []
            for i in range(9):
                t = i / 8
                a = start + bend * 3.6 * t**1.8
                if i == 0:
                    p = Vector((0.105, 0.030 * start / 0.35 if start else 0.0))
                else:
                    p = p + Vector((math.cos(a), math.sin(a))) * 0.030 * reach * (1.0 - 0.50 * t)
                points.append((hand * p.x, y + side * (0.004 - 0.006 * t), z + p.y))
                sizes.append(0.013 * (1.0 - 0.72 * t))
            limb(shape, points, sizes, 2, 6)


def inset_at(z):
    """How far in from the slab's edge the body's side is at height z."""
    for (a, za), (b, zb) in zip(PROFILE, PROFILE[1:]):
        if zb <= z <= za and za > zb:
            return a + (b - a) * (za - z) / (za - zb)
    raise ValueError(z)


def frame(shape, side):
    """A carved frame round a long side's eye: a bead with a knot at each corner, and strokes of
    a script nobody reads along its top and its foot."""
    hx, top, foot = SIZE[0] / 2 - 0.185, -0.195, -0.520
    face = lambda x, z, off=0.0: (x, side * (SIZE[1] / 2 - inset_at(z) + off), z)  # noqa: E731
    corners = [(-hx, foot), (hx, foot), (hx, top), (-hx, top)]
    for (x0, z0), (x1, z1) in zip(corners, corners[1:] + corners[:1]):
        points = [face(x0 + (x1 - x0) * i / 8, z0 + (z1 - z0) * i / 8, 0.001) for i in range(9)]
        limb(shape, points, [0.0062] * 9, 1, 5, wrinkle=0.0)
        ball(shape, face(x0, z0, 0.002), (0.014, 0.010, 0.014), 8, 4)
    rng = meshkit.rng(7)
    for z in (top - 0.030, foot + 0.030):
        x = -hx + 0.035
        while x < hx - 0.030:
            # A sign: an upright and one or two strokes off it.
            tall = rng.uniform(0.010, 0.015)
            strokes = [((x, z - tall), (x + rng.uniform(-0.003, 0.003), z + tall))]
            for _ in range(rng.choice((1, 2, 2))):
                at = z + rng.uniform(-0.8, 0.8) * tall
                strokes.append(((x, at), (x + rng.choice((-1, 1)) * rng.uniform(0.006, 0.011), at + rng.uniform(-0.007, 0.007))))
            for (ax, az), (bx, bz) in strokes:
                limb(shape, [face(ax, az), face((ax + bx) / 2, (az + bz) / 2), face(bx, bz)], [0.0030, 0.0032, 0.0022], 1, 4, wrinkle=0.0)
            x += rng.uniform(0.026, 0.034)


def coil(shape, side):
    """A feeler coiled up on an end of the pedestal."""
    x = side * (SIZE[0] / 2 - 0.122)
    points, sizes = [], []
    for i in range(27):
        t = i / 26
        a = -math.pi / 2 + side * 4.6 * math.pi * t
        r = 0.092 * (1.0 - t) ** 0.85 + 0.006
        points.append((x + side * (0.002 + 0.014 * t), r * math.cos(a), -0.35 + r * math.sin(a)))
        sizes.append(0.018 * (1.0 - 0.62 * t))
    # Its root, out of the foot.
    root = [(x - side * 0.004, -side * 0.09, -0.55), (x + side * 0.006, -side * 0.06, -0.475)]
    limb(shape, root + points, [0.026, 0.021, *sizes], 2, 7)


def climber(shape, sx, sy):
    """A tentacle at a corner: out of the foot, up the body, under the slab, its tip curled."""
    hx, hy = SIZE[0] / 2, SIZE[1] / 2
    way = Vector((sx, sy, 0)).normalized()
    along = Vector((sx, 0, 0))

    def at(inset, z, slide=0.0):
        # On the corner's diagonal, `slide` along the long side.
        p = Vector((sx * (hx - inset), sy * (hy - inset), z)) - along * slide
        return tuple(p)

    points = [
        at(0.075, -0.72), at(0.052, -0.66), at(0.060, -0.59), at(0.092, -0.51), at(0.108, -0.42),
        at(0.104, -0.32), at(0.086, -0.23), at(0.062, -0.155), at(0.046, -0.108), at(0.050, -0.083, 0.030),
        at(0.040, -0.088, 0.075), at(0.034, -0.118, 0.105), at(0.036, -0.146, 0.088), at(0.040, -0.138, 0.062),
    ]  # fmt: skip
    sizes = [0.060, 0.056, 0.050, 0.044, 0.041, 0.039, 0.036, 0.033, 0.030, 0.025, 0.020, 0.015, 0.011, 0.007]
    frames = limb(shape, points, sizes, 3, 9)
    # Suckers up its face, in two rows by turns.
    for k, i in enumerate(range(2, 24)):
        p, _, _, up, r = frames[i]
        out = (way - up * way.dot(up)).normalized()
        turn = Matrix.Rotation(0.42 * (1 if k % 2 else -1), 4, up)
        look = (turn @ out.to_4d()).to_3d()
        stud(shape, p + look * r * 0.94, look, r * 0.36, 6)


def cupped(cups, frames, belly, first, last, apart, size, segments=10, flat=1.0):
    """Suckers down a tentacle's underside, in two rows by turns, each as far from the next as
    they are wide: `apart` each row from the middle (radians), `size` against its half width.
    Gives which of the frames each is at."""
    since, hand, at = 0.0, 1, []
    for i, ((q, *_), (p, side, up, way, r)) in enumerate(zip(frames[first - 1 : last], frames[first : last + 1]), first):
        since += (p - q).length
        if since < r * size * 1.12:
            continue
        since, hand = 0.0, -hand
        out = Vector(belly(p) if callable(belly) else belly)
        a = math.atan2(out.dot(up), out.dot(side)) + apart * hand
        look = (side * math.cos(a) * flat + up * math.sin(a)).normalized()
        sucker(cups, p + (side * math.cos(a) + up * math.sin(a) * flat) * r * 0.99, look, r * size, segments)
        at.append(i)
    return at


def pedestal():
    body = Shape()
    loft(body, [outline(inset, z) for inset, z in reversed(PROFILE)], cap_last=True)
    stone = body.build("Pedestal", "pedestal", sharp=48)
    rough(stone, 0.0022)
    carved = Shape()
    # Studs along the band.
    band = outline(0.074, -0.126, 16, 9, 2)
    for x, y, z in band:
        ball(carved, (x, y, z), (0.0095, 0.0095, 0.0095), 6, 3)
    for side in (-1, 1):
        eye(carved, side)
        frame(carved, side)
        coil(carved, side)
        for other in (-1, 1):
            climber(carved, side, other)
    relief = carved.build("Relief", "relief", sharp=60)
    obj = meshkit.join([stone, relief], "Pedestal")
    return meshkit.box_uv(obj, 1.0)


# --- the seat -------------------------------------------------------------------------------------


def block(shape, half, layers, corner=0.05):
    """A block of a rounded outline, `half` its half width and depth, by (inset, height)."""
    rings = []
    for inset, z in layers:
        hx, hy = half[0] - inset, half[1] - inset
        r = max(corner - 0.3 * inset, 0.012)
        ring = []
        for sx, sy, start in ((1, -1, -math.pi / 2), (1, 1, 0.0), (-1, 1, math.pi / 2), (-1, -1, math.pi)):
            for i in range(6):
                a = start + math.pi / 2 * i / 5
                ring.append((sx * (hx - r) + r * math.cos(a), sy * (hy - r) + r * math.sin(a), z))
        rings.append(ring)
    loft(shape, rings, cap_last=True)


# Which way of the back's frame its front is (`limb`'s `up`).
FRONT = 1


def grown(obj, said):
    """Tells the client of each vertex what it needs to move it: `said`, two numbers each, as
    the mesh's second texture coordinates (which the file has upside down)."""
    layer = obj.data.uv_layers.new(name="Grown")
    for loop in obj.data.loops:
        a, b = said[loop.vertex_index]
        layer.data[loop.index].uv = (a, 1.0 - b)
    return obj


def strand(shape, said, ends, sag, sizes, sides=8, rings=18):
    """A strand of slime between two points, `ends` (each the point and how far along the back it
    clings there, or 0 where it lies on the stone): thick where it clings and thin between, `sizes`
    its half width there and in the middle, hanging `sag` under the straight line."""
    (p, a), (q, b) = ends
    p, q = Vector(p), Vector(q)
    way = (q - p).normalized()
    side = way.orthogonal().normalized()
    up = way.cross(side)
    points, uvs, faces = [], [], []
    # Closer together towards the ends, which are round.
    places = [0.5 - 0.5 * math.cos(math.pi * i / (rings - 1)) for i in range(rings)]
    for i, s in enumerate(places):
        at = p + (q - p) * s - Vector((0, 0, 4.0 * sag * s * (1.0 - s)))
        # Drawn out from a foot at either end, and a bead or two on the way.
        r = sizes[1] + (sizes[0] - sizes[1]) * abs(2.0 * s - 1.0) ** 4
        r *= 1.0 + 0.45 * math.exp(-(((s - 0.62) / 0.06) ** 2))
        r *= max(min(s, 1.0 - s) / 0.05, 0.0) ** 0.5 if min(s, 1.0 - s) < 0.05 else 1.0
        points += [tuple(at + (side * math.cos(t) + up * math.sin(t)) * r) for t in (2 * math.pi * k / sides for k in range(sides))]
        said += [(a, b)] * sides
        if i:
            for k in range(sides):
                n = (k + 1) % sides
                faces.append(((i - 1) * sides + k, (i - 1) * sides + n, i * sides + n, i * sides + k))
                before = 1.0 - places[i - 1]
                uvs.append([(k / sides, before), ((k + 1) / sides, before), ((k + 1) / sides, 1.0 - s), (k / sides, 1.0 - s)])
    shape.add(points, faces, uvs)


def hanging(shape, said, end, long, size, sides=8):
    """Slime that hangs from one place, `end` as `strand` has them: drawn thin under its own
    weight, a drop at its foot."""
    p, a = end
    outline = [(1.25, 0.02), (1.0, -0.06), (0.62, -0.22), (0.40, -0.45), (0.34, -0.68), (0.52, -0.84), (0.60, -0.93), (0.40, -0.99), (0.0, -1.0)]
    points, faces, uvs = [], [], []
    for i, (r, z) in enumerate(outline):
        points += [(p[0] + r * size * math.cos(t), p[1] + r * size * math.sin(t), p[2] + z * long) for t in (2 * math.pi * k / sides for k in range(sides))]
        if i:
            for k in range(sides):
                n = (k + 1) % sides
                faces.append((i * sides + k, i * sides + n, (i - 1) * sides + n, (i - 1) * sides + k))
                uvs.append([(k / sides, 1.0)] * 4)
    shape.add(points, faces, uvs)
    said += [(a, a)] * len(points)


def web(shape, said, one, two, sag, drawn=0.8, rings=17, across=7):
    """A film of slime between two strands (`one` and `two`, each its ends, those at the same end
    clinging as far along the back): its middle drawn in towards the first, as a film is that is
    pulled, and torn near the second end."""
    points, faces, uvs, told = [], [], [], []
    for i in range(rings):
        s = i / (rings - 1)
        for j in range(across):
            w = j / (across - 1) * (1.0 - drawn * math.sin(math.pi * s) ** 0.7)
            ends = [Vector(a[0]).lerp(Vector(b[0]), w) for a, b in zip(one, two)]
            at = ends[0].lerp(ends[1], s) - Vector((0, 0, 4.0 * (sag[0] + (sag[1] - sag[0]) * w) * s * (1.0 - s)))
            points.append(tuple(at))
            told.append((one[0][1], one[1][1]))
        if i:
            for j in range(across - 1):
                a, b = (i - 1) * across + j, i * across + j
                faces.append((a, a + 1, b + 1, b))
                t0, t1 = 1.0 - (i - 1) / (rings - 1), 1.0 - s
                uvs.append([(0.0, t0), (0.0, t0), (0.0, t1), (0.0, t1)])
    shape.add(points, faces, uvs)
    said += told


def pool(shape, said, at, reach, high):
    """Slime lying on the stone: a low round lens of it, its edge drawn in and out."""
    around, rings = 22, 4
    points, faces, uvs = [], [], []
    for i in range(rings + 1):
        t = i / rings
        for k in range(around):
            a = 2 * math.pi * k / around
            out = 1.0 + 0.22 * math.sin(3 * a + at[0] * 40) + 0.13 * math.sin(5 * a + at[1] * 60)
            points.append((at[0] + reach[0] * t * out * math.cos(a), at[1] + reach[1] * t * out * math.sin(a), at[2] + high * (1.0 - t**3) ** 0.7))
        if i:
            for k in range(around):
                n = (k + 1) % around
                faces.append(((i - 1) * around + k, i * around + k, i * around + n, (i - 1) * around + n))
                uvs.append([(k / around, 1.0)] * 4)
    shape.add(points, faces, uvs)
    said += [(0.0, 0.0)] * len(points)


def seat():
    stone = Shape()
    block(stone, (0.27, 0.25), [(0.0, 0.0), (0.0, 0.050), (0.008, 0.062), (0.022, 0.066)])
    block(
        stone,
        (0.235, 0.215),
        [(0.0, 0.060), (0.004, 0.085), (0.026, 0.115), (0.040, 0.19), (0.040, 0.27), (0.026, 0.345), (0.0, 0.380), (0.0, 0.392)],
    )
    block(
        stone,
        (0.262, 0.240),
        [(0.020, 0.386), (0.004, 0.392), (0.0, 0.402), (0.0, 0.432), (0.006, 0.446), (0.022, 0.453), (0.060, 0.449), (0.120, 0.444)],
    )
    body = stone.build("Seat", "carved", sharp=48)
    rough(body, 0.003)

    limbs, cups, slime = Shape(), Shape(), Shape()
    # What each vertex of them tells the client (`grown`).
    of_limbs, of_cups, of_slime = [], [], []

    def told(frames, which):
        sides = (len(limbs.verts) - len(of_limbs) - 1) // (len(frames) + 1)
        for i in range(len(frames)):
            of_limbs.extend([(i / (len(frames) - 1), which / 8)] * sides)
        of_limbs.extend([(1.0, which / 8)] * (sides + 1))

    # The back.
    points = [
        (0.0, -0.330, -0.03), (0.0, -0.325, 0.12), (0.0, -0.300, 0.30), (0.0, -0.272, 0.47), (0.0, -0.268, 0.64),
        (0.004, -0.292, 0.81), (0.010, -0.322, 0.96), (0.010, -0.322, 1.09), (0.002, -0.272, 1.195), (-0.008, -0.190, 1.225),
        (-0.014, -0.130, 1.180), (-0.012, -0.120, 1.120), (-0.006, -0.155, 1.090),
    ]  # fmt: skip
    sizes = [0.250, 0.232, 0.212, 0.200, 0.186, 0.166, 0.142, 0.116, 0.088, 0.064, 0.045, 0.030, 0.016]
    frames = limb(limbs, points, sizes, 7, 30, flat=0.52, across=(1, 0, 0), wrinkle=0.010, belly=lambda p: (0, 1, 0) if p.z < 1.0 else (0, 0.4, -1))
    # Suckers down its front, two rows that close up towards the tip: the way `up` looks, as
    # `across` is x and the line climbs.
    fronts = {tuple(p): up * FRONT for p, _, up, _, _ in frames}
    front = lambda p: fronts[tuple(p)]  # noqa: E731
    told(frames, 0)
    at = cupped(cups, frames, front, 22, 78, 0.44, 0.27, 20, flat=0.52)
    for i in at:
        of_cups += [(i / (len(frames) - 1), 0.0)] * (len(cups.verts) // len(at))
    # Roots, spread over the floor from behind it.
    which = 0
    for hand in (-1, 1):
        for x, y, reach, bend in ((0.20, -0.33, 0.30, 1.0), (0.09, -0.39, 0.24, 0.8)):
            points, sizes = [], []
            p = Vector((hand * (x - 0.07), y + 0.07))
            a = math.atan2(y + 0.18, x)
            for i in range(8):
                t = i / 7
                points.append((p.x, p.y, 0.030 * (1 - t) + 0.008 + 0.02 * math.sin(3.0 * t)))
                sizes.append(0.052 * (1.0 - 0.82 * t))
                p = p + Vector((hand * math.cos(a), math.sin(a))) * reach / 7
                a += bend * 2.6 * t / 7 * 2.2
            which += 1
            told(limb(limbs, points, sizes, 4, 14, belly=(0, 0, -1)), which)

    # The slime: strands from the crook to the neck under it, which draw out as it moves; from the
    # back's sides down to the stone; and what has run together where they end.
    def on(t, turn, sunk=0.93):
        """A point on the back, `t` along it and `turn` degrees round from its right side by its
        front."""
        p, side, up, _, r = frames[round(t * (len(frames) - 1))]
        a = math.radians(turn)
        return tuple(p + (side * math.cos(a) + up * FRONT * math.sin(a) * 0.52) * r * sunk), t

    # What lies on the stone, by the back's foot at either side.
    def lying(x, y):
        return (x, y, 0.446), 0.0

    strands = [
        ((0.985, 60), (0.49, 84), 0.034, (0.0120, 0.0036)),
        ((0.90, 105), (0.55, 116), 0.030, (0.0150, 0.0046)),
        ((0.85, 40), (0.52, 48), 0.046, (0.0140, 0.0040)),
        ((0.83, 150), (0.46, 140), 0.056, (0.0160, 0.0044)),
        ((0.79, 25), (0.44, 28), 0.070, (0.0130, 0.0034)),
        ((0.46, 10), lying(0.236, -0.145), 0.058, (0.0210, 0.0066)),
        ((0.36, 24), lying(0.205, -0.190), 0.022, (0.0190, 0.0054)),
        ((0.40, 166), lying(-0.238, -0.165), 0.044, (0.0220, 0.0070)),
        ((0.49, 172), lying(-0.226, -0.095), 0.085, (0.0180, 0.0050)),
    ]

    def ends(of, sunk):
        """Where a strand ends: on the back, so deep in it, or on the stone."""
        return tuple(end if isinstance(end[0], tuple) else on(*end, sunk) for end in of[:2])

    for each in strands:
        strand(slime, of_slime, ends(each, 0.90), each[2], each[3])
    # And along the slab's edge, where it runs over.
    for x, back, front in ((0.262, -0.225, 0.060), (-0.262, -0.230, 0.115)):
        strand(slime, of_slime, (((x, back, 0.424), 0.0), ((x, front, 0.418), 0.0)), 0.004, (0.0060, 0.0125))
    # Films between some of them.
    for one, two, drawn in ((2, 4, 0.72), (3, 1, 0.80), (6, 5, 0.62), (7, 8, 0.66)):
        # Their edges in the skin, where the strands stand on it.
        web(slime, of_slime, ends(strands[one], 0.6), ends(strands[two], 0.6), (strands[one][2], strands[two][2]), drawn)
    for end, long, size in (
        (on(0.93, 20), 0.050, 0.0090), (on(0.88, 165), 0.085, 0.0120), (on(0.82, 8), 0.070, 0.0110),
        (on(0.77, 176), 0.060, 0.0100), (on(0.71, 4), 0.090, 0.0120),
        (((0.262, 0.030, 0.412), 0.0), 0.070, 0.0120), (((0.262, -0.060, 0.412), 0.0), 0.040, 0.0090),
        (((-0.262, -0.020, 0.412), 0.0), 0.090, 0.0130), (((-0.262, 0.085, 0.412), 0.0), 0.045, 0.0090),
        (((-0.262, -0.200, 0.412), 0.0), 0.060, 0.0100), (((0.262, -0.190, 0.412), 0.0), 0.080, 0.0120),
    ):  # fmt: skip
        hanging(slime, of_slime, end, long, size)
    for at, reach, high in (
        ((0.226, -0.150, 0.443), (0.046, 0.075), 0.013),
        ((-0.226, -0.130, 0.443), (0.044, 0.085), 0.014),
        ((0.235, -0.430, 0.0), (0.095, 0.070), 0.009),
        ((-0.200, -0.470, 0.0), (0.110, 0.065), 0.010),
        ((-0.310, -0.300, 0.0), (0.060, 0.080), 0.008),
    ):
        pool(slime, of_slime, at, reach, high)

    parts = [
        meshkit.box_uv(body, 1.0),
        grown(limbs.build("Limbs", "hide", sharp=None), of_limbs),
        grown(cups.build("Cups", "hide_cups", sharp=None), of_cups),
        grown(slime.build("Slime", "slime", sharp=None), of_slime),
    ]
    return meshkit.join(parts, "Seat")
