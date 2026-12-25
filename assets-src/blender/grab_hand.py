"""The hand a player in a headset takes hold of figures with (`src/grasp.rs`):
`models/grab_hand.glb`, a right hand as large as a real one, its wrist at the origin, its fingers
straight along -z in the client's axes, its palm down and its thumb out to -x. Its parts: `hand`,
one closed surface, and `trim`, two bands round the wrist.

It has no skeleton: the client binds it to one of its own (`src/grasp/skeleton.rs`), whose joints
are where the shape's are. Its shape is Sculta's (https://github.com/wrong-nebula/sculta, 0.4.7),
`../sculta/grab_hand.sculta`: `$SCULTA`, else `sculta` on `PATH`. Here its seams are smoothed away
and its triangles made fewer."""

import bpy

import common
import meshkit
import slab_button

# How much of the triangles are kept, and how far the surface is smoothed: many small steps,
# which take the seams between the lengths of a finger away and leave the hand its size.
KEPT = 0.14
SMOOTHED = 14


def run():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    objs = []
    for part, obj in slab_button.shapes("grab_hand"):
        if part == "hand":
            meshkit.settle(obj)
            meshkit.apply_modifier(obj, "SMOOTH", factor=0.5, iterations=SMOOTHED)
            meshkit.triangulate(obj)
            meshkit.apply_modifier(obj, "DECIMATE", ratio=KEPT)
        meshkit.triangulate(obj)
        meshkit.finish(obj, part, sharp=None)
        objs.append(meshkit.box_uv(meshkit.settle(obj), 1.0))
        for poly in objs[-1].data.polygons:
            poly.use_smooth = True
    path = common.output("models", "grab_hand.glb")
    meshkit.export_glb(meshkit.join(objs, "grab_hand"), path, materials=True)
    meshkit.check_parts(path, ["hand", "trim"])
