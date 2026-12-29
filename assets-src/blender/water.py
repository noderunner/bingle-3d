"""The garden's water, and what is in it: the pond's bed, its surface, the stones round it, the lilies on
it and the carp under it; and the basin's thread of water and the drops it throws up. The client's shader
(`src/pond.rs`) makes them move: here is only what it moves.

And its two pictures: `water_ripples.png`, how the surface slopes (red, green) and the web of light it
throws on the bed (blue); and `pond_reflection_albedo.png`, what stands round the pond (`reflection`, made
with the garden's light, `garden_light.py`)."""

import math

import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

import common
import foliage
import meshkit
import yard
from foliage import Growth, mix, ramp
from meshkit import Shape
from yard import GROUND, LEVEL

# How many carp there are, and how the shader tells one from another (`uv_b.x`): in sixteenths.
CARP = 16
# The spout's end, and where its water comes down, about the basin's middle.
SPOUT = (-0.06, 0.03, 0.58)
LANDS = (-0.035, 0.020, 0.325)


def pond():
    """The bed and the surface, each out to the pond's edge."""
    wet = lambda x, y: yard.pond(x, y) > 0
    return [
        yard.fill("Pond bed", "pond_bed", 0.28, wet, yard.bed),
        yard.fill("Pond", "pond_water", 2.4, wet, lambda x, y: LEVEL, smooth=False),
    ]


def river_stones(share=None):
    """The stones Sculta made, mapped: all of them, or lighter ones for where they are small."""
    out = []
    for name, mesh in sorted(meshkit.sculpt("river_stones").items()):
        mesh.shade_smooth()
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        if share:
            meshkit.apply_modifier(obj, "DECIMATE", ratio=share)
        mesh = obj.data
        while mesh.uv_layers:
            mesh.uv_layers.remove(mesh.uv_layers[0])
        meshkit.box_uv(obj, 1.0)
        bpy.data.objects.remove(obj)
        mesh.materials.clear()
        mesh.materials.append(meshkit.slot("river_stone"))
        out.append(mesh)
    return out


def stones(large):
    """Rocks all round the pond's edge, shoulder to shoulder, half in the water: large and small by turns, with
    a second row of small ones behind in places, and smaller ones in the shallows. Where the edge is under
    the platform there are only those that can be seen. `large` is where still larger ones stand (`garden.py`)."""
    rng = meshkit.rng(67)
    big, small = river_stones(0.8), river_stones(0.42)
    at, total = yard.along(yard.POND)
    out = []

    def lay(kinds, p, turn, size, sink):
        out.append(
            foliage.stand(
                kinds[rng.randrange(len(kinds))],
                "Pond stone",
                (p.x, p.y, GROUND - sink),
                turn + rng.uniform(-0.5, 0.5) + (math.pi if rng.random() < 0.5 else 0.0),
                (size, size * rng.uniform(0.85, 1.12), size * rng.uniform(0.85, 1.25)),
                (rng.uniform(-0.14, 0.14), rng.uniform(-0.14, 0.14)),
            )
        )

    s = 0.0
    while s < total - 0.12:
        p, out_way, turn = at(s)
        size = rng.choice((0.72, 0.85, 1.0, 1.0, 1.2, 1.45, 1.8)) * rng.uniform(0.92, 1.08)
        step = 0.255 * size
        hidden = yard.under(p.x, p.y, 0.35)
        crowded = any(math.hypot(p.x - a, p.y - b) < 0.30 for a, b in large)
        if not hidden and not crowded:
            lay(big if size > 0.95 else small, p + out_way * rng.uniform(-0.10, 0.03), turn, size, rng.uniform(0.02, 0.05) * size)
            if rng.random() < 0.40:
                q = p + out_way * rng.uniform(0.17, 0.27)
                if yard.moss(q.x, q.y) > 0.02:
                    lay(small, q, turn, rng.uniform(0.45, 0.75), 0.02 - yard.moss_height(q.x, q.y))
            if rng.random() < 0.55:
                q = p - out_way * rng.uniform(0.20, 0.42)
                lay(small, q, turn, rng.uniform(0.40, 0.85), GROUND - yard.bed(q.x, q.y) - 0.02)
        s += step
    # A few that stand by themselves out in the water.
    for x, y, size in ((-3.05, 3.55, 1.7), (-2.72, 3.80, 1.0), (-4.35, -0.55, 1.5), (-2.75, -3.55, 1.6), (-3.05, -3.30, 0.9), (0.95, 4.25, 1.4)):
        lay(big, Vector((x, y)), 0.0, size, 0.10 + 0.02 * size)
        lay(big, Vector((x + 0.05, y - 0.04)), 1.0, size * 1.35, 0.34)
    print(f"  {len(out)} stones round the pond")
    return out


