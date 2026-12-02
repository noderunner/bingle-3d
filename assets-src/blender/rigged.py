"""`rigged`: a piece with a skeleton and animations, for the client's showcase and tests (a rigged
piece of this repository's own: the first real one is a private game's).

The chessmen's pawn (`chessmen.make`), its rest pose exactly the plain pawn's, centred on its
middle, with three joints: `root` at its foot, `body` from there to its collar, and `head` from
the collar up. Each vertex is weighted by its height: the foot to `root`, the stem to `body`, the
ball to `head`, blended across a little band at each joint. Three animations, by name:

- `idle`, 4 s, made to loop (its last key is its first): the body leans a little one way and the
  other, and the head follows a beat behind;
- `arrive`, 1 s, once: the body squashes as if set down hard, rises past its height and settles;
- `spin`, 1.2 s, once: the head turns right round, for a moment a look names after an action.

And `models/rigged_disc.glb`, a piece of two sides with a skeleton (#177): the `discs` step's
disc, its two parts `light` (its upper half) and `dark` (its lower), with three joints: `root` at
its foot, `body` from there to its middle, and `top` from the middle up. The lower half is
weighted to `body`, the upper to `top`. Two animations:

- `idle`, 3 s, made to loop: the upper half swells a little and settles, as if it breathed;
- `turns`, 0.6 s, once: the whole squashes as it lands, turned over, and springs back.

No animation moves `root`: the client moves the piece, and a skeleton moves only under it
(`assets-src/README.md`, *A rigged piece*).
"""

import math

import bpy
from mathutils import Quaternion, Vector

import chessmen
import common
import discs
import meshkit

FPS = 30
# Where the stem meets the collar, and where the foot ends, as shares of the pawn's height from
# its foot (from `chessmen.pawn`'s profile: the foot to 0.74, the collar at 1.70, of about 2.9).
FOOT = 0.25
NECK = 0.60
# How wide the blend between two joints' weights is, as a share of the height.
BLEND = 0.08


def weights(z, low, tall):
    """The joints' weights for a vertex at height `z`: `root`, `body`, `head`."""
    h = (z - low) / tall

    def ramp(at):
        return min(1.0, max(0.0, (h - (at - BLEND / 2)) / BLEND))

    up_foot, up_neck = ramp(FOOT), ramp(NECK)
    return 1.0 - up_foot, up_foot * (1.0 - up_neck), up_neck


def armature(low, tall):
    """The skeleton, in the pawn's space (Blender's z up; the pawn centred on its middle)."""
    data = bpy.data.armatures.new("Rig")
    rig = bpy.data.objects.new("Rig", data)
    bpy.context.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    foot, neck, top = low, low + NECK * tall, low + tall
    root = data.edit_bones.new("root")
    root.head, root.tail = Vector((0, 0, foot)), Vector((0, 0, foot + FOOT * tall))
    body = data.edit_bones.new("body")
    body.head, body.tail = Vector((0, 0, foot + FOOT * tall)), Vector((0, 0, neck))
    body.parent = root
    head = data.edit_bones.new("head")
    head.head, head.tail = Vector((0, 0, neck)), Vector((0, 0, top))
    head.parent = body
    bpy.ops.object.mode_set(mode="OBJECT")
    for bone in rig.pose.bones:
        bone.rotation_mode = "QUATERNION"
    return rig


def skin(obj, rig, low, tall):
    """Weights each vertex to the joints by its height, and binds the pawn to the skeleton."""
    groups = [obj.vertex_groups.new(name=n) for n in ("root", "body", "head")]
    for v in obj.data.vertices:
        for group, w in zip(groups, weights(v.co.z, low, tall)):
            if w > 0.0:
                group.add([v.index], w, "REPLACE")
    obj.parent = rig
    mod = obj.modifiers.new("Rig", "ARMATURE")
    mod.object = rig


def key(rig, action, bone, frame, rotation=None, scale=None):
    rig.animation_data.action = action
    pose = rig.pose.bones[bone]
    if rotation is not None:
        pose.rotation_quaternion = rotation
        pose.keyframe_insert("rotation_quaternion", frame=frame)
    if scale is not None:
        pose.scale = scale
        pose.keyframe_insert("scale", frame=frame)


# A pose bone turns and stretches in its own axes, not the table's: each of these bones runs up
# its own Y, so its X is the table's X, its Y the table's up (z) and its Z the table's -y
# (#183). `BONE` gives each of the table's axes as the bone's.
BONE = {"X": Vector((1, 0, 0)), "Y": Vector((0, 0, -1)), "Z": Vector((0, 1, 0))}


def lean(degrees, axis="X"):
    """A turn about one of the table's axes (`X` across it, `Y` away from the viewer, `Z` up),
    as a bone's pose rotation."""
    return Quaternion(BONE[axis], math.radians(degrees))


def stretch(across, up):
    """A bone's pose scale: `across` on the table's two level axes, `up` along the bone."""
    return (across, up, across)


def fcurves(action):
    """An action's curves: in Blender 5 they are in its layers' strips' channel bags."""
    return [
        curve
        for layer in action.layers
        for strip in layer.strips
        for bag in strip.channelbags
        for curve in bag.fcurves
    ]


