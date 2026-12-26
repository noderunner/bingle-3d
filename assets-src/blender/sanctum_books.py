"""The old books on the sanctum's tomb, among its candles: a pile laid down anyhow, a smaller one, and
between them a great one open at two leaves of writing nobody can read.

Their shapes are Sculta's (https://github.com/wrong-nebula/sculta, 0.4.7), `../sculta/old_books.sculta`:
`$SCULTA`, else `sculta` on `PATH`. Here each is laid where it lies (`LYING`) and its parts given their
materials (`assets/environments/sanctum.toml`): the leathers are one picture in a tint for each book.

Its pictures (`pictures`, a part of the step `sanctum_surfaces`), in `textures/sanctum/`:
- `leather`: old leather, creased and rubbed pale, grey for what tints it; the same again at each edge;
- `leaves`: the edges of a book's leaves, pressed together;
- `script`: the two leaves the open book is open at, seen from straight above. The writing is in no
  alphabet: its letters are strokes made up here from a seed, and so is the sign on the right-hand leaf.

The same seed gives the same pictures."""

import math

import bpy
import numpy as np
from mathutils import Matrix, Vector

import common
import meshkit
from slab_button import shapes
from surfaces import encode, normal_from_height, periodic_noise

# The open leaves as `old_books.sculta` has them: half their width and half their height, in metres.
LEAF = (0.205, 0.141)

# What lies on the lid, from its middle: which book, in which leather, how far to the north (y) and out from
# the wall (x), how high, and how far it is turned (degrees). Each of a pile lies on the one under it, a
# hair over it.
LYING = [
    ("grand", "umber", 0.13, -0.50, 0.0, 83.0),
    ("plain", "oxblood", 0.16, -0.475, 0.0815, 108.0),
    ("squat", "moss", 0.12, -0.51, 0.1385, 61.0),
    ("open", "umber", 0.20, 0.02, 0.0008, 86.0),
    ("plain", "moss", -0.13, 0.53, 0.0, 24.0),
    ("squat", "oxblood", -0.11, 0.50, 0.0575, -9.0),
]


def build(x, y, top):
    """Lays them on a lid whose middle is at `x`, `y` and whose top is at `top`: one mesh for each material."""
    parts = {}
    for name, obj in shapes("old_books"):
        book, stuff = name.split("_")
        parts[book, stuff] = obj
    made = {}
    for n, (book, leather, out, north, up, turned) in enumerate(LYING):
        at = Matrix.Translation(Vector((x + out, y + north, top + 0.0006 + up))) @ Matrix.Rotation(math.radians(turned), 4, "Z")
        for (of, stuff), pattern in parts.items():
            if of != book:
                continue
            obj = bpy.data.objects.new(f"Old book {n + 1} {stuff}", pattern.data.copy())
            bpy.context.scene.collection.objects.link(obj)
            meshkit.triangulate(obj)
            material = f"tome_{leather if stuff == 'leather' else stuff}"
            meshkit.finish(obj, material, sharp=36.0)
            meshkit.box_uv(obj, 1.0)
            if stuff == "script":
                seen_from_above(obj)
            obj.data.transform(at)
            made.setdefault(material, []).append(obj)
    for obj in parts.values():
        bpy.data.objects.remove(obj)
    return [meshkit.join(objs, f"Old books {material}") for material, objs in made.items()]


def seen_from_above(obj):
    """The picture of the two leaves laid over all of it, its head away from the reader."""
    uv = obj.data.uv_layers["UVMap"]
    for loop in obj.data.loops:
        p = obj.data.vertices[loop.vertex_index].co
        uv.data[loop.index].uv = (0.5 + 0.5 * p.x / LEAF[0], 0.5 + 0.5 * p.y / LEAF[1])


# --- their pictures ----------------------------------------------------------------------------------


def out(name, kind):
    return common.output("textures", "sanctum", f"{name}_{kind}.jpg")


