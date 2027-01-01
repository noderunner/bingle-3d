#!/usr/bin/env python3
"""Draws the icons of the quick row (src/quick_row.rs): the map's layers, the camera following,
a move confirmed; and of the button that puts the panel away (src/status_board/collapse.rs). White on nothing, for the client to tint. On the host, with Pillow:

    python3 assets-src/icons/quick.py
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[2] / "assets/textures/icons"
SIZE, OVER = 64, 8
S = SIZE * OVER
WHITE = (255, 255, 255, 255)


def sheet():
    image = Image.new("RGBA", (S, S), (255, 255, 255, 0))
    return image, ImageDraw.Draw(image)


def at(*points):
    """Points given on a square of 24, as pixels."""
    return [(x * S / 24, y * S / 24) for x, y in points]


def line(draw, points, wide, closed=False):
    points = at(*points)
    if closed:
        points = points + points[:2]
    draw.line(points, fill=WHITE, width=round(wide * S / 24), joint="curve")
    if not closed:
        r = wide * S / 48
        for x, y in (points[0], points[-1]):
            draw.ellipse((x - r, y - r, x + r, y + r), fill=WHITE)


def save(image, name):
    alpha = image.getchannel("A").resize((SIZE, SIZE), Image.LANCZOS)
    small = Image.new("RGBA", (SIZE, SIZE), (255, 255, 255, 0))
    small.putalpha(alpha)
    OUT.mkdir(parents=True, exist_ok=True)
    small.save(OUT / f"{name}_albedo.png", optimize=True)


def layers():
    """Three sheets, one over the other."""
    image, draw = sheet()
    draw.polygon(at((12, 2.6), (21.6, 7.8), (12, 13), (2.4, 7.8)), fill=WHITE)
    line(draw, [(3, 12.2), (12, 17.1), (21, 12.2)], 1.7)
    line(draw, [(3, 16.6), (12, 21.5), (21, 16.6)], 1.7)
    save(image, "layers")


def follow():
    """An eye within a frame's four corners."""
    image, draw = sheet()
    for sx in (1, -1):
        for sy in (1, -1):
            x, y = 12 - sx * 9.6, 12 - sy * 9.6
            line(draw, [(x + sx * 4.6, y), (x, y), (x, y + sy * 4.6)], 1.7)
    lids = []
    for i in range(41):
        t = i / 40
        lids.append((4.9 + 14.2 * t, 12 - 4.3 * math.sin(math.pi * t)))
    lids += [(x, 24 - y) for x, y in reversed(lids[1:-1])]
    line(draw, lids, 1.5, closed=True)
    x, y, r = 12 * S / 24, 12 * S / 24, 2.4 * S / 24
    draw.ellipse((x - r, y - r, x + r, y + r), fill=WHITE)
    save(image, "follow")


def confirm():
    """A tick in a ring, open where the tick leaves it."""
    image, draw = sheet()
    r = 9.2 * S / 24
    box = (S / 2 - r, S / 2 - r, S / 2 + r, S / 2 + r)
    draw.arc(box, -8, 302, fill=WHITE, width=round(1.7 * S / 24))
    line(draw, [(7.4, 11.6), (11.6, 15.8), (20.6, 4.8)], 2.2)
    save(image, "confirm")


def collapse():
    """A chevron, the way the panel goes."""
    image, draw = sheet()
    line(draw, [(8, 3.4), (16.6, 12), (8, 20.6)], 3)
    save(image, "collapse")


if __name__ == "__main__":
    layers()
    follow()
    confirm()
    collapse()