def animations(rig):
    """The three animations, each an action of its own, left on the skeleton's NLA tracks so the
    exporter writes each by its name."""
    rig.animation_data_create()
    still = Quaternion()
    made = []

    idle = bpy.data.actions.new("idle")
    for second, body, head in [(0, 0, 0), (1, 3, -1), (2, 0, 2), (3, -3, 1), (4, 0, 0)]:
        key(rig, idle, "body", second * FPS, rotation=lean(body, "Y"))
        key(rig, idle, "head", second * FPS, rotation=lean(head, "Y") @ lean(head / 2))
    made.append(idle)

    arrive = bpy.data.actions.new("arrive")
    for frame, squash in [(0, 1.0), (4, 0.82), (12, 1.08), (20, 0.97), (30, 1.0)]:
        wide = 1.0 / math.sqrt(squash)
        key(rig, arrive, "body", frame, rotation=still, scale=stretch(wide, squash))
        key(rig, arrive, "head", frame, rotation=still)
    made.append(arrive)

    spin = bpy.data.actions.new("spin")
    for frame, turn in [(0, 0), (9, 90), (18, 180), (27, 270), (36, 360)]:
        key(rig, spin, "head", frame, rotation=lean(turn, "Z"))
        key(rig, spin, "body", frame, rotation=still)
    made.append(spin)

    for action in made:
        for curve in fcurves(action):
            for point in curve.keyframe_points:
                point.interpolation = "BEZIER"
        track = rig.animation_data.nla_tracks.new()
        track.name = action.name
        track.strips.new(action.name, 0, action)
    rig.animation_data.action = None
    return made


def make():
    """The pawn bound to its skeleton, in the scene as it is: the pawn, the skeleton, its
    animations, and the pawn's lowest point and height (the Cycles previews pose it, #178)."""
    bpy.context.scene.render.fps = FPS
    obj, tall = chessmen.make("pawn")
    low = min(v.co.z for v in obj.data.vertices)
    rig = armature(low, tall)
    skin(obj, rig, low, tall)
    made = animations(rig)
    return obj, rig, made, low, tall


def pose_at(rig, action, frame):
    """Sets the skeleton's pose to an animation's at a frame, and leaves it there: each of the
    action's curves evaluated, so nothing plays after and a copy of the skeleton holds its own."""
    for bone in rig.pose.bones:
        bone.rotation_quaternion = Quaternion()
        bone.location = (0, 0, 0)
        bone.scale = (1, 1, 1)
    for curve in fcurves(action):
        owner = rig.path_resolve(curve.data_path.rsplit(".", 1)[0])
        getattr(owner, curve.data_path.rsplit(".", 1)[1])[curve.array_index] = curve.evaluate(frame)


def disc_armature(low, tall):
    """The disc's skeleton: `root` at its foot, `body` to its middle, `top` from there up."""
    data = bpy.data.armatures.new("Rig")
    rig = bpy.data.objects.new("Rig", data)
    bpy.context.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    foot, middle, top = low, low + tall / 2, low + tall
    bones = {}
    for name, head, tail, parent in (
        ("root", foot, foot + tall / 8, None),
        ("body", foot + tall / 8, middle, "root"),
        ("top", middle, top, "body"),
    ):
        bone = data.edit_bones.new(name)
        bone.head, bone.tail = Vector((0, 0, head)), Vector((0, 0, tail))
        if parent:
            bone.parent = bones[parent]
        bones[name] = bone
    bpy.ops.object.mode_set(mode="OBJECT")
    for bone in rig.pose.bones:
        bone.rotation_mode = "QUATERNION"
    return rig


def make_disc():
    """The disc bound to its skeleton, with its animations: as `make`, for the piece of two
    sides."""
    bpy.context.scene.render.fps = FPS
    obj, tall = discs.disc()
    low = min(v.co.z for v in obj.data.vertices)
    rig = disc_armature(low, tall)
    body, top = obj.vertex_groups.new(name="body"), obj.vertex_groups.new(name="top")
    middle = low + tall / 2
    for v in obj.data.vertices:
        (top if v.co.z > middle + 1e-6 else body).add([v.index], 1.0, "REPLACE")
    obj.parent = rig
    obj.modifiers.new("Rig", "ARMATURE").object = rig
    rig.animation_data_create()
    still = Quaternion()
    idle = bpy.data.actions.new("idle")
    for frame, swell in [(0, 1.0), (45, 1.3), (90, 1.0)]:
        key(rig, idle, "top", frame, rotation=still, scale=stretch(1.0 + (swell - 1.0) / 6, swell))
    turns = bpy.data.actions.new("turns")
    for frame, squash in [(0, 1.0), (3, 0.7), (9, 1.12), (14, 0.96), (18, 1.0)]:
        wide = 1.0 / math.sqrt(squash)
        key(rig, turns, "body", frame, rotation=still, scale=stretch(wide, squash))
    made = [idle, turns]
    for action in made:
        for curve in fcurves(action):
            for point in curve.keyframe_points:
                point.interpolation = "BEZIER"
        track = rig.animation_data.nla_tracks.new()
        track.name = action.name
        track.strips.new(action.name, 0, action)
    rig.animation_data.action = None
    return obj, rig, made, low, tall


def export(obj, rig, path, materials):
    """Writes the piece and its skeleton, each animation by its name (an NLA track)."""
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    rig.select_set(True)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        use_selection=True,
        export_tangents=True,
        export_materials="EXPORT" if materials else "NONE",
        export_image_format="NONE",
        export_extras=False,
        export_yup=True,
        export_skins=True,
        export_animations=True,
        export_animation_mode="NLA_TRACKS",
        export_def_bones=False,
        export_anim_single_armature=True,
        export_force_sampling=True,
        export_frame_step=1,
        export_optimize_animation_size=False,
    )


def run():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    obj, rig, _, _, tall = make()
    export(obj, rig, common.output("models", "rigged_pawn.glb"), materials=False)
    print(f"wrote models/rigged_pawn.glb: {tall * 1000:.1f} mm tall")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    obj, rig, _, _, tall = make_disc()
    path = common.output("models", "rigged_disc.glb")
    export(obj, rig, path, materials=True)
    meshkit.check_parts(path, discs.PARTS)
    print(f"wrote models/rigged_disc.glb: {tall * 1000:.1f} mm thick")
