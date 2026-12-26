"""What the sanctum is made of (`textures/sanctum/`): two scanned CC0 surfaces resized as
`surfaces.py` does the garden's, and what no scan gives, drawn here with numpy.

Scanned: the floor's flagstones and the walls' ashlar, each `<name>_{albedo,normal,arm}.jpg`.

Drawn here:
- `books`: the spines of fifteen old books side by side, each a column of the picture (leather,
  raised bands, gilt lines and a label), and a sixteenth of the pages' edges, for `sanctum.py` to
  map each book onto;
- `lattice`: a window's lead cames in diamonds, cut out (PNG with alpha): the glass is the clear
  part, and the moon's light comes through it in the same pattern;
- `mist`: soft clouds that repeat, white with their thickness in alpha, for the layers of mist
  that drift over the floor;
- `carved`: the dark stone the pedestal and its seats are cut from, which repeats: basalt worked
  with a point, veined, a bloom of green in its hollows (albedo, relief and arm);
- `hide`: a tentacle's skin, grey for what tints it: pale and creased underneath, warty and
  blotched on its back (albedo, relief and arm);
- `cup`: a sucker of it, from its root over its lip into its cup;
- `beam`: the moonlight seen in the air: bright down its middle and fading to each side, and in
  at its ends;
- `leather`, `leaves` and `script`: the old books on the tomb (`sanctum_books.py`).

The same seed gives the same picture."""

import math

import numpy as np

import common
import sanctum_books
from surfaces import encode, normal_from_height, periodic_noise

# name: (source prefix, source resolution, albedo size, normal size, arm size)
SCANS = {
    "floor": ("monastery_stone_floor", "2k", 1024, 1024, 512),
    "wall": ("medieval_blocks_03", "2k", 1024, 1024, 512),
}

# The books: how many spines the picture holds, and the leathers they are bound in (sRGB).
SPINES = 15
LEATHERS = [
    (0.36, 0.08, 0.07),
    (0.10, 0.20, 0.13),
    (0.10, 0.12, 0.24),
    (0.32, 0.18, 0.09),
    (0.07, 0.06, 0.05),
    (0.52, 0.36, 0.20),
    (0.25, 0.10, 0.18),
    (0.48, 0.20, 0.14),
    (0.28, 0.27, 0.13),
]
GOLD = np.array([0.80, 0.60, 0.26])
PAGES = np.array([0.80, 0.74, 0.60])


def out(name, kind, ext="jpg"):
    return common.output("textures", "sanctum", f"{name}_{kind}.{ext}")


def scan(prefix, kind, res):
    return common.read_image(common.source(f"{prefix}_{kind}_{res}.jpg"))[..., :3]


def scans():
    for name, (prefix, res, albedo_size, normal_size, arm_size) in SCANS.items():
        albedo = common.srgb_to_linear(scan(prefix, "diff", res))
        albedo = common.resize(albedo, albedo_size)
        # Less color than the scans: the light gives what color there is.
        grey = albedo.mean(-1, keepdims=True)
        albedo = grey * 0.45 + albedo * 0.55
        common.write_jpeg(out(name, "albedo"), common.linear_to_srgb(albedo), 88)
        common.write_jpeg(out(name, "normal"), common.resize(scan(prefix, "nor_gl", res), normal_size), 90)
        common.write_jpeg(out(name, "arm"), common.resize(scan(prefix, "arm", res), arm_size), 88)


