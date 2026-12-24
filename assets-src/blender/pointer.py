"""The mouse pointer (`src/cursor.rs`): an arrowhead of cut and brushed metal, its tip up and to
the left.

- `textures/pointer/pointer_albedo.png`: a picture of it, seen from straight above, on nothing. It
  has a thin dark rim, which tells it from a light board, and a soft shadow down and to the right,
  which tells it from a metal one. Its tip is `TIP` across and down the picture: the pointer's hot
  spot, which the client has as `cursor::HOT` (a test there finds it in the picture).

Its shape is Sculta's (https://github.com/wrong-nebula/sculta, 0.4.7), `../sculta/pointer.sculta`,
the one step that needs that program: `$SCULTA`, else `sculta` on `PATH`. Here it is given its
metal and its light, and drawn in Cycles."""

import math
import os
import shutil
import subprocess
import tempfile

import bpy
import numpy as np

import common

SHAPE = os.path.join(common.REPO, "assets-src", "sculta", "pointer.sculta")
# The picture's texels each way: eight for each logical pixel it is shown at (`cursor::SHOWN`), so
# one of its mipmaps is exactly as large as it is seen.
SIZE = 384
# Where its tip is in the picture, a share of it from its top left, and how much of the picture's
# side a millimetre of the shape is.
TIP = 0.125
SHARE = 0.0115
# Which way it goes back from its tip, in degrees below the way right.
BACK = 47.0
# The rim, in the picture's texels, and its paint and the shadow's (linear).
RIM = 5.0
DARK = (0.004, 0.0045, 0.0055)
# The shadow: how far down and to the right it falls, how soft it is, and how dark.
FALL, SOFT, SHADE = 14.0, 11.0, 0.5
# Blender's units for a millimetre of the shape.
UNIT = 0.1


def shape():
    """The arrowhead as Sculta makes it, its tip at the origin, turned as the pointer is."""
    program = os.environ.get("SCULTA") or shutil.which("sculta")
    if not program:
        raise SystemExit("no Sculta: set SCULTA to the program (assets-src/README.md)")
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "pointer.glb")
        subprocess.run([program, "eval", "--strict", "--scene", "--out", path, SHAPE], check=True)
        bpy.ops.import_scene.gltf(filepath=path)
    obj = next(o for o in bpy.data.objects if o.type == "MESH")
    points = np.array([tuple(obj.matrix_world @ v.co) for v in obj.data.vertices])
    # The easing of its edges took a little off its tip.
    points[:, 0] -= points[:, 0].min()
    points *= 1000.0 * UNIT
    turn = math.radians(-BACK)
    c, s = math.cos(turn), math.sin(turn)
    points[:, :2] = points[:, :2] @ np.array([[c, s], [-s, c]])
    obj.matrix_world.identity()
    obj.parent = None
    obj.data.vertices.foreach_set("co", points.ravel())
    # Every facet flat: its edges are cut, not rounded.
    obj.data.normals_split_custom_set([(0.0, 0.0, 0.0)] * len(obj.data.loops))
    obj.data.shade_flat()
    obj.data.update()
    return obj


