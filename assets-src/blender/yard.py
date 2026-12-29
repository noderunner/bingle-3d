"""The garden's ground: where its pond ends and its sand begins, and the meshes between those lines.

The yard is a square inside the fence, in three parts. The **pond** has nearly half of it, round to the
west and the north and in under the platform. The **sand** has about a third, east and south: raked gravel
and rocks, and nothing that grows. The **moss** has what is left, a bank along the fence and the corner
the maple stands in, and everything planted stands there. Two closed lines say which is which (`POND`,
`SAND`); `shares` measures what they come to.

Blender's axes, metres: x to the player's right, y away from the player."""

import functools
import math

import numpy as np
from mathutils import Vector, noise
from mathutils.geometry import delaunay_2d_cdt

import meshkit
from meshkit import Shape

# The tatami's platform is `DECK` across; the gravel lies at `GROUND`; the fence stands `FENCE` out.
DECK = 4.5
GROUND = -0.80
FENCE = 6.5
# How high the pond stands, and how deep it is.
LEVEL = GROUND - 0.07
DEEP = 0.52

_POND = [
    (-4.95, 4.75), (-3.6, 5.60), (-1.7, 5.45), (0.2, 5.70), (1.85, 5.20), (2.40, 3.85), (2.05, 2.55), (1.95, 1.2),
    (1.80, -0.3), (1.45, -1.7), (0.42, -2.70), (0.25, -3.8), (-0.10, -4.90), (-1.4, -5.75), (-3.3, -5.95), (-5.00, -5.60),
    (-5.90, -4.2), (-5.80, -1.8), (-6.05, 0.3), (-5.80, 2.4), (-5.70, 3.7),
]
_SAND = [
    (0.4, 2.2), (1.9, 2.72), (2.9, 2.45), (3.9, 2.60), (4.9, 2.25), (5.7, 2.60), (7.6, 2.5), (8.2, -2.0), (7.6, -7.6), (3.0, -8.0),
    (0.4, -7.4), (0.0, -6.1), (-0.5, -5.2), (-0.8, -3.0), (-0.4, 0.0),
]


def curve(points, step=0.14):
    """A closed line through these points, as a hand would draw it: a point every `step` metres or so."""
    out = []
    n = len(points)
    for i in range(n):
        p0, p1, p2, p3 = (Vector(points[(i + k) % n]) for k in (-1, 0, 1, 2))
        count = max(2, round((p2 - p1).length / step))
        for k in range(count):
            t = k / count
            p = 0.5 * (2 * p1 + (p2 - p0) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t + (3 * p1 - p0 - 3 * p2 + p3) * t**3)
            out.append((p.x, p.y))
    # Anticlockwise, so that its left is its inside.
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(out, out[1:] + out[:1]))
    return out if area > 0 else out[::-1]


POND = curve(_POND)
SAND = curve(_SAND)


def _depths(outline):
    a = np.array(outline)
    return a, np.roll(a, -1, 0) - a


@functools.lru_cache(maxsize=200_000)
def _within(which, x, y):
    outline = POND if which == "pond" else SAND
    a, d = _LINES[which]
    p = np.array((x, y)) - a
    t = np.clip((p * d).sum(1) / (d * d).sum(1), 0.0, 1.0)[:, None]
    far = float(np.sqrt(((p - d * t) ** 2).sum(1).min()))
    return far if meshkit.inside(outline, x, y) else -far


_LINES = {"pond": _depths(POND), "sand": _depths(SAND)}


def pond(x, y):
    """How far inside the pond's edge a point is, in metres; less than nothing outside it."""
    return _within("pond", round(x, 4), round(y, 4))


def sand(x, y):
    """The same of the sand, where the pond is not."""
    return min(_within("sand", round(x, 4), round(y, 4)), -pond(x, y))


def moss(x, y):
    """The same of the moss: what is neither, inside the fence."""
    return min(FENCE - max(abs(x), abs(y)), -pond(x, y), -_within("sand", round(x, 4), round(y, 4)))


def under(x, y, by=0.0):
    """Whether a point is under the platform, `by` metres in from its edge."""
    return max(abs(x), abs(y)) < DECK / 2 - by


def moss_height(x, y):
    """How high the moss lies over the gravel: from nothing at its edges, in low swells."""
    edge = min(-pond(x, y), -_within("sand", round(x, 4), round(y, 4)))
    if edge <= 0.0:
        return 0.0
    rise = min(1.0, edge / 0.9)
    rise = rise * (2.0 - rise)
    return rise * (0.13 + 0.07 * noise.noise(Vector((x * 0.8, y * 0.8, 3.0))) + 0.02 * noise.noise(Vector((x * 3.1, y * 3.1, 9.0))))


