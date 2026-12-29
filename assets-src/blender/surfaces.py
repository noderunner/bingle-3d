"""What the garden is made of (`textures/garden/`): scanned CC0 surfaces resized as `woods.py`
does the woods, and those no scan gives, drawn here with numpy.

Scanned: tatami, hinoki planks, linen, moss, cut stone, bark, a bamboo fence, and the rocks' own
(they come with their model). Each is `<name>_{albedo,normal,arm}.jpg`.

Drawn here:
- `gravel`: fine pale gravel raked into furrows, from a scan of gravel and a furrow's shape: eight
  furrows up the picture, 8 cm apart on a mesh that maps it over 64 cm. The mesh's mapping bends
  them round the rocks (`garden.py`);
- `cane`: a bamboo cane's length, pale, for a tint to color: its joints, and the bloom below them.

The leaves are drawn by `leaves.py`, the water's pictures by `water.py`.

The same seed gives the same picture."""

import math

import numpy as np

import common

# name: (source prefix, source resolution, albedo size, normal size, arm size)
SCANS = {
    "tatami": ("tatami_mat", "2k", 2048, 1024, 1024),
    "hinoki": ("hinoki_planks", "2k", 2048, 1024, 1024),
    "linen": ("rough_linen", "1k", 512, 512, 512),
    "moss": ("sparse_grass", "2k", 1024, 1024, 512),
    "stone": ("mossy_rock", "2k", 1024, 1024, 512),
    "bark": ("trident_maple_bark", "1k", 1024, 512, 512),
    "fence": ("bamboo_wall", "2k", 1024, 1024, 512),
}

# The moss is a scan of thin grass on earth: greener and deeper, it is moss from a few metres.
MOSS_GRADE = np.array([0.55, 0.95, 0.42])

FURROWS = 8
# A furrow's depth against the width of the picture (64 cm): about a centimetre.
FURROW_DEPTH = 0.017


def out(name, kind, ext="jpg"):
    return common.output("textures", "garden", f"{name}_{kind}.{ext}")


def scan(prefix, kind, res):
    return common.read_image(common.source(f"{prefix}_{kind}_{res}.jpg"))[..., :3]


def scans():
    for name, (prefix, res, albedo_size, normal_size, arm_size) in SCANS.items():
        albedo = common.srgb_to_linear(scan(prefix, "diff", res))
        albedo = common.resize(albedo, albedo_size)
        if name == "moss":
            grey = albedo.mean(-1, keepdims=True)
            albedo = (grey * 0.35 + albedo * 0.65) * MOSS_GRADE * 1.25
        common.write_jpeg(out(name, "albedo"), common.linear_to_srgb(albedo), 88)
        common.write_jpeg(out(name, "normal"), common.resize(scan(prefix, "nor_gl", res), normal_size), 90)
        common.write_jpeg(out(name, "arm"), common.resize(scan(prefix, "arm", res), arm_size), 88)


def rocks():
    """The rocks' textures come with their model, with roughness alone where a scan has `arm`."""
    folder = "rock_moss_set_01/textures/rock_moss_set_01"
    albedo = common.srgb_to_linear(common.read_image(common.source(f"{folder}_diff_2k.jpg"))[..., :3])
    common.write_jpeg(out("rock", "albedo"), common.linear_to_srgb(common.resize(albedo, 2048)), 88)
    normal = common.read_image(common.source(f"{folder}_nor_gl_2k.jpg"))[..., :3]
    common.write_jpeg(out("rock", "normal"), common.resize(normal, 1024), 90)
    rough = common.resize(common.read_image(common.source(f"{folder}_rough_2k.jpg"))[..., :1], 512)
    arm = np.concatenate([np.ones_like(rough), rough, np.zeros_like(rough)], -1)
    common.write_jpeg(out("rock", "arm"), arm, 88)


def normal_from_height(height, strength):
    """A height field (rows down the picture, repeating) as a normal map, green up."""
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * 0.5 * height.shape[1]
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * 0.5 * height.shape[0]
    n = np.stack([-dx * strength, dy * strength, np.ones_like(height)], -1)
    return n / np.linalg.norm(n, axis=-1, keepdims=True)


def encode(normal):
    return normal * 0.5 + 0.5


def gravel():
    size = 1024
    albedo = common.resize(common.srgb_to_linear(scan("gravel_floor_02", "diff", "2k")), size)
    base = common.resize(scan("gravel_floor_02", "nor_gl", "2k"), size) * 2.0 - 1.0
    arm = common.resize(scan("gravel_floor_02", "arm", "2k"), size)

    v = (np.arange(size) + 0.5) / size
    # Rounded ridges with a narrower furrow between them, as a rake's teeth leave.
    wave = np.abs(np.sin(math.pi * FURROWS * v)) ** 0.7
    height = np.repeat((wave * FURROW_DEPTH)[:, None], size, 1)
    furrow = normal_from_height(height, 1.0)
    # The gravel's own relief, laid over the furrow's slope.
    n = np.stack(
        [base[..., 0] + furrow[..., 0], base[..., 1] + furrow[..., 1], base[..., 2] * furrow[..., 2]], -1
    )
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    common.write_jpeg(out("gravel", "normal"), encode(n), 90)

    # Paler than the scan (it is white gravel), and dimmer down in the furrows.
    shade = (0.55 + 0.45 * wave)[:, None, None]
    grey = albedo.mean(-1, keepdims=True)
    pale = (grey * 0.5 + albedo * 0.5) * 1.25 * np.array([1.0, 0.985, 0.95])
    common.write_jpeg(out("gravel", "albedo"), common.linear_to_srgb(pale * shade), 88)
    arm[..., 0] *= (0.6 + 0.4 * wave)[:, None]
    common.write_jpeg(out("gravel", "arm"), arm, 88)


def periodic_noise(rng, size, octaves):
    """Smooth noise that repeats: random waves whose counts across the picture are whole numbers."""
    t = (np.arange(size) + 0.5) / size * 2.0 * math.pi
    x, y = np.meshgrid(t, t)
    total = np.zeros((size, size))
    for lo, hi, weight, count in octaves:
        for _ in range(count):
            kx, ky = rng.integers(-hi, hi + 1), rng.integers(-hi, hi + 1)
            if max(abs(kx), abs(ky)) < lo:
                continue
            total += weight * np.sin(kx * x + ky * y + rng.uniform(0, 2 * math.pi))
    return total / np.abs(total).max()


def cane():
    """A cane's length runs up the picture, three joints of it; it goes round the cane across."""
    w, h = 64, 1024
    rng = np.random.default_rng(5)
    v = (np.arange(h) + 0.5) / h
    joint = (v * 3.0) % 1.0
    color = np.full((h, w, 3), 0.80)
    # Just above each joint the cane is pale with bloom; the joint itself is a dark ring under a
    # light one.
    bloom = np.exp(-joint / 0.10)
    ring = np.exp(-0.5 * ((joint - 0.012) / 0.006) ** 2)
    scar = np.exp(-0.5 * ((joint - 0.985) / 0.006) ** 2)
    shade = 0.82 + 0.22 * bloom + 0.25 * ring - 0.45 * scar
    streaks = 1.0 + 0.05 * np.repeat(rng.normal(0, 1, (1, w)), h, 0)
    color *= (shade[:, None] * streaks)[..., None]
    common.write_jpeg(out("cane", "albedo"), np.clip(color, 0, 1), 90)


def run():
    scans()
    rocks()
    gravel()
    cane()
