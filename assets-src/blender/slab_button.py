"""What an interface on the table is made of, for a player in a headset: a button that lies on a
board (`src/slab_buttons.rs`), and a tablet to write on.

- `models/slab_button.glb`: one button, 44 mm each way and 7.6 mm tall, standing on its origin.
  Its parts: `body`, the block, a field sunk in its top for a picture (its floor `FLOOR` up, which
  the client has as `slab_buttons::FLOOR`); and `trim`, the band round that field and the stud in
  each corner. None of its corners is near the middle of its width, so the client makes a longer
  one by moving its halves apart.
- `models/slab_coin.glb`: the coin on a button's corner, 14 mm across, a rim round its flat face.
- `models/slate_tablet.glb`: the tablet that lies in a slate of stone and is written on
  (`src/stone_slate.rs`), 40 mm each way, which the client draws as wide and as deep as it wants
  by moving its quarters apart. Its parts are the button's: `body`, its field's floor 1.1 mm up,
  and `trim`.
- `models/slate_grip.glb`: the grip on the corner of the slate in a headset player's left hand,
  which sizes it (`src/hand_slate/grip.rs`), 30 mm across, lying on its origin. Its parts: `body`,
  the boss, and `trim`, the rim and the arrow with two heads, along the way it is pulled.
- `models/slate_hold.glb`: the anchor on the corner beside it, which lets go of the slate and takes
  it in the hand again (`src/hand_slate/anchor.rs`), as large and made as the grip is. Its parts:
  `body`, the boss; `trim`, the rim; and its two signs, of which the client shows one: `held`, a
  fist about a bar, and `free`, an open hand.
- `models/wheel_button.glb`: the button a wheel lies in on a slate in the air
  (`src/wheel_slate.rs`), 56 mm across and 8.3 mm tall, standing on its origin, a dish 41.6 mm
  across sunk in its top, its floor 2.6 mm up. Its parts: `body`, the boss, and `trim`, the band
  round the dish, the claws that hold what lies in it and the studs.
- `models/table_grip.glb`: the grip on the corner of the board's slab, which sizes the table
  (`src/table_size.rs`), a post 42 mm across, from 29.5 mm under its origin, which is level with
  the slab's top, to 8.6 mm over it. Its parts: `body`, and `trim`, its rim, its bands and the
  arrow with two heads, along the way it is pulled.

Their shapes are Sculta's (https://github.com/wrong-nebula/sculta, 0.4.7), `../sculta/`:
`$SCULTA`, else `sculta` on `PATH`."""

import os
import shutil
import subprocess
import tempfile

import bpy

import common
import meshkit


def shapes(name):
    """The parts of `../sculta/<name>.sculta`, each an object named for its material."""
    program = os.environ.get("SCULTA") or shutil.which("sculta")
    if not program:
        raise SystemExit("no Sculta: set SCULTA to the program (assets-src/README.md)")
    script = os.path.join(common.REPO, "assets-src", "sculta", f"{name}.sculta")
    before = set(bpy.data.objects)
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "shape.glb")
        subprocess.run([program, "eval", "--strict", "--scene", "--out", path, script], check=True)
        bpy.ops.import_scene.gltf(filepath=path)
    made = [o for o in bpy.data.objects if o not in before and o.type == "MESH"]
    parts = []
    for obj in sorted(made, key=lambda o: o.name):
        part = obj.name.split(".")[0]
        # Two parts of one shape share their mesh in the file; each is worked on by itself.
        if obj.data.users > 1:
            obj.data = obj.data.copy()
        obj.data.transform(obj.matrix_world)
        obj.parent = None
        obj.matrix_world.identity()
        # The corners the file has once for each face, one again, so that its edges can be smooth.
        meshkit.apply_modifier(obj, "WELD", merge_threshold=1e-6)
        parts.append((part, obj))
    return parts


def model(name):
    objs = []
    for part, obj in shapes(name):
        meshkit.triangulate(obj)
        meshkit.finish(obj, part, sharp=32.0)
        meshkit.flat_faces_stay_flat(obj)
        objs.append(meshkit.box_uv(obj, 1.0))
    whole = meshkit.join(objs, name) if len(objs) > 1 else objs[0]
    meshkit.export_glb(whole, common.output("models", f"{name}.glb"), materials=len(objs) > 1)


def run():
    for name in ("slab_button", "slab_coin", "slate_tablet", "slate_grip", "slate_hold", "wheel_button", "table_grip"):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        model(name)