def metal():
    """Steel, brushed along the way the pointer goes back from its tip."""
    mat = bpy.data.materials.new("steel")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Metallic"].default_value = 1.0
    bsdf.inputs["Base Color"].default_value = (0.80, 0.81, 0.83, 1.0)
    coords = nodes.new("ShaderNodeTexCoord")
    turned = nodes.new("ShaderNodeMapping")
    turned.vector_type = "TEXTURE"
    turned.inputs["Rotation"].default_value = (0.0, 0.0, math.radians(-BACK))
    turned.inputs["Scale"].default_value = (6.0, 0.05, 1.0)
    grain = nodes.new("ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value = 1.0
    grain.inputs["Detail"].default_value = 3.0
    links.new(coords.outputs["Object"], turned.inputs["Vector"])
    links.new(turned.outputs["Vector"], grain.inputs["Vector"])
    rough = nodes.new("ShaderNodeMapRange")
    rough.inputs["To Min"].default_value = 0.20
    rough.inputs["To Max"].default_value = 0.32
    links.new(grain.outputs["Fac"], rough.inputs["Value"])
    links.new(rough.outputs["Result"], bsdf.inputs["Roughness"])
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.05
    bump.inputs["Distance"].default_value = 0.02
    links.new(grain.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def light(x, y, bright):
    """A softbox over the metal, facing it, as bright as `bright` where it is reflected."""
    from mathutils import Vector

    wide = 2.0
    lamp = bpy.data.lights.new("softbox", "AREA")
    lamp.shape = "SQUARE"
    lamp.size = wide
    lamp.energy = bright * math.pi * wide * wide
    obj = bpy.data.objects.new("softbox", lamp)
    obj.location = (x, y, 6.0)
    obj.rotation_euler = (Vector((2.0, -2.0, 0.0)) - obj.location).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(obj)


def draw():
    """The arrowhead alone: linear color, premultiplied by its cover, and the cover."""
    scene = bpy.context.scene
    world = bpy.data.worlds.new("studio")
    world.use_nodes = True
    # The studio's walls, light to the upper right and dark to the lower left: what the steep facets
    # reflect, so that no two that meet are alike.
    nodes, links = world.node_tree.nodes, world.node_tree.links
    coords = nodes.new("ShaderNodeTexCoord")
    along = nodes.new("ShaderNodeVectorMath")
    along.operation = "DOT_PRODUCT"
    along.inputs[1].default_value = (0.80, 0.55, 0.20)
    links.new(coords.outputs["Generated"], along.inputs[0])
    walls = nodes.new("ShaderNodeMapRange")
    walls.interpolation_type = "SMOOTHSTEP"
    walls.inputs["From Min"].default_value = -0.9
    walls.inputs["From Max"].default_value = 0.9
    walls.inputs["To Min"].default_value = 0.04
    walls.inputs["To Max"].default_value = 0.42
    links.new(along.outputs["Value"], walls.inputs["Value"])
    background = nodes["Background"]
    background.inputs["Color"].default_value = (0.96, 0.98, 1.0, 1.0)
    links.new(walls.outputs["Result"], background.inputs["Strength"])
    scene.world = world
    # A flat facet shows one spot of light, and where it lies is where its light hangs. On the broad
    # face of the upper blade it is by the tip, fading towards the end, which has a dimmer one; on
    # the other's it is a band past the middle, so that the ridge between the two is seen.
    light(1.0, 2.2, 1.9)
    light(3.0, 2.4, 0.9)
    light(7.0, 4.0, 0.9)
    light(-3.0, -4.4, 1.9)
    # The facets along the two inner edges.
    light(3.6, -4.2, 0.9)
    light(6.0, -3.5, 0.6)

    wide = UNIT / SHARE
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = wide
    middle = (0.5 - TIP) * wide
    camera.location = (middle, -middle, 20.0)
    bpy.context.collection.objects.link(camera)
    scene.camera = camera

    scene.render.engine = "CYCLES"
    scene.cycles.samples = 1024
    scene.cycles.use_denoising = False
    scene.cycles.seed = 1
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = SIZE
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "32"
    with tempfile.TemporaryDirectory() as folder:
        scene.render.filepath = os.path.join(folder, "pointer.exr")
        bpy.ops.render.render(write_still=True)
        pixels = common.read_image(scene.render.filepath)
    return pixels[..., :3], np.clip(pixels[..., 3], 0.0, 1.0)


def grown(cover, by):
    """The cover and all within `by` texels of it, its edge as soft as a texel."""
    reach = math.ceil(by) + 1
    padded = np.pad(cover, reach)
    out = cover
    for down in range(-reach, reach + 1):
        for across in range(-reach, reach + 1):
            near = min(1.0, by + 1.0 - math.hypot(down, across))
            if near > 0.0:
                top, left = reach + down, reach + across
                out = np.maximum(out, near * padded[top : top + SIZE, left : left + SIZE])
    return out


def blurred(values, sigma):
    reach = int(sigma * 3)
    kernel = np.exp(-0.5 * (np.arange(-reach, reach + 1) / sigma) ** 2)
    kernel /= kernel.sum()
    for axis in (0, 1):
        values = np.apply_along_axis(lambda line: np.convolve(line, kernel, mode="same"), axis, values)
    return values


def run():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    obj = shape()
    obj.data.materials.clear()
    obj.data.materials.append(metal())
    lit, cover = draw()

    rim = grown(cover, RIM)
    fall = round(FALL * math.sqrt(0.5))
    shadow = np.zeros_like(rim)
    shadow[fall:, fall:] = rim[:-fall, :-fall]
    shadow = SHADE * blurred(shadow, SOFT)
    # The metal over its rim over the shadow, both of one dark paint.
    dark = 1.0 - (1.0 - rim) * (1.0 - shadow)
    alpha = cover + dark * (1.0 - cover)
    color = lit + np.array(DARK) * (dark * (1.0 - cover))[..., None]
    # As a PNG has it, not multiplied by its cover; and the same dark where there is nothing, since
    # a smaller mipmap takes the mean of the colors whatever their cover.
    clear = alpha < 1e-4
    color = np.where(clear[..., None], np.array(DARK), color / np.maximum(alpha, 1e-4)[..., None])
    out = np.dstack([common.linear_to_srgb(color), alpha]).astype(np.float32)
    common.write_png(common.output("textures", "pointer", "pointer_albedo.png"), out, as_given=True)