def leather():
    rng = np.random.default_rng(61)
    size = 512
    broad = periodic_noise(rng, size, [(1, 5, 1.0, 16), (5, 12, 0.5, 30)])
    grain = periodic_noise(rng, size, [(40, 90, 1.0, 120), (90, 150, 0.6, 90)])
    # Creases: where a smooth field crosses nothing, at two sizes.
    crease = np.zeros((size, size))
    for low, high, wide, deep in ((3, 9, 0.035, 1.0), (9, 24, 0.07, 0.6)):
        field = periodic_noise(rng, size, [(low, high, 1.0, 50)])
        crease = np.maximum(crease, deep * np.exp(-((field / wide) ** 2)))
    crease *= np.clip(0.55 + 0.8 * broad, 0.1, 1.0)
    rubbed = 1.0 / (1.0 + np.exp(-(broad + 0.35 * grain - 0.42) / 0.09))
    grey = 0.46 + 0.09 * broad + 0.07 * grain - 0.26 * crease + 0.30 * rubbed
    rgb = np.clip(grey, 0.03, 1.0)[..., None] * np.array([1.0, 0.95, 0.90])
    common.write_jpeg(out("leather", "albedo"), common.linear_to_srgb(rgb), 88)
    height = 0.0006 * broad + 0.0005 * grain - 0.0016 * crease
    common.write_jpeg(out("leather", "normal"), encode(normal_from_height(height, 0.8)), 88)


def leaves():
    rng = np.random.default_rng(67)
    size = 256
    lines = rng.standard_normal((size, 1))
    lines = 0.6 * lines + 0.4 * np.roll(lines, 1, 0)
    gaps = (rng.random((size, 1)) < 0.10) * rng.uniform(0.4, 1.0, (size, 1))
    stains = periodic_noise(rng, size, [(1, 5, 1.0, 14)])
    grey = 0.86 + 0.07 * lines - 0.34 * gaps + 0.10 * stains + 0.02 * rng.standard_normal((size, size))
    rgb = common.srgb_to_linear(np.array([0.78, 0.69, 0.51]))[None, None] * np.clip(grey, 0.2, 1.1)[..., None]
    common.write_jpeg(out("leaves", "albedo"), common.linear_to_srgb(rgb), 88)


class Leaf:
    """Ink on a sheet of so many texels: how much of it lies at each, black and red."""

    def __init__(self, width, height):
        self.size = (width, height)
        self.black = np.zeros((height, width))
        self.red = np.zeros((height, width))

    def stroke(self, points, wide, red=False, nib=0.7):
        """A line through these places (x to the right, y down, in texels), as wide as a pen's nib held
        aslant makes it: thin along the slant, thick across it."""
        ink = self.red if red else self.black
        for (ax, ay), (bx, by) in zip(points, points[1:]):
            dx, dy = bx - ax, by - ay
            long = math.hypot(dx, dy)
            if long < 1e-6:
                continue
            slant = abs(math.sin(math.atan2(dy, dx) + math.radians(38.0)))
            r = 0.5 * wide * (1.0 - nib + nib * slant)
            x0, x1 = int(max(min(ax, bx) - r - 2, 0)), int(min(max(ax, bx) + r + 3, self.size[0]))
            y0, y1 = int(max(min(ay, by) - r - 2, 0)), int(min(max(ay, by) + r + 3, self.size[1]))
            if x0 >= x1 or y0 >= y1:
                continue
            y, x = np.mgrid[y0:y1, x0:x1].astype(float)
            t = np.clip(((x - ax) * dx + (y - ay) * dy) / long**2, 0.0, 1.0)
            off = np.hypot(x - ax - t * dx, y - ay - t * dy)
            here = ink[y0:y1, x0:x1]
            np.maximum(here, np.clip(r + 0.5 - off, 0.0, 1.0), out=here)

    def ring(self, x, y, r, wide, red=False, start=0.0, end=360.0):
        n = max(int(r * abs(end - start) / 360.0), 14)
        turn = [math.radians(start + (end - start) * i / n) for i in range(n + 1)]
        self.stroke([(x + r * math.cos(a), y + r * math.sin(a)) for a in turn], wide, red, nib=0.0)


def bent(a, b, c, n=7):
    """A line from a to c, drawn towards b."""
    return [tuple((1 - t) ** 2 * p + 2 * t * (1 - t) * q + t * t * r for p, q, r in zip(a, b, c)) for t in (i / n for i in range(n + 1))]