def edging():
    """A line of small stones between the sand and the moss."""
    rng = meshkit.rng(68)
    kinds = river_stones(0.30)
    at, total = yard.along(yard.SAND)
    out, s = [], 0.0
    while s < total:
        p, _, turn = at(s)
        size = rng.uniform(0.34, 0.52)
        if max(abs(p.x), abs(p.y)) < yard.FENCE - 0.05 and yard.pond(p.x, p.y) < -0.12:
            out.append(foliage.stand(kinds[rng.randrange(len(kinds))], "Edging", (p.x, p.y, GROUND + 0.012), turn + rng.uniform(-0.3, 0.3), (size, size * 0.85, size)))
        s += 0.30 * size + 0.01
    return out


# Where the lilies lie: the middle of each drift, how far it reaches and how many pads.
DRIFTS = [((-1.15, 4.55), 0.62, 26), ((-4.45, 2.75), 0.60, 24), ((1.25, 3.35), 0.42, 13), ((-4.75, -1.95), 0.55, 20), ((-2.05, -4.55), 0.62, 24), ((-3.15, 0.85), 0.32, 8)]


def lilies():
    """Water lilies in drifts: pads with a notch, veined, their edges turning up a little and some of them
    red; and one in a dozen in flower."""
    rng = meshkit.rng(53)
    pads = Growth()
    spots = []
    for (mx, my), spread, count in DRIFTS:
        tries = found = 0
        while found < count and tries < 900:
            tries += 1
            x, y = mx + rng.gauss(0, spread), my + rng.gauss(0, spread * 0.75)
            size = rng.uniform(0.070, 0.165)
            if yard.pond(x, y) < size + 0.16 or yard.under(x, y, -size):
                continue
            if all(math.hypot(x - a, y - b) > (size + s) * 0.84 for a, b, s in spots):
                spots.append((x, y, size))
                found += 1
    for n, (x, y, size) in enumerate(spots):
        pad(pads, rng, Vector((x, y, LEVEL + 0.006 + 0.0015 * (n % 5))), size, n)
    for x, y, size in rng.sample(spots, len(spots) // 11):
        flower(pads, rng, Vector((x + size * 0.9, y + size * 0.5, LEVEL + 0.012)), rng.uniform(0.066, 0.092))
    print(f"  {len(spots)} lily pads")
    return foliage.stand(pads.mesh("Lilies", "lily"), "Lilies", (0, 0, 0))


def pad(growth, rng, at, size, n, cup=0.055, notch=0.20, swing=0.004, tilt=Vector((0, 0, 1))):
    """A leaf that lies on the water, or, with a deep `cup` and no `notch`, a lotus's that stands over it."""
    turn, steps = rng.uniform(0, 2 * math.pi), 27 if notch else 17
    red = rng.random() ** 3 if notch else 0.0
    green = (mix(0.050, 0.150, red), mix(0.130, 0.080, red), 0.030) if notch else (0.075, 0.165, 0.070)
    light = rng.uniform(0.8, 1.2)
    right = tilt.orthogonal().normalized()
    over = tilt.cross(right)
    place = lambda a, r, up: tuple(at + right * (r * math.cos(a)) + over * (r * math.sin(a)) + tilt * up)
    verts, normals, tints = [tuple(at)], [tuple(tilt)], [tuple(c * light * 1.7 for c in green)]
    whole = 2 * math.pi - 2 * notch
    for share, lift, k in ((0.55, cup * 0.35 if not notch else 0.0, 1.0), (1.0, cup, 0.86)):
        for i in range(steps):
            a = turn + notch + whole * i / (steps - 1)
            r = size * share * (1.0 + 0.025 * math.sin(5 * a + n))
            if notch and i in (0, steps - 1):
                # The two corners beside the notch are round.
                r *= 0.93
            up = size * lift * (1.0 + 0.8 * math.sin(3 * a + n))
            verts.append(place(a, r, max(up, 0.0)))
            lean = 0.10 if notch else 0.45
            way = right * math.cos(a) + over * math.sin(a)
            normals.append(tuple((tilt - way * (lean * share)).normalized()))
            # Veins: every other ray paler.
            tints.append(tuple(c * light * k * (1.35 if i % 2 else 0.85) for c in green))
    faces = [(0, 1 + i, 2 + i) for i in range(steps - 1)]
    faces += [(1 + i, 1 + steps + i, 2 + steps + i, 2 + i) for i in range(steps - 1)]
    sides = [faces]
    if not notch:
        # Seen from beneath too, and as light there: the sun comes through it.
        sides.append([tuple(reversed(f)) for f in faces])
    for faces in sides:
        growth.put(verts, faces, [[(0.5, 0.5)] * len(f) for f in faces], normals, tints, [(0.0, swing)] * len(verts))


# Lotus stands in these places: the middle, how far it reaches, how many leaves.
LOTUS = [((-4.95, 0.75), 0.42, 13), ((0.35, 4.75), 0.36, 10), ((-4.35, -4.75), 0.46, 14)]


def growing():
    """What grows up out of the water: lotus, its leaves standing on their stalks over the flat ones; irises
    and sedge in clumps in the shallows; and horsetail."""
    rng = meshkit.rng(57)
    lotus = Growth()
    stood = []
    for (mx, my), spread, count in LOTUS:
        for n in range(count):
            for _ in range(60):
                x, y = mx + rng.gauss(0, spread), my + rng.gauss(0, spread * 0.8)
                if yard.pond(x, y) > 0.16 and all(math.hypot(x - a, y - b) > 0.15 for a, b in stood):
                    break
            stood.append((x, y))
            tall = rng.uniform(0.10, 0.46)
            lean = Vector((rng.uniform(-0.12, 0.12), rng.uniform(-0.12, 0.12), 0))
            foot, top = Vector((x, y, yard.bed(x, y))), Vector((x, y, LEVEL + tall)) + lean
            sways = lambda p: 0.022 * ramp(LEVEL, LEVEL + 0.5, p.z)
            # Under the water it is as dark as what is seen through that.
            surface = Vector((x, y, LEVEL))
            lotus.tube([foot, surface - Vector((0, 0, 0.02)), surface + Vector((0, 0, 0.004))], [0.006, 0.006, 0.006], 4, sways, tint=(0.018, 0.036, 0.016))
            lotus.tube([surface, surface.lerp(top, 0.5) - lean * 0.12, top], [0.006, 0.005, 0.004], 4, sways, tint=(0.09, 0.17, 0.06))
            if n % 5 == 3:
                flower(lotus, rng, top, rng.uniform(0.105, 0.13), swing=sways(top))
            else:
                face = (Vector((0, 0, 1)) + lean * 2.0 + Vector((rng.uniform(-0.3, 0.3), rng.uniform(-0.3, 0.3), 0))).normalized()
                pad(lotus, rng, top, rng.uniform(0.11, 0.21), n, cup=rng.uniform(0.16, 0.34), notch=0.0, swing=sways(top), tilt=face)
    out = [foliage.stand(lotus.mesh("Lotus", "lily"), "Lotus", (0, 0, 0))]

    iris = foliage.tufts("Iris", foliage.IRIS, 3, 6, (0.50, 0.80), (0.02, 0.24), 83)
    sedge = foliage.tufts("Water sedge", foliage.SEDGE, 2, 6, (0.36, 0.56), (0.05, 0.40), 84)
    horsetail = [horsetails(k) for k in range(2)]
    at, total = yard.along(yard.POND)
    # Clumps, with open water between them: (how far round the pond, what, how many, over how many metres).
    clumps = [
        (0.015, iris, 5, 0.9), (0.085, horsetail, 4, 0.7), (0.145, sedge, 3, 0.5), (0.205, iris, 5, 0.8), (0.262, horsetail, 3, 0.5), (0.300, sedge, 2, 0.4),
        (0.500, iris, 4, 0.7), (0.545, sedge, 3, 0.6), (0.600, horsetail, 5, 0.8), (0.655, iris, 6, 1.0), (0.720, sedge, 3, 0.6), (0.765, horsetail, 4, 0.7),
        (0.815, iris, 4, 0.7), (0.870, sedge, 3, 0.6), (0.915, iris, 5, 0.8), (0.960, horsetail, 3, 0.5),
    ]
    count = 0
    for share, which, many, over in clumps:
        for k in range(many):
            p, out_way, _ = at(share * total + over * (k / max(1, many - 1) - 0.5))
            p = p - out_way * rng.uniform(0.17, 0.46)
            if yard.under(p.x, p.y, -0.15):
                continue
            size = rng.uniform(0.85, 1.2)
            out.append(foliage.stand(which[rng.randrange(len(which))], "Water plants", (p.x, p.y, max(yard.bed(p.x, p.y), LEVEL - 0.16)), rng.uniform(0, 2 * math.pi), size))
            count += 1
    print(f"  {len(stood)} lotus leaves and flowers, {count} clumps in the shallows")
    return out


def horsetails(k):
    """Horsetail: a clump of bare green stems, jointed, each with a dark cone at its tip."""
    rng = meshkit.rng(85 + k)
    stems = Growth()
    for i in range(22):
        a, r = rng.uniform(0, 2 * math.pi), 0.13 * math.sqrt(rng.random())
        tall = rng.uniform(0.42, 0.86)
        foot = Vector((r * math.cos(a), r * math.sin(a), -0.02))
        lean = Vector((rng.uniform(-0.05, 0.05), rng.uniform(-0.05, 0.05), 0)) + foot * 0.4
        points, radii, tints = [], [], []
        joints = 6
        for j in range(joints + 1):
            t = j / joints
            p = foot + Vector((lean.x * t * t, lean.y * t * t, tall * t))
            for dz, shade in ((-0.004, 1.0), (0.004, 0.22)) if 0 < j < joints else ((0.0, 1.0),):
                points.append(p + Vector((0, 0, dz)))
                radii.append(0.0052 * (1.0 - 0.25 * t))
                tints.append(shade)
        points.append(points[-1] + Vector((0, 0, 0.022)))
        radii.append(0.0015)
        tints.append(0.35)
        light = rng.uniform(0.75, 1.1)
        stems.tube(points, radii, 4, lambda p: 0.012 * ramp(0.1, 0.9, p.z), v_scale=1.0)
        stems.tints[-len(points) * 4 :] = [(0.070 * light * s, 0.190 * light * s, 0.060 * light * s) for s in tints for _ in range(4)]
    return stems.mesh(f"Horsetail {k}", "lily")


def flower(growth, rng, at, size, swing=0.004):
    """A water lily: three rounds of pointed petals, opening less the nearer its middle, about a gold one."""
    pink = rng.random()
    for ring, (count, long, up) in enumerate(((9, 1.0, 0.30), (8, 0.88, 0.75), (6, 0.66, 1.15))):
        for k in range(count):
            a = 2 * math.pi * k / count + ring * 0.37 + rng.uniform(-0.08, 0.08)
            way = Vector((math.cos(a), math.sin(a), 0))
            side = Vector((-way.y, way.x, 0))
            tip = (way * math.cos(up) + Vector((0, 0, math.sin(up)))).normalized()
            over = tip.cross(side) * -1
            verts, tints = [], []
            for t, w, hollow in ((0.05, 0.05, 0.0), (0.50, 0.19, 0.05), (1.0, 0.0, -0.02)):
                for s in (-1, 1) if w else (0,):
                    p = at + tip * (size * long * t) + side * (size * w * s) + over * (size * hollow)
                    verts.append(tuple(p))
                    deep = pink * (1.0 - t * 0.7)
                    tints.append((0.86, mix(0.78, 0.30, deep), mix(0.76, 0.46, deep)))
            faces = [(0, 1, 3, 2), (2, 3, 4)]
            normal = tuple((over + Vector((0, 0, 0.8))).normalized())
            # From both sides.
            for side_ in (faces, [tuple(reversed(f)) for f in faces]):
                growth.put(verts, side_, [[(0.5, 0.5)] * len(f) for f in side_], [normal] * 5, tints, [(0.0, swing)] * 5)
    for k in range(7):
        a = 2 * math.pi * k / 7
        p, q = at + Vector((0, 0, size * 0.10)), Vector((math.cos(a), math.sin(a), 0)) * size * 0.16
        r = Vector((-q.y, q.x, 0)) * 0.45
        verts = [tuple(p), *(tuple(p + q + r * k + Vector((0, 0, size * 0.2))) for k in (-1, 1))]
        for face in ((0, 1, 2), (2, 1, 0)):
            growth.put(verts, [face], [[(0.5, 0.5)] * 3], [(0, 0, 1)] * 3, [(0.85, 0.52, 0.06)] * 3, [(0.0, swing)] * 3)


def carp():
    """The carp, all of them one mesh. The shader has them swim, so a point says where it is on its fish
    and not where it is in the pond: along it (`uv.x`, tail to nose), across it (`uv.y`, a fifth of a length
    to each side), above its middle (red, the same), whether it is a fin (green), whose it is (`uv_b.x`) and
    how long that one is, in metres (`uv_b.y`). They are laid about the pond heading east, so that the
    mesh's bounds are the pond's and its normals the fish's own."""
    rng = meshkit.rng(59)
    fish = Growth()
    body = [(0.17, 0.012, 0.022), (0.25, 0.022, 0.034), (0.37, 0.046, 0.055), (0.50, 0.070, 0.074), (0.64, 0.080, 0.080), (0.77, 0.075, 0.072), (0.88, 0.058, 0.054), (0.955, 0.034, 0.034), (1.0, 0.010, 0.014)]
    sides = 8
    for k in range(CARP):
        a = 2 * math.pi * k / CARP
        mid = Vector((-1.9 + 3.9 * math.cos(a), 0.3 + 5.0 * math.sin(a), LEVEL - 0.14))
        long = rng.uniform(0.32, 0.54)

        def add(points, faces, normals, fin, k=k, mid=mid, long=long):
            verts = [tuple(mid + Vector(((t - 0.5) * long, y * long, z * long))) for t, y, z in points]
            uv = [(t, y / 0.4 + 0.5) for t, y, _ in points]
            tints = [(min(1.0, max(0.0, z / 0.4 + 0.5)), fin, 0.0) for _, _, z in points]
            fish.put(verts, faces, [[uv[i] for i in f] for f in faces], normals, tints, [(k / 16 + 1 / 32, long)] * len(verts))

        def sheet(points, faces, normal, add=add):
            for way in (faces, [tuple(reversed(f)) for f in faces]):
                add(points, way, [normal] * len(points), 1.0)

        points, normals = [], []
        for t, w, h in body:
            for s in range(sides):
                b = 2 * math.pi * (s + 0.5) / sides
                points.append((t, w * math.cos(b), h * math.sin(b)))
                normals.append(tuple(Vector((0.0, math.cos(b) / max(w, 0.02), math.sin(b) / max(h, 0.02))).normalized()))
        faces = []
        for r in range(len(body) - 1):
            for s in range(sides):
                n = (s + 1) % sides
                faces.append((r * sides + s, r * sides + n, (r + 1) * sides + n, (r + 1) * sides + s))
        add(points, faces, normals, 0.0)

        # Fins, seen from both sides: a tail in two lobes that lean apart, two at the breast, one on the back.
        for lobe in (-1, 1):
            tail = [(0.19, 0.0, 0.0), (0.09, 0.030 * lobe, 0.035 * lobe), (-0.02, 0.085 * lobe, 0.075 * lobe), (0.05, 0.012 * lobe, 0.015 * lobe)]
            sheet(tail, [(0, 1, 3), (1, 2, 3)], (0, 0, 1))
            fin = [(0.76, 0.062 * lobe, -0.02), (0.70, 0.150 * lobe, -0.035), (0.60, 0.165 * lobe, -0.04), (0.67, 0.066 * lobe, -0.025)]
            sheet(fin, [(0, 1, 2), (0, 2, 3)], (0, 0, 1))
        back = [(0.66, 0.0, 0.074), (0.58, 0.0, 0.118), (0.40, 0.0, 0.080), (0.42, 0.0, 0.052)]
        sheet(back, [(0, 1, 2), (0, 2, 3)], (0, 0.3, 0.9))
    return foliage.stand(fish.mesh("Carp", "carp"), "Carp", (0, 0, 0))


def basin(at, ground):
    """The basin's water, round where the thread comes down in it; the thread; and the drops."""
    x, y = at
    surface = Shape()
    # From its edge inwards: so it faces up.
    surface.add(*meshkit.lathe([(0.215, LANDS[2]), (0.10, LANDS[2]), (0.0, LANDS[2])], 20))
    surface.uvs = [[(surface.verts[k][0], surface.verts[k][1]) for k in f] for f in surface.faces]
    top = surface.build("Basin water", "basin_water", smooth=False)
    top.location = Vector((x, y, ground))

    # It leaves the spout as a lip as wide as the cane's hollow, draws together, and is thinner the faster it falls.
    thread = Growth()
    points, radii = [], []
    for i in range(13):
        t = i / 12
        points.append((mix(SPOUT[0], LANDS[0], t), mix(SPOUT[1], LANDS[1], t), mix(SPOUT[2] - 0.004, LANDS[2] - 0.004, t * t)))
        radii.append(mix(0.0088, 0.0044, ramp(0.0, 0.45, t)) * mix(1.0, 0.86, t) + 0.0007 * math.sin(i * 2.1))
    thread.tube(points, radii, 8, tint=(1, 1, 1), v_scale=1.0, u_repeats=1.0)
    # And the drops: each about where the thread lands, for the shader to throw. `uv_b`: its number, from 1,
    # in thirty-seconds, and how large it is, in metres.
    rng = meshkit.rng(73)
    for k in range(18):
        r = rng.uniform(0.0016, 0.0034)
        corners = [Vector(v) for v in ((1, 0, 0), (0, 1, 0), (-1, 0, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))]
        verts = [tuple(Vector(LANDS) + c * r) for c in corners]
        faces = [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4), (1, 0, 5), (2, 1, 5), (3, 2, 5), (0, 3, 5)]
        thread.put(verts, faces, [[(0.5, 0.0)] * 3 for _ in faces], [tuple(c) for c in corners], [(1, 1, 1)] * 6, [((k + 1) / 32, r)] * 6)
    return [top, foliage.stand(thread.mesh("Trickle", "trickle"), "Trickle", (x, y, ground))]