def books():
    """Fifteen spines and the pages' edges, each a column 64 texels wide and 512 tall: the spine
    runs up the column, its head at the top."""
    rng = np.random.default_rng(31)
    w, h = 64, 512
    pic = np.zeros((h, w * (SPINES + 1), 3))
    y = (np.arange(h) + 0.5) / h
    x = (np.arange(w) + 0.5) / w
    # A spine is rounded: darker towards its edges.
    round_ = (0.55 + 0.45 * np.sin(math.pi * x) ** 0.6)[None, :, None]
    for i in range(SPINES):
        leather = common.srgb_to_linear(np.array(LEATHERS[rng.integers(len(LEATHERS))]))
        grain = 1.0 + 0.10 * rng.standard_normal((h, w)) + 0.06 * rng.standard_normal((h // 8, 1)).repeat(8, 0)
        wear = 1.0 + 0.25 * (np.abs(x - 0.5)[None, :] > 0.42)
        col = leather[None, None, :] * grain[..., None] * wear[..., None] * round_
        bands = rng.integers(3, 6)
        top, bottom = 0.08, 0.92
        marks = np.linspace(top, bottom, bands + 1)
        gilt = rng.random() < 0.7
        for m in marks:
            d = np.abs(y - m)
            ridge = (d < 0.010)[:, None, None]
            col = np.where(ridge, col * 0.55, col)
            lit = ((y > m - 0.013) & (y < m - 0.010))[:, None, None]
            col = np.where(lit, col * 1.7, col)
            if gilt:
                line = ((d > 0.018) & (d < 0.023))[:, None, None]
                col = np.where(line, common.srgb_to_linear(GOLD)[None, None, :], col)
        # A label between the first two bands: darker leather framed in gold, a title in gilt.
        if bands >= 3 and rng.random() < 0.75:
            a, b = marks[0] + 0.035, marks[1] - 0.035
            inside = ((y > a) & (y < b))[:, None] & (np.abs(x - 0.5) < 0.36)[None, :]
            label = common.srgb_to_linear(np.array(LEATHERS[rng.integers(len(LEATHERS))])) * 0.6
            col = np.where(inside[..., None], label[None, None, :] * round_, col)
            frame = inside & ~(((y > a + 0.006) & (y < b - 0.006))[:, None] & (np.abs(x - 0.5) < 0.31)[None, :])
            col = np.where(frame[..., None], common.srgb_to_linear(GOLD)[None, None, :] * 0.8, col)
            rows = rng.integers(1, 3)
            for r in range(rows):
                cy = a + (b - a) * (r + 1) / (rows + 1)
                title = ((np.abs(y - cy) < 0.004)[:, None] & (np.abs(x - 0.5) < 0.22)[None, :])
                title &= rng.random((1, w)) < 0.8
                col = np.where(title[..., None], common.srgb_to_linear(GOLD)[None, None, :], col)
        pic[:, i * w : (i + 1) * w] = col
    # The pages' edges: cream, darker where the leaves press together, and foxed.
    edges = common.srgb_to_linear(PAGES)[None, None, :] * (0.85 + 0.15 * np.sin(np.arange(w) * 2.4)[None, :, None])
    fox = 1.0 - 0.18 * (rng.random((h, w)) < 0.02)[..., None]
    pic[:, SPINES * w :] = edges * fox
    pic = common.resize_to(pic, 1024, 512)
    # The picture's top row is v = 1 in the mesh's mapping: the spine's head.
    common.write_jpeg(out("books", "albedo"), common.linear_to_srgb(np.clip(pic, 0, 1)), 90)


def lattice():
    """Lead cames in diamonds, two across and two up: alpha 1 where the lead is."""
    size = 256
    t = (np.arange(size) + 0.5) / size
    u, v = np.meshgrid(t, t)
    # Distance to the nearest line of each diagonal family, in texels.
    a = np.abs(((u + v) * 2.0) % 1.0 - 0.5)
    b = np.abs(((u - v) * 2.0) % 1.0 - 0.5)
    d = np.minimum(0.5 - a, 0.5 - b) * size / (2.0 * math.sqrt(2.0))
    lead = np.clip(1.0 - (d - 3.0) / 1.5, 0.0, 1.0)
    shade = 0.55 + 0.45 * np.clip(1.0 - d / 4.5, 0.0, 1.0)
    rgba = np.stack([shade, shade, shade, lead], -1)
    common.write_png(out("lattice", "albedo", "png"), rgba)


def mist():
    """Soft cloud, the same again at each edge: white, its thickness in alpha."""
    rng = np.random.default_rng(41)
    n = periodic_noise(rng, 512, [(1, 3, 1.0, 14), (3, 7, 0.45, 30), (7, 16, 0.15, 50)])
    n = (n - n.min()) / (n.max() - n.min())
    alpha = np.clip((n - 0.30) / 0.55, 0.0, 1.0) ** 1.4
    rgba = np.stack([np.ones_like(alpha)] * 3 + [alpha], -1)
    common.write_png(out("mist", "albedo", "png"), rgba)


def carved():
    """Dark stone cut with a point: the same again at each edge, a metre across."""
    rng = np.random.default_rng(47)
    size = 1024
    broad = periodic_noise(rng, size, [(1, 4, 1.0, 14), (4, 9, 0.5, 30)])
    grain = periodic_noise(rng, size, [(30, 70, 1.0, 70), (70, 160, 0.7, 90)])
    # The point's marks: short pits scattered over it, each a little hollow along one way.
    pits = np.zeros((size, size))
    span = 13
    v, u = np.mgrid[-span : span + 1, -span : span + 1].astype(float)
    for _ in range(5200):
        a = 0.9 + rng.normal(0.0, 0.35)
        along, over = u * math.cos(a) + v * math.sin(a), -u * math.sin(a) + v * math.cos(a)
        mark = np.exp(-((along / rng.uniform(3.5, 7.0)) ** 2) - (over / rng.uniform(1.2, 2.2)) ** 2)
        y, x = rng.integers(0, size, 2)
        rows, cols = (y + np.arange(-span, span + 1)) % size, (x + np.arange(-span, span + 1)) % size
        at = np.ix_(rows, cols)
        pits[at] = np.maximum(pits[at], mark * rng.uniform(0.5, 1.0))
    # Veins: where a smooth field crosses nothing.
    field = periodic_noise(rng, size, [(1, 5, 1.0, 16), (5, 12, 0.35, 26)])
    vein = np.exp(-((field / 0.012) ** 2)) * np.clip(broad + 0.55, 0.0, 1.0)
    height = 0.0026 * broad + 0.00045 * grain - 0.0012 * pits - 0.0008 * vein
    common.write_jpeg(out("carved", "normal"), encode(normal_from_height(height, 1.0)), 88)
    stone = np.array([0.235, 0.215, 0.240])
    pale, moss = np.array([0.46, 0.43, 0.43]), np.array([0.150, 0.225, 0.170])
    shade = 1.0 + 0.22 * broad + 0.16 * grain - 0.30 * pits
    rgb = stone[None, None] * shade[..., None]
    rgb += (pale - rgb) * (0.42 * vein)[..., None]
    green = np.clip((-broad - 0.12) / 0.45, 0.0, 1.0) * (0.55 + 0.45 * pits)
    rgb += (moss * (1.0 + 0.2 * grain)[..., None] - rgb) * (0.60 * green)[..., None]
    # Light enough for the carving to show under the slab, where only the candles reach.
    common.write_jpeg(out("carved", "albedo"), np.clip(rgb * 1.6, 0.0, 1.0), 88)
    arm = np.stack([1.0 - 0.45 * pits, 0.66 + 0.14 * broad + 0.10 * pits + 0.10 * green, np.zeros((size, size))], -1)
    common.write_jpeg(out("carved", "arm"), common.resize(np.clip(arm, 0.0, 1.0), 512), 88)


def hide():
    """A tentacle's skin, grey for the client to color: across (u) once round it, from the
    middle of its underside; up (v) as far along it as it is round, the same again at each edge.
    Pale and creased across underneath; warty, blotched and ringed on its back."""
    rng = np.random.default_rng(53)
    size = 1024
    v, u = np.mgrid[0:size, 0:size] / size
    back = np.clip(0.5 - 0.62 * np.cos(2 * math.pi * u) + 0.10 * periodic_noise(rng, size, [(2, 6, 1.0, 16)]), 0.0, 1.0)
    back = back * back * (3.0 - 2.0 * back)
    broad = periodic_noise(rng, size, [(2, 6, 1.0, 18), (6, 14, 0.5, 40)])
    fine = periodic_noise(rng, size, [(24, 60, 1.0, 80), (60, 140, 0.6, 90)])
    # Creases across it, bent and broken, closer and deeper underneath and at the flanks.
    bend = 0.012 * periodic_noise(rng, size, [(1, 5, 1.0, 16)]) + 0.004 * periodic_noise(rng, size, [(8, 18, 1.0, 40)])
    crease = np.zeros((size, size))
    for count, deep in ((23, 1.0), (41, 0.55)):
        wave = np.abs(np.sin(math.pi * count * (v + bend) + 0.9 * broad))
        crease = np.maximum(crease, deep * np.exp(-((wave / 0.17) ** 2)))
    crease *= (0.95 - 0.60 * back) * np.clip(0.75 + 0.6 * broad, 0.2, 1.0)
    # Warts, round and raised, scattered over the back; a pale ring about the larger.
    warts, rings = np.zeros((size, size)), np.zeros((size, size))
    span = 44
    dy, dx = np.mgrid[-span : span + 1, -span : span + 1].astype(float)
    far = np.hypot(dx, dy)
    for _ in range(2100):
        y, x = rng.integers(0, size, 2)
        if rng.random() > back[y, x] ** 1.5:
            continue
        r = rng.choice((4.0, 6.0, 8.0, 13.0), p=(0.45, 0.32, 0.17, 0.06)) * rng.uniform(0.8, 1.2)
        at = np.ix_((y + np.arange(-span, span + 1)) % size, (x + np.arange(-span, span + 1)) % size)
        warts[at] = np.maximum(warts[at], np.sqrt(np.clip(1.0 - (far / r) ** 2, 0.0, 1.0)) * min(r / 9.0, 1.0))
        if r > 7.0:
            rings[at] = np.maximum(rings[at], np.exp(-(((far - 1.9 * r) / (0.32 * r)) ** 2)))
    pores = np.clip(fine - 0.45, 0.0, 1.0)
    # How it stands, for a piece of it a quarter of a metre round.
    height = 0.0022 * broad + 0.0026 * warts - 0.0030 * crease - 0.0009 * pores + 0.00035 * fine
    common.write_jpeg(out("hide", "normal"), encode(normal_from_height(height, 0.5)), 90)
    blotch = 1.0 / (1.0 + np.exp(-(broad + 0.25 * fine - 0.12) / 0.10))
    top = 0.52 - 0.32 * blotch + 0.10 * fine + 0.14 * warts + 0.12 * rings * (1.0 - warts)
    # Freckles that run down off the back and thin out underneath.
    freckle = 1.0 / (1.0 + np.exp(-(periodic_noise(rng, size, [(14, 40, 1.0, 110)]) - 0.22 + 0.10 * broad - 0.10 * back) / 0.035))
    under = 0.86 + 0.06 * fine + 0.10 * broad - 0.40 * freckle * (0.35 + 0.65 * np.sqrt(back))
    grey = (under + (top - under) * back) * (1.0 - 0.42 * crease) * (1.0 - 0.25 * pores)
    # Underneath it is fleshier, on its back a little colder.
    rgb = grey[..., None] * (np.array([1.0, 0.95, 0.92]) + (np.array([0.94, 1.0, 1.0]) - np.array([1.0, 0.95, 0.92])) * back[..., None])
    common.write_jpeg(out("hide", "albedo"), common.linear_to_srgb(np.clip(rgb, 0.0, 1.0)), 90)
    rough = 0.36 + 0.10 * broad + 0.10 * crease - 0.08 * warts + 0.06 * fine
    arm = np.stack([1.0 - 0.55 * crease - 0.2 * pores, np.clip(rough, 0.16, 0.7), np.zeros((size, size))], -1)
    common.write_jpeg(out("hide", "arm"), common.resize(np.clip(arm, 0.0, 1.0), 512), 88)
    # Its suckers: across (u) once round one, up (v) from its root over its lip into its cup.
    size = 256
    v, u = np.mgrid[0:size, 0:size] / size
    v = 1.0 - v
    ribs = 0.5 + 0.5 * np.cos(2 * math.pi * 22 * u + 0.5 * np.sin(2 * math.pi * 3 * u))
    lip = np.exp(-(((v - 0.52) / 0.16) ** 2))
    inside = np.clip((v - 0.62) / 0.25, 0.0, 1.0)
    grey = 0.50 + 0.45 * lip - 0.34 * inside + 0.10 * (ribs - 0.5) * (1.0 - np.clip((v - 0.8) / 0.2, 0.0, 1.0))
    grey += 0.05 * periodic_noise(rng, size, [(3, 12, 1.0, 40)])
    common.write_jpeg(out("cup", "albedo"), common.linear_to_srgb(np.clip(grey[..., None] * np.array([1.0, 0.94, 0.90]), 0.0, 1.0)), 90)
    common.write_jpeg(out("cup", "normal"), encode(normal_from_height(0.0035 * ribs * np.sin(math.pi * np.clip(v * 1.15, 0.0, 1.0)), 0.9)), 90)


def beam():
    """Across (u) and along (v, from the window to the floor): bright down the middle, fading
    to the sides and in at each end, with motes."""
    rng = np.random.default_rng(43)
    w, h = 64, 256
    u = (np.arange(w) + 0.5) / w
    v = (np.arange(h) + 0.5) / h
    across = np.sin(math.pi * u) ** 1.5
    along = np.clip(v / 0.12, 0, 1) * np.clip((1.0 - v) / 0.35, 0, 1)
    alpha = along[:, None] * across[None, :]
    alpha *= 0.85 + 0.15 * rng.random((h, w))
    rgba = np.stack([np.ones_like(alpha)] * 3 + [alpha], -1)
    common.write_png(out("beam", "albedo", "png"), rgba)


def run():
    scans()
    books()
    lattice()
    mist()
    carved()
    hide()
    beam()
    sanctum_books.pictures()