def alphabet(rng, count=29):
    """So many letters, each a few strokes in a box 1 wide and 1 tall (y down): a stem or a bow, what
    crosses or hangs from it, and now and then a dot."""
    letters = []
    for _ in range(count):
        strokes = []
        x = rng.uniform(0.3, 0.7)
        kind = rng.integers(4)
        if kind == 0:
            strokes.append(bent((x, -0.25 * (rng.random() < 0.4)), (x + rng.uniform(-0.4, 0.4), 0.5), (x + rng.uniform(-0.2, 0.2), 1.0 + 0.4 * (rng.random() < 0.3))))
        elif kind == 1:
            strokes.append(bent((0.9, 0.1), (-0.5, 0.05), (0.15, 0.95)))
        elif kind == 2:
            strokes.append(bent((0.1, 0.15), (0.9, -0.3), (0.85, 0.5)) + bent((0.85, 0.5), (0.8, 1.2), (0.1, 0.9))[1:])
        else:
            strokes.append(bent((0.05, 0.25), (0.5, 1.6), (0.95, 0.2)))
        for _ in range(rng.integers(1, 3)):
            a, b = rng.uniform(0.0, 1.0, 2), rng.uniform(0.0, 1.0, 2)
            if np.hypot(*(a - b)) < 0.45:
                b = 1.0 - a
            strokes.append(bent(tuple(a), tuple(rng.uniform(-0.2, 1.2, 2)), tuple(b)))
        if rng.random() < 0.4:
            d = (rng.uniform(0.2, 0.8), -0.32)
            strokes.append([d, (d[0] + 0.10, d[1] + 0.06)])
        letters.append(strokes)
    return letters