# --- Pictures ----------------------------------------------------------------------------------


def ripples():
    """How still water slopes in a light air, and the light it gathers on what is under it: rays sent down
    through the surface, each bent as its slope bends it, and counted where they come down. Both repeat."""
    from surfaces import periodic_noise

    size = 512
    rng = np.random.default_rng(21)
    height = periodic_noise(rng, size, [(1, 3, 1.0, 9), (3, 8, 0.42, 26), (8, 18, 0.10, 44)])
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * 0.5
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * 0.5
    slope = np.stack([dx, dy], -1)
    slope /= 3.0 * slope.std()

    fine = 2048
    swell = periodic_noise(np.random.default_rng(22), fine, [(2, 5, 1.0, 14), (5, 10, 0.28, 20)])
    sx = (np.roll(swell, -1, 1) - np.roll(swell, 1, 1)) * 0.5 * fine
    sy = (np.roll(swell, -1, 0) - np.roll(swell, 1, 0)) * 0.5 * fine
    bends = 0.0042
    j, i = np.mgrid[0:fine, 0:fine]
    u = ((i + 0.5) / fine + sx * bends) % 1.0
    v = ((j + 0.5) / fine + sy * bends) % 1.0
    where = (v * size).astype(int) % size * size + (u * size).astype(int) % size
    light = np.bincount(where.ravel(), minlength=size * size).reshape(size, size) / (fine / size) ** 2
    for axis in (0, 1):
        light = (np.roll(light, 1, axis) + 2 * light + np.roll(light, -1, axis)) / 4
    print(f"  the web of light: {np.percentile(light, 5):.2f} at its darkest, {np.percentile(light, 99):.2f} at its brightest")
    # A quarter of it: 1 is as bright as with no water over it.
    rgb = np.concatenate([slope * 0.5 + 0.5, light[..., None] / 4.0], -1)
    common.write_png(common.output("textures", "garden", "water_ripples.png"), np.clip(rgb, 0, 1))


