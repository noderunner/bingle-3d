"""Builds `assets/` from `assets-src/`: run by `scripts/assets.sh`, inside Blender.

    blender -b --factory-startup --python-exit-code 1 -P assets-src/blender/build.py -- [step ...]

With no steps, every step runs. `previews` is not a step of the build: it renders the stones and
woods in Cycles to `target/asset-previews/`, for a person (or an agent) to look at."""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy  # noqa: E402

import common  # noqa: E402

# The Blender the assets are made with. Another version may make different bytes; say so, rather
# than quietly committing them.
BLENDER = (5, 3)

STEPS = [
    "environment",
    "woods",
    "stones",
    "engraving",
    "surfaces",
    "leaves",
    "water",
    "tableware",
    "chessmen",
    "rigged",
    "checkers",
    "tak",
    "fences",
    "tiles",
    "move_tiles",
    "playing_cards",
    "card_faces",
    "dice",
    "chess_clock",
    "discs",
    "bags",
    "pointer",
    "slab_button",
    "grab_hand",
    "loading",
    "garden",
    "garden_light",
    "sanctum_surfaces",
    "sanctum",
    "sanctum_light",
]

# Not steps of the build: pictures to look at, in `target/asset-previews/`.
LOOKS = ["previews", "piece_previews", "garden_previews", "sanctum_previews"]


def main():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if bpy.app.version[:2] != BLENDER:
        print(
            f"warning: this is Blender {bpy.app.version_string}; the assets are made with "
            f"{BLENDER[0]}.{BLENDER[1]}"
        )
    steps = args or STEPS
    unknown = [s for s in steps if s not in STEPS + LOOKS + ["fetch"]]
    if unknown:
        raise SystemExit(f"unknown steps: {unknown}; the steps are {STEPS + LOOKS}")
    common.fetch()
    for step in steps:
        if step == "fetch":
            continue
        print(f"== {step}")
        if step in ("garden_previews", "sanctum_previews"):
            __import__(step.replace("_previews", "_light")).run_previews()
            continue
        module = __import__(step)
        module.run()


main()
