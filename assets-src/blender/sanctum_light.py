"""The sanctum's light (`environment/sanctum_{diffuse,specular}.ktx2`), and pictures of it.

As the garden's: Cycles renders everything round the table from just above its top and that
panorama is filtered into the two cubemaps the client lights a scene with (`environment.py`). The
sanctum is lit for it by the same lights as the client's (`assets/environments/sanctum.toml`):
the moon through the west window, the ring of candles over the table, the candlesticks and the
braziers, each as strong as there (a value of 1 here is `intensity` cd/m² in the client, so a
light of `lumens` there is `lumens / intensity` watts here), and the flames' own glow. So a
polished piece shows the candles over it and the shelves round it, and the board is lit a little
from below by the table its own light falls on. Outside is black.

What the client draws for itself, the mist and the moonlight in the air, is left out of the
panorama: it would be counted twice.

`previews` here renders the sanctum from where a player sits, to look at beside the client's own
screenshot; they go to `target/asset-previews/`."""

import math
import os

import bpy
from mathutils import Vector

import common
import environment
import garden_light
import matlib
import previews
import sanctum

SCRATCH = os.path.join(common.REPO, "target", "sanctum")
PANORAMA = (2048, 1024)
# What is not in the panorama, by material: drawn by the client on its own.
LEFT_OUT = {"mist_low", "mist_high", "moonbeam"}


def light(env):
    """The world (black), the moon and the lamps, as the client's file has them."""
    world = bpy.data.worlds.new("Night")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.0, 0.0, 0.0, 1.0)
    bpy.context.scene.world = world
    scale = env["sky"]["intensity"]

    moon = bpy.data.lights.new("Moon", "SUN")
    moon.energy = env["sun"]["illuminance"] / scale
    moon.color = [matlib.srgb_to_linear(c) for c in env["sun"].get("color", [1.0, 1.0, 1.0])]
    moon.angle = math.radians(0.6)
    obj = bpy.data.objects.new("Moon", moon)
    bpy.context.scene.collection.objects.link(obj)
    obj.rotation_euler = (-sanctum.moon_from(env)).to_track_quat("-Z", "Y").to_euler()

    for i, lamp in enumerate(env.get("lamps", [])):
        spot = "aim" in lamp
        data = bpy.data.lights.new(f"Lamp {i}", "SPOT" if spot else "POINT")
        data.energy = lamp["lumens"] / scale
        data.color = [matlib.srgb_to_linear(c) for c in lamp.get("color", [1.0, 1.0, 1.0])]
        data.shadow_soft_size = lamp.get("radius", 0.05)
        at = sanctum.blender(lamp["at"])
        obj = bpy.data.objects.new(f"Lamp {i}", data)
        bpy.context.scene.collection.objects.link(obj)
        obj.location = at
        if spot:
            inner, outer = lamp["cone"]
            data.spot_size = math.radians(2 * outer)
            data.spot_blend = 1.0 - inner / outer
            aim = sanctum.blender(lamp["aim"])
            obj.rotation_euler = (aim - at).to_track_quat("-Z", "Y").to_euler()


def scene(stools=4):
    env = sanctum.environment()
    seat = sanctum.build(env)
    sanctum.seats(seat, stools)
    missing = matlib.build_all(env["materials"])
    if missing:
        print(f"  no material in sanctum.toml for: {missing}")
    unshadowed = set(env.get("shadows", {}).get("none", []))
    for obj in bpy.data.objects:
        if obj.type != "MESH":
            continue
        names = {m.name for m in obj.data.materials if m}
        if names & unshadowed:
            obj.visible_shadow = False
        if names & LEFT_OUT:
            obj.hide_render = True
    light(env)
    return env


def run_previews():
    os.makedirs(common.PREVIEWS, exist_ok=True)
    scene()
    s = bpy.context.scene
    s.view_settings.view_transform = "AgX"
    # The client's exposure, EV 9.7, where a value of 1 here is `intensity` cd/m².
    s.view_settings.exposure = 0.0
    views = {
        "sanctum-seat": (0, 32, 1.9),
        "sanctum-low": (20, 10, 2.6),
        "sanctum-west": (70, 18, 2.8),
        "sanctum-north": (180, 16, 2.8),
        "sanctum-above": (0, 75, 2.8),
    }
    only = os.environ.get("SANCTUM_VIEWS")
    for name, (yaw, pitch, radius) in views.items():
        if only and name not in only.split(","):
            continue
        garden_light.camera(garden_light.orbit(yaw, pitch, radius), (0, 0, 0))
        previews.render(os.path.join(common.PREVIEWS, f"{name}.png"), samples=96, size=(1280, 720))
    if not only or "sanctum-plan" in only:
        garden_light.camera((0.0, -0.5, sanctum.SPRING - 0.2), (0, 0, sanctum.FLOOR), fov=110.0)
        previews.render(os.path.join(common.PREVIEWS, "sanctum-plan.png"), samples=64, size=(1024, 1024))


def run():
    env = scene()
    s = bpy.context.scene
    cam = garden_light.camera((0.0, 0.0, 0.12), (0.0, 1.0, 0.12))
    cam.data.type = "PANO"
    cam.data.panorama_type = "EQUIRECTANGULAR"
    s.render.image_settings.file_format = "OPEN_EXR"
    s.render.image_settings.color_depth = "32"
    os.makedirs(SCRATCH, exist_ok=True)
    path = os.path.join(SCRATCH, "panorama.exr")
    previews.render(path, samples=512, size=PANORAMA)
    pixels = common.read_image(path)[..., :3]
    print(f"  the panorama's average is {float(pixels.mean()):.4f} (x {env['sky']['intensity']} cd/m²)")
    os.makedirs(common.PREVIEWS, exist_ok=True)
    common.write_png(
        os.path.join(common.PREVIEWS, "sanctum-panorama.png"),
        common.linear_to_srgb(common.resize_to(pixels / (1.0 + pixels), 1024, 512)),
    )
    environment.build_from("sanctum", pixels)