def script():
    rng = np.random.default_rng(73)
    # Drawn half as large again as it is kept, so that its lines are smooth.
    wide, tall = 2304, 1584
    leaf = Leaf(wide, tall)
    letters = alphabet(rng)

    def letter(x, y, size, pen, red=False, turned=0.0):
        """One at `x`, `y`, its box's upper left corner, turned about it (radians)."""
        c, s = math.cos(turned), math.sin(turned)
        for strokes in letters[rng.integers(len(letters))]:
            at = [(px * size * 0.72, py * size) for px, py in strokes]
            leaf.stroke([(x + c * u - s * v, y + s * u + c * v) for u, v in at], pen, red)

    def written(x0, x1, y, size, pen, red=False):
        """A line of words from `x0` to `x1`, not quite level."""
        x, drift = x0, 0.0
        while x < x1 - size:
            for _ in range(rng.integers(2, 8)):
                if x > x1 - size * 0.7:
                    break
                drift = 0.8 * drift + rng.normal(0.0, 0.6)
                letter(x, y + drift, size * rng.uniform(0.92, 1.08), pen, red)
                x += size * rng.uniform(0.80, 0.98)
            x += size * rng.uniform(0.45, 0.75)

    half = wide // 2
    # The left-hand leaf: a page of writing round a great first letter, notes in red beside it.
    left, right = 250, half - 130
    big = 190
    leaf.stroke([(left, 170), (left + big, 170), (left + big, 170 + big), (left, 170 + big), (left, 170)], 5, True, 0.0)
    leaf.stroke([(left + 12, 182), (left + big - 12, 182), (left + big - 12, 158 + big), (left + 12, 158 + big), (left + 12, 182)], 2.5, False, 0.0)
    for strokes in letters[7]:
        leaf.stroke([(left + 46 + px * 100, 208 + py * 112) for px, py in strokes], 17, True)
    y = 178
    for row in range(24):
        beside = left + big + 34 if y < 170 + big + 10 else left
        end = right - (rng.uniform(80, 520) if row in (8, 17, 23) else rng.uniform(0, 26))
        written(beside, end, y, 27, 5.0, red=row in (0, 9))
        y += 51.5
    for y in (470, 760, 1130):
        for k in range(rng.integers(3, 6)):
            written(78, 78 + rng.uniform(90, 136), y + 34 * k, 16, 3.0, True)
        leaf.ring(120, y - 46, 24, 2.6, True)
        leaf.stroke([(120, y - 78), (120, y - 14)], 2.6, True, 0.0)
        leaf.stroke([(88, y - 46), (152, y - 46)], 2.6, True, 0.0)

    # The right-hand one: a sign within rings, an eye in the middle of it, and what it is for.
    x, y, r = half + 560, 590, 392
    for ring, pen in ((r, 6.0), (r - 14, 2.4), (r - 78, 2.4), (r - 90, 5.0)):
        leaf.ring(x, y, ring, pen)
    round_ = 44
    for i in range(round_):
        a = 2 * math.pi * i / round_
        if i % 11 != 5:
            letter(x + (r - 26) * math.sin(a) - 12 * math.cos(a), y - (r - 26) * math.cos(a) - 12 * math.sin(a), 38, 5.0, turned=a)
    points = [(x + (r - 92) * math.sin(2 * math.pi * k / 9), y - (r - 92) * math.cos(2 * math.pi * k / 9)) for k in range(9)]
    for k in range(9):
        leaf.stroke([points[k], points[(k + 4) % 9]], 4.2, False, 0.0)
        leaf.stroke([points[k], points[(k + 2) % 9]], 2.4, True, 0.0)
        leaf.ring(*points[k], 17, 9.0, k % 3 == 0)
    leaf.ring(x, y, 96, 4.0, True)
    for s in (-1, 1):
        leaf.stroke(bent((x - 84, y), (x, y + s * 86), (x + 84, y), 20), 6.0, False, 0.0)
        for k in range(-3, 4):
            foot = (x + 21 * k, y + s * (44 - 3.4 * k * k))
            leaf.stroke([foot, (foot[0] + 5 * k, foot[1] + s * 22)], 3.4, False, 0.0)
    leaf.ring(x, y, 27, 6.0)
    leaf.stroke([(x, y - 22), (x, y + 22)], 12.0, False, 0.0)
    for k, (dx, dy) in enumerate(((-450, -430), (450, -430), (-450, 400), (450, 400))):
        leaf.ring(x + dx, y + dy, 34, 3.0, k % 2 == 0, 40.0, 320.0)
        leaf.ring(x + dx, y + dy, 9, 7.0, k % 2 == 1)
    y = 1096
    for row in range(8):
        written(half + 130, wide - 230 - (520 if row == 7 else rng.uniform(0, 30)), y, 27, 5.0, red=row == 0)
        y += 51.5
    for k in range(5):
        written(wide - 190, wide - 190 + rng.uniform(70, 110), 1180 + 34 * k, 16, 3.0, True)

    # The vellum: yellowed, blotched, darker to its edges and into the gutter, a cup's ring and foxing on it.
    v, u = np.mgrid[0:tall, 0:wide].astype(float)
    broad = common.resize_to(np.repeat(periodic_noise(rng, 512, [(1, 6, 1.0, 24), (6, 20, 0.5, 50)])[..., None], 3, 2), wide, tall)[..., 0]
    fibre = rng.standard_normal((tall, wide))
    rim = np.minimum.reduce([u, wide - 1 - u, v, tall - 1 - v]) / 150.0 + 0.35 * broad
    gutter = np.abs(u - half) / 120.0
    grey = 1.0 + 0.10 * broad + 0.012 * fibre - 0.34 * np.exp(-np.clip(rim, 0.0, 9.0) * 2.0) - 0.45 * np.exp(-gutter * 1.6)
    stain = np.hypot(u - (half - 260), v - 1330)
    grey -= 0.13 * np.exp(-(((stain - 118) / 9.0) ** 2)) * np.clip(0.7 + broad, 0.0, 1.0) + 0.05 * (stain < 116)
    for _ in range(90):
        fx, fy, fr = rng.uniform(0, wide), rng.uniform(0, tall), rng.uniform(3, 11)
        x0, y0, reach = int(max(fx - 40, 0)), int(max(fy - 40, 0)), 80
        near = np.hypot(u[y0 : y0 + reach, x0 : x0 + reach] - fx, v[y0 : y0 + reach, x0 : x0 + reach] - fy)
        grey[y0 : y0 + reach, x0 : x0 + reach] -= 0.12 * np.exp(-((near / fr) ** 2))
    rgb = common.srgb_to_linear(np.array([0.86, 0.77, 0.58]))[None, None] * np.clip(grey, 0.1, 1.2)[..., None] ** np.array([1.0, 1.25, 1.7])
    # The ink has browned, and is thinner here and there.
    held = np.clip(0.86 + 0.22 * broad, 0.45, 0.97)
    for ink, paint in ((leaf.black, (0.16, 0.10, 0.07)), (leaf.red, (0.52, 0.10, 0.07))):
        rgb += (common.srgb_to_linear(np.array(paint)) - rgb) * (ink * held)[..., None]
    common.write_jpeg(out("script", "albedo"), common.linear_to_srgb(np.clip(common.resize_to(rgb, 1536, 1056), 0.0, 1.0)), 88)


def pictures():
    leather()
    leaves()
    script()