def height(x, y):
    """The top of whatever ground is there."""
    return GROUND + (moss_height(x, y) if moss(x, y) > 0 else 0.0)


def bed(x, y):
    """The pond's bottom: a steep bank and then nearly flat."""
    d = max(0.0, pond(x, y))
    return GROUND - DEEP * (1.0 - math.exp(-d / 0.38)) + 0.05 * noise.noise(Vector((x * 1.3, y * 1.3, 4.0))) * min(1.0, d)


def fill(name, material, spacing, keep, z, uv=lambda x, y: (x, y), reach=FENCE, smooth=True):
    """A mesh of all the ground `keep` says yes to, its edges exactly the pond's, the sand's and the
    yard's, and a point about every `spacing` metres inside them."""
    verts, edges = [], []
    square = [(-reach, -reach), (reach, -reach), (reach, reach), (-reach, reach)]
    for line in (POND, SAND, square):
        base = len(verts)
        verts += [Vector(p) for p in line]
        edges += [(base + i, base + (i + 1) % len(line)) for i in range(len(line))]
    lines = np.array([p for line in (POND, SAND) for p in line])
    rng = meshkit.rng(31)
    n = int(math.ceil(2 * reach / spacing))
    for j in range(1, n):
        for i in range(1, n):
            x = -reach + 2 * reach * (i + rng.uniform(-0.22, 0.22)) / n
            y = -reach + 2 * reach * (j + rng.uniform(-0.22, 0.22)) / n
            if ((lines - (x, y)) ** 2).sum(1).min() > (0.55 * min(spacing, 0.3)) ** 2:
                verts.append(Vector((x, y)))
    points, _, faces, *_ = delaunay_2d_cdt(verts, edges, [], 0, 1e-5)
    kept, index, out, used = [], {}, [], []
    for f in faces:
        x, y = sum(points[k].x for k in f) / 3, sum(points[k].y for k in f) / 3
        if max(abs(x), abs(y)) > reach or not keep(x, y):
            continue
        a, b, c = (points[k] for k in f)
        if (b - a).cross(c - a) < 0:
            f = f[::-1]
        for k in f:
            if k not in index:
                index[k] = len(used)
                p = points[k]
                used.append((p.x, p.y, z(p.x, p.y)))
        kept.append(tuple(index[k] for k in f))
    for f in kept:
        out.append([uv(used[k][0], used[k][1]) for k in f])
    return Shape().add(used, kept, out).build(name, material, smooth=smooth, sharp=None)


def along(outline, start=0.0):
    """Walks a closed line: a function from metres along it to the point there and the way out of it."""
    pts = [Vector(p) for p in outline]
    lengths = [(pts[(i + 1) % len(pts)] - pts[i]).length for i in range(len(pts))]
    total = sum(lengths)
    ends = np.cumsum(lengths)

    def at(s):
        s = (s + start) % total
        i = min(int(np.searchsorted(ends, s, side="right")), len(pts) - 1)
        a, b = pts[i], pts[(i + 1) % len(pts)]
        t = (s - (ends[i] - lengths[i])) / lengths[i]
        way = (b - a).normalized()
        return a.lerp(b, t), Vector((way.y, -way.x)), math.atan2(way.y, way.x)

    return at, total


def scatter(rng, room, apart, tries, within=FENCE):
    """Places at random, each `apart(x, y)` from every other: as many as there is `room(x, y)` for."""
    out = []
    for _ in range(tries):
        x, y = rng.uniform(-within, within), rng.uniform(-within, within)
        if not room(x, y):
            continue
        gap = apart(x, y)
        if all((x - a) ** 2 + (y - b) ** 2 > ((gap + g) / 2) ** 2 for a, b, g in out):
            out.append((x, y, gap))
    return out


def shares(n=260):
    """How much of the yard is pond, sand and moss."""
    count = [0, 0, 0]
    for j in range(n):
        for i in range(n):
            x, y = (((k + 0.5) / n * 2 - 1) * FENCE for k in (i, j))
            count[0 if meshkit.inside(POND, x, y) else 1 if meshkit.inside(SAND, x, y) else 2] += 1
    return [c / n / n for c in count]


def run():
    print("  pond {:.0%}, sand {:.0%}, moss {:.0%}".format(*shares()))
