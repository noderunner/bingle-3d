"""The sanctum's furniture of stone, for a game whose look asks for it (`[environment] pedestal`):
a pedestal cut to the board, which then has no table round it, and a seat for each player.

`pedestal` stands in its place, its top at height 0: the client draws it as wide and as deep as
the board's slab (`[pedestal] size` in `assets/environments/sanctum.toml` is what it is modelled
at). A slab moulded round its edge over a studded band; a body drawn in under it, on each long
side a lidded eye among its feelers in a carved frame and on each end a feeler coiled up; a stepped foot; at
each corner a tentacle that climbs from the foot and takes the slab's weight, and more that sprawl
along the foot. The stone is stone, and what grows on it alive: green, and wet (`kelp`).

`seat` stands on z = 0 about the origin, its sitter looking along +y (to the table): a block of
stone on a step, its back one great living tentacle that comes out of the floor behind it, rises
over the sitter's head and curls forward, suckers down its front (`hide`, which the client draws in
the paint of whoever sits there).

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


def eye(shape, feelers, side):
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
            limb(feelers, points, sizes, 3, 9, belly=(0, side, 0))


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
    limb(shape, root + points, [0.026, 0.021, *sizes], 3, 12, belly=(side, 0, 0))


def climber(shape, cups, sx, sy):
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
    frames = limb(shape, points, sizes, 5, 16, belly=way)
    # Suckers up its face, in two rows by turns.
    cupped(cups, frames, way, 3, 40, 0.42, 0.40)


def cupped(cups, frames, belly, first, last, apart, size, segments=10, flat=1.0):
    """Suckers down a tentacle's underside, in two rows by turns, each as far from the next as
    they are wide: `apart` each row from the middle (radians), `size` against its half width."""
    since, hand = 0.0, 1
    for (q, *_), (p, side, up, way, r) in zip(frames[first - 1 : last], frames[first : last + 1]):
        since += (p - q).length
        if since < r * size * 1.12:
            continue
        since, hand = 0.0, -hand
        out = Vector(belly(p) if callable(belly) else belly)
        a = math.atan2(out.dot(up), out.dot(side)) + apart * hand
        look = (side * math.cos(a) * flat + up * math.sin(a)).normalized()
        sucker(cups, p + (side * math.cos(a) + up * math.sin(a) * flat) * r * 0.99, look, r * size, segments)


def sprawler(shape, cups, points, sizes):
    """A tentacle that lies along the pedestal's foot and lifts its tip off it."""
    frames = limb(shape, points, sizes, 5, 14, belly=lambda p: (p.x * 0.2, p.y * 0.2, 1.0))
    cupped(cups, frames, lambda p: (p.x * 0.8, p.y * 0.8, 0.6), 4, len(frames) - 4, 0.40, 0.38)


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
    kelp, cups = Shape(), Shape()
    for side in (-1, 1):
        eye(carved, kelp, side)
        frame(carved, side)
        coil(kelp, side)
        for other in (-1, 1):
            climber(kelp, cups, side, other)
    hx, hy = SIZE[0] / 2, SIZE[1] / 2
    foot, lies = -0.735, 0.012
    # Along each side's foot, from beside a corner towards the middle, and up over its steps.
    for side in (-1, 1):
        for hand, reach in ((-1, 1.0), (1, 0.82)):
            x = lambda t: hand * side * (hx - 0.12 - t * reach)  # noqa: E731, B023
            y = lambda out: side * (hy + out)  # noqa: E731, B023
            points = [
                (x(-0.02), y(-0.17), -0.64), (x(0.02), y(-0.035), foot + 0.045), (x(0.09), y(lies + 0.012), foot), (x(0.16), y(lies + 0.004), foot + 0.004),
                (x(0.23), y(lies + 0.020), foot + 0.002), (x(0.30), y(lies), foot + 0.030), (x(0.355), y(-0.022), foot + 0.082),
                (x(0.385), y(-0.050), foot + 0.150), (x(0.370), y(-0.052), foot + 0.205), (x(0.335), y(-0.044), foot + 0.210), (x(0.325), y(-0.040), foot + 0.180),
            ]  # fmt: skip
            sprawler(kelp, cups, points, [0.050, 0.047, 0.043, 0.040, 0.036, 0.031, 0.026, 0.021, 0.016, 0.011, 0.006])
        # And one along each end.
        x = lambda out: side * (hx + out)  # noqa: E731, B023
        points = [
            (x(-0.17), side * 0.21, -0.64), (x(-0.035), side * 0.17, foot + 0.045), (x(0.026), side * 0.10, foot), (x(0.016), side * 0.03, foot + 0.004),
            (x(0.028), -side * 0.04, foot + 0.004), (x(0.008), -side * 0.10, foot + 0.040), (x(-0.020), -side * 0.135, foot + 0.100),
            (x(-0.044), -side * 0.13, foot + 0.150), (x(-0.040), -side * 0.10, foot + 0.165), (x(-0.036), -side * 0.092, foot + 0.140),
        ]  # fmt: skip
        sprawler(kelp, cups, points, [0.048, 0.045, 0.041, 0.037, 0.033, 0.028, 0.022, 0.016, 0.011, 0.006])
    relief = carved.build("Relief", "relief", sharp=60)
    obj = meshkit.box_uv(meshkit.join([stone, relief], "Pedestal"), 1.0)
    grown = kelp.build("Kelp", "kelp", sharp=None)
    suckers = cups.build("Cups", "kelp_cups", sharp=None)
    return meshkit.join([obj, grown, suckers], "Pedestal")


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

    limbs, cups = Shape(), Shape()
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
    cupped(cups, frames, front, 22, 78, 0.44, 0.27, 20, flat=0.52)
    # Roots, spread over the floor from behind it.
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
            limb(limbs, points, sizes, 4, 14, belly=(0, 0, -1))
    grown = limbs.build("Limbs", "hide", sharp=None)
    rims = cups.build("Cups", "hide_cups", sharp=None)
    return meshkit.join([meshkit.box_uv(body, 1.0), grown, rims], "Seat")
