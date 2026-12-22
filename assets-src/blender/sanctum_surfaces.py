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
- `beam`: the moonlight seen in the air: bright down its middle and fading to each side, and in
  at its ends.

The same seed gives the same picture."""

import math

import numpy as np

import common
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
    beam()