# The picture of what is round the pond: a disc, straight up in its middle and the horizon near its edge
# (`RIM` of the way there), so that it has no seam; how large; and how far off a thing is, a share of this many metres,
# in its alpha.
RIM, REFLECTION, REACHES = 0.92, 1024, 20.0
# What is brighter than this in it is not told apart from it: the sky about the sun.
BRIGHTEST = 2.5


def reflection(color, far):
    """Lays a panorama (its middle the far side, as Blender renders one that looks north) and the distances
    in it out as that disc."""
    n = REFLECTION
    t = ((np.arange(n) + 0.5) / n * 2.0 - 1.0) / RIM
    # In the client's axes: x to the right, z towards the player down the picture.
    x, z = np.meshgrid(t, t)
    r2 = x * x + z * z
    y = (1.0 - r2) / (1.0 + r2)
    k = 1.0 + y
    d = np.stack([x * k, y, z * k], -1)
    h, w = far.shape
    col = (np.arctan2(d[..., 0], -d[..., 2]) / (2 * math.pi) + 0.5) * w - 0.5
    row = (0.5 - np.arcsin(np.clip(d[..., 1], -1, 1)) / math.pi) * h - 0.5

    def sample(img):
        c0, r0 = np.floor(col).astype(int), np.clip(np.floor(row).astype(int), 0, h - 2)
        fc, fr = (col - c0), np.clip(row - r0, 0, 1)
        if img.ndim == 3:
            fc, fr = fc[..., None], fr[..., None]
        a = img[r0, c0 % w] * (1 - fc) + img[r0, (c0 + 1) % w] * fc
        b = img[r0 + 1, c0 % w] * (1 - fc) + img[r0 + 1, (c0 + 1) % w] * fc
        return a * (1 - fr) + b * fr

    rgb = common.linear_to_srgb(np.clip(sample(color) / BRIGHTEST, 0, 1))
    alpha = np.clip(sample(np.minimum(far, REACHES)) / REACHES, 0.01, 1.0)
    common.write_png(common.output("textures", "garden", "pond_reflection_albedo.png"), np.concatenate([rgb, alpha[..., None]], -1), as_given=True)


def run():
    ripples()
