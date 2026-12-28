"""The picture shown while a game is loaded (`src/loading.rs`).

- `textures/loading/table_albedo.jpg`: an old wooden box standing open on a table at night, light
  coming out of it, and over it a small world of hexagonal tiles putting itself together, the pieces
  of many games going round it. The client lays it over the whole window, its middle in the window's
  whatever the window's shape, and writes along its foot: what matters is within the middle, and the
  foot is quiet.

The shapes are Sculta's (https://github.com/wrong-nebula/sculta, 0.4.7): `../sculta/loading_box.sculta`
and `../sculta/loading_world.sculta` (`$SCULTA`, else `sculta` on `PATH`), and the pieces are the
client's own, as their steps make them. Here they are laid out, given their materials and their light,
and drawn in Cycles; then the picture is finished (`finish`): a glow round what is bright, its tones
and its colors, a little darker towards its edges."""

import math
import os
import random
import shutil
import subprocess
import tempfile

import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector

import checkers
import chessmen
import common
import dice
import previews
import stones

SHAPES = os.path.join(common.REPO, "assets-src", "sculta")
OUT = ("textures", "loading", "table_albedo.jpg")
SIZE = (2560, 1440)
QUALITY = 90
SAMPLES = 384
# Another draft each time while it is worked on: LOADING_DRAFT=0.4 draws it at that share of its size
# with few samples, into target/asset-previews/loading.jpg.
DRAFT = float(os.environ.get("LOADING_DRAFT", "0"))

MM = 0.001
# The box's rim and its hinge (`loading_box.sculta`), and how far the lid stands open.
RIM = 84 * MM
HINGE = 95 * MM
OPEN = 108.0
# The middle of the world's tiles over the table, and how far it leans to be looked at.
MIDDLE = Vector((0.0, -0.010, 0.268))
LEANS = 20.0
# How large the world is against the pieces round it, which are as large as they are.
GROWN = 1.32
# From one tile's middle to the next.
ACROSS = 51.6 * MM


# --- Shapes ------------------------------------------------------------------------------------


def sculpt(name):
    """The parts of one of Sculta's files, by their names, each at the origin and kept out of the
    picture: `lay` puts copies of them in it."""
    program = os.environ.get("SCULTA") or shutil.which("sculta")
    if not program:
        raise SystemExit("no Sculta: set SCULTA to the program (assets-src/README.md)")
    before = set(bpy.data.objects)
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, f"{name}.glb")
        shape = os.path.join(SHAPES, f"{name}.sculta")
        subprocess.run([program, "eval", "--strict", "--scene", "--out", path, shape], check=True, stdout=subprocess.DEVNULL)
        bpy.ops.import_scene.gltf(filepath=path)
    parts = {}
    for obj in set(bpy.data.objects) - before:
        if obj.type == "MESH":
            obj.data.transform(obj.matrix_world)
            obj.data.materials.clear()
            obj.data.name = obj.name.split(".")[0]
            parts[obj.data.name] = obj.data
    for obj in set(bpy.data.objects) - before:
        bpy.data.objects.remove(obj, do_unlink=True)
    return parts


def smooth(mesh, degrees):
    """Shaded round but where its faces meet at more than this."""
    mesh.shade_smooth()
    mesh.set_sharp_from_angle(angle=math.radians(degrees))


def lay(mesh, material, at=Matrix.Identity(4), name=None):
    obj = bpy.data.objects.new(name or mesh.name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    obj.matrix_world = at
    if not mesh.materials:
        mesh.materials.append(None)
    obj.material_slots[0].link = "OBJECT"
    obj.material_slots[0].material = material
    return obj


# --- Materials ---------------------------------------------------------------------------------


def paint(name, color, roughness=0.6, metallic=0.0, coat=0.0, vary=0.0, grain=300.0, glow=0.0, bump=0.0, second=None, **inputs):
    """A plain material: `vary` of its color goes light and dark in patches (to `second`, if that is
    given), `grain` of them to a metre, and `bump` roughens it by as much."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*color, 1.0)
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Coat Weight"].default_value = coat
    bsdf.inputs["Coat Roughness"].default_value = 0.12
    for key, value in inputs.items():
        bsdf.inputs[key.replace("_", " ")].default_value = value
    if glow:
        bsdf.inputs["Emission Color"].default_value = (*color, 1.0)
        bsdf.inputs["Emission Strength"].default_value = glow
    if vary or bump:
        coords = nodes.new("ShaderNodeTexCoord")
        noise = nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = grain
        noise.inputs["Detail"].default_value = 6.0
        links.new(coords.outputs["Object"], noise.inputs["Vector"])
    if vary:
        mix = nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        low = tuple(c * (1.0 - vary) for c in color)
        high = second or tuple(min(1.0, c * (1.0 + vary)) for c in color)
        mix.inputs["A"].default_value = (*low, 1.0)
        mix.inputs["B"].default_value = (*high, 1.0)
        spread = nodes.new("ShaderNodeMapRange")
        spread.inputs["From Min"].default_value = 0.32
        spread.inputs["From Max"].default_value = 0.68
        links.new(noise.outputs["Fac"], spread.inputs["Value"])
        links.new(spread.outputs["Result"], mix.inputs["Factor"])
        links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    if bump:
        rough = nodes.new("ShaderNodeBump")
        rough.inputs["Strength"].default_value = 0.6
        rough.inputs["Distance"].default_value = bump
        links.new(noise.outputs["Fac"], rough.inputs["Height"])
        links.new(rough.outputs["Normal"], bsdf.inputs["Normal"])
    return mat


def wood(name, kind, tint, metres=0.5, roughness=0.8, coat=0.35, turn=0.0):
    """One of the client's woods, laid on from every side, its grain along x."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]
    coords = nodes.new("ShaderNodeTexCoord")
    mapping = nodes.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (1.0 / metres,) * 3
    mapping.inputs["Rotation"].default_value = (0.0, 0.0, math.radians(turn))
    links.new(coords.outputs["Object"], mapping.inputs["Vector"])

    def picture(which, color):
        node = nodes.new("ShaderNodeTexImage")
        path = os.path.join(common.ASSETS, "textures", "wood", f"{kind}_{which}.jpg")
        node.image = bpy.data.images.load(path, check_existing=True)
        node.image.colorspace_settings.name = "sRGB" if color else "Non-Color"
        node.projection = "BOX"
        node.projection_blend = 0.2
        links.new(mapping.outputs["Vector"], node.inputs["Vector"])
        return node

    mix = nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.blend_type = "MULTIPLY"
    mix.inputs["Factor"].default_value = 1.0
    mix.inputs["B"].default_value = (*tint, 1.0)
    albedo = picture("albedo", True)
    links.new(albedo.outputs["Color"], mix.inputs["A"])
    links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(picture("arm", False).outputs["Color"], split.inputs["Color"])
    rough = nodes.new("ShaderNodeMath")
    rough.operation = "MULTIPLY"
    rough.inputs[1].default_value = roughness
    links.new(split.outputs["Green"], rough.inputs[0])
    links.new(rough.outputs["Value"], bsdf.inputs["Roughness"])
    relief = nodes.new("ShaderNodeBump")
    relief.inputs["Strength"].default_value = 0.25
    relief.inputs["Distance"].default_value = 0.0006
    links.new(albedo.outputs["Color"], relief.inputs["Height"])
    links.new(relief.outputs["Normal"], bsdf.inputs["Normal"])
    bsdf.inputs["Coat Weight"].default_value = coat
    bsdf.inputs["Coat Roughness"].default_value = 0.18
    return mat


def light(name, color, strength):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial")
    shines = nodes.new("ShaderNodeEmission")
    shines.inputs["Color"].default_value = (*color, 1.0)
    shines.inputs["Strength"].default_value = strength
    links.new(shines.outputs["Emission"], out.inputs["Surface"])
    return mat


AMBER = (1.0, 0.56, 0.17)


def materials():
    gold = dict(metallic=1.0, roughness=0.28, vary=0.25, grain=90.0)
    return {
        "box_wood": wood("box", "walnut", (0.40, 0.215, 0.135), metres=0.42, coat=0.5),
        "box_lining": paint("lining", (0.17, 0.012, 0.02), 0.95, vary=0.3, grain=900.0, bump=0.0004, Sheen_Weight=0.6),
        "box_metal": paint("brass", (0.72, 0.44, 0.15), **gold),
        "gilt": paint("gilt", (1.0, 0.66, 0.24), metallic=1.0, roughness=0.3),
        "table": wood("table", "walnut", (0.42, 0.27, 0.19), metres=1.1, roughness=0.62, coat=0.55),
        "tile_wood": wood("tile", "cherry", (0.30, 0.18, 0.115), metres=0.22, coat=0.2),
        "turf": paint("turf", (0.105, 0.235, 0.035), 0.95, vary=0.45, grain=420.0, bump=0.0012, second=(0.24, 0.33, 0.07)),
        "heath": paint("heath", (0.20, 0.17, 0.075), 0.95, vary=0.45, grain=380.0, bump=0.0012, second=(0.24, 0.12, 0.17)),
        "earth": paint("earth", (0.16, 0.075, 0.035), 0.95, vary=0.35, grain=420.0, bump=0.001),
        "ash": paint("ash", (0.055, 0.047, 0.045), 0.9, vary=0.35, grain=420.0, bump=0.001),
        "sand": paint("sand", (0.52, 0.36, 0.17), 0.95, vary=0.2, grain=700.0, bump=0.0004),
        "water": paint("water", (0.006, 0.105, 0.155), 0.07, vary=0.5, grain=110.0, coat=1.0, second=(0.02, 0.27, 0.29), Specular_IOR_Level=0.8),
        "rock": paint("rock", (0.215, 0.20, 0.205), 0.85, vary=0.35, grain=260.0, bump=0.0009),
        "crust": paint("crust", (0.052, 0.040, 0.040), 0.8, vary=0.45, grain=260.0, bump=0.0012),
        "snow": paint("snow", (0.86, 0.90, 0.97), 0.55, vary=0.06, grain=300.0, bump=0.0003, Subsurface_Weight=0.15),
        "lava": light("lava", (1.0, 0.17, 0.02), 26.0),
        "leaf": paint("leaf", (0.022, 0.125, 0.045), 0.8, vary=0.5, grain=130.0, bump=0.0008, second=(0.075, 0.20, 0.05)),
        "bark": paint("bark", (0.10, 0.05, 0.025), 0.9),
        "stone": paint("stone", (0.50, 0.455, 0.39), 0.85, vary=0.22, grain=420.0, bump=0.0005),
        "slate": paint("slate", (0.055, 0.105, 0.215), 0.5, vary=0.3, grain=350.0, coat=0.3),
        "flag": paint("flag", (0.62, 0.03, 0.035), 0.7),
        "plaster": paint("plaster", (0.74, 0.62, 0.45), 0.85, vary=0.12, grain=420.0),
        "thatch": paint("thatch", (0.42, 0.10, 0.045), 0.8, vary=0.35, grain=500.0, bump=0.0006),
        "corn": paint("corn", (0.62, 0.36, 0.055), 0.85, vary=0.35, grain=900.0, bump=0.001),
        "timber": paint("timber", (0.20, 0.09, 0.035), 0.6, vary=0.3, grain=400.0),
        "sail": paint("sail", (0.86, 0.79, 0.64), 0.8, Transmission_Weight=0.0, Subsurface_Weight=0.2),
        "white": paint("white", (0.86, 0.84, 0.79), 0.5),
        "red": paint("red", (0.60, 0.035, 0.03), 0.45),
        "window": light("window", (1.0, 0.60, 0.21), 13.0),
        "beacon": light("beacon", (1.0, 0.80, 0.45), 42.0),
        "rune": light("rune", (0.20, 0.72, 1.0), 9.0),
        "ivory": paint("ivory", (0.80, 0.69, 0.50), 0.33, coat=0.6, vary=0.07, grain=60.0, Subsurface_Weight=0.1),
        "ebony": paint("ebony", (0.022, 0.016, 0.015), 0.25, coat=0.7),
        "shell": paint("shell", (0.62, 0.59, 0.53), 0.25, coat=0.6, Subsurface_Weight=0.15),
        "slate_stone": paint("slate stone", (0.030, 0.033, 0.042), 0.62, vary=0.3, grain=500.0, bump=0.0002),
        "ruby": paint("ruby", (0.52, 0.012, 0.022), 0.2, coat=0.8),
        "pips": paint("pips", (0.90, 0.88, 0.82), 0.4),
        "spark": light("spark", (1.0, 0.58, 0.18), 40.0),
    }


# What each part is made of.
MADE_OF = {
    "peak_rock": "rock", "peak_snow": "snow", "fire_rock": "crust", "fire_lava": "lava",
    "wood_leaf": "leaf", "wood_bark": "bark", "castle_mound": "turf", "castle_stone": "stone",
    "castle_roof": "slate", "castle_light": "window", "castle_flag": "flag",
    "village_wall": "plaster", "village_roof": "thatch", "village_light": "window", "mill_wall": "plaster",
    "mill_cap": "slate", "mill_sail": "sail", "field_corn": "corn", "field_hay": "corn",
    "ship_wood": "timber", "ship_sail": "sail", "sea_water": "water", "beacon_rock": "rock",
    "beacon_white": "white", "beacon_red": "red", "beacon_light": "beacon", "ring_stone": "rock",
    "ring_light": "rune",
}  # fmt: skip
# Rounded rather than cut in facets, where its faces meet at less than this.
ROUND = {
    "castle_stone": 25, "castle_roof": 30, "beacon_white": 30, "beacon_red": 30, "sea_water": 60, "ship_sail": 60,
    "field_corn": 50, "box_metal": 35, "lid_metal": 35, "fire_lava": 40, "ship_wood": 25,
}  # fmt: skip


# --- The world ---------------------------------------------------------------------------------

# A kind of tile: what lies on it, what stands there, and whether it holds water.
KINDS = {
    "peak": ("ash", ["peak_rock", "peak_snow"]),
    "fire": ("ash", ["fire_rock", "fire_lava"]),
    "wood": ("turf", ["wood_leaf", "wood_bark"]),
    "castle": ("turf", ["castle_mound", "castle_stone", "castle_roof", "castle_light", "castle_flag"]),
    "village": ("turf", ["village_wall", "village_roof", "village_light", "mill_wall", "mill_cap", "mill_sail"]),
    "field": ("earth", ["field_corn", "field_hay"]),
    "ring": ("heath", ["ring_stone", "ring_light"]),
    "sea": ("sand", ["sea_water"]),
    "ship": ("sand", ["sea_water", "ship_wood", "ship_sail"]),
    "beacon": ("sand", ["sea_water", "beacon_rock", "beacon_white", "beacon_red", "beacon_light"]),
    "turf": ("turf", []),
}
# The tiles that have found their places: how far along x and along the slant, what is there, how it is
# turned (in sixths of a turn), and how high it stands over the lowest, in millimetres.
LAID = [
    (0, 0, "castle", 0, 9),
    (-1, 1, "peak", 2, 13), (0, 1, "wood", 1, 11), (-1, 2, "fire", 0, 19), (-2, 2, "peak", 5, 20),
    (0, 2, "peak", 3, 17), (1, 0, "village", 0, 4), (-1, 0, "wood", 3, 6), (0, -1, "field", 0, 1),
    (1, -1, "ship", 0, -3), (-2, 1, "ring", 0, 9), (1, 1, "wood", 2, 8), (-1, -1, "sea", 0, -4), (2, -1, "beacon", 0, -2),
]  # fmt: skip
# And those on their way: where, about the world's middle in metres, what, how large they are to be seen
# (they are as far off as that), and how they are turned, in degrees.
COMING = [
    ((-0.262, -0.020, -0.070), "wood", (30, -22, 12)),
    ((0.290, 0.030, 0.030), "peak", (4, 24, 20)),
    ((0.212, -0.080, -0.098), "field", (38, 18, 28)),
    ((-0.150, -0.105, -0.118), "village", (30, -20, -16)),
    ((-0.300, 0.050, 0.066), "ship", (22, 22, -30)),
]


def tile(kind, at, parts, made):
    floor, stands = KINDS[kind]
    holds = floor == "sand"
    lay(parts["tile_wood"], made["tile_wood"], at)
    lay(parts["rim_top" if holds else "turf_top"], made[floor], at)
    if holds:
        lay(parts["turf_top"], made[floor], at @ Matrix.Translation((0, 0, -2.6 * MM)) @ Matrix.Diagonal((0.95, 0.95, 1.0, 1.0)))
    for part in stands:
        where = at
        if part.startswith("ship"):
            where = at @ Matrix.Rotation(math.radians(200), 4, "Z") @ Matrix.Rotation(math.radians(5), 4, "X")
        lay(parts[part], made[MADE_OF[part]], where)


def world(parts, made):
    whole = Matrix.Translation(MIDDLE) @ Matrix.Rotation(math.radians(LEANS), 4, "X") @ Matrix.Scale(GROWN, 4)
    for along, slant, kind, turned, high in LAID:
        x = ACROSS * (along + slant * 0.5)
        y = ACROSS * slant * math.sqrt(3) / 2
        turn = Matrix.Rotation(math.radians(60 * turned), 4, "Z")
        tile(kind, whole @ Matrix.Translation((x, y, high * MM)) @ turn, parts, made)
    for at, kind, turns in COMING:
        turn = Euler([math.radians(t) for t in turns]).to_matrix().to_4x4()
        tile(kind, Matrix.Translation(MIDDLE + Vector(at)) @ turn @ Matrix.Scale(1.12, 4), parts, made)


# --- What goes round it --------------------------------------------------------------------------


def path(t):
    """Where the pieces go: out of the box and round the world, wider and higher; `t` from 0 to 1."""
    turn = math.radians(-60 + 700 * t)
    out = 0.040 + 0.265 * t**0.8
    return Vector((out * 1.22 * math.cos(turn), out * 0.72 * math.sin(turn) - 0.012, RIM - 0.020 + 0.315 * t**0.92))


def pieces(made):
    def solid(obj):
        mesh = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        return mesh

    def man(name):
        obj = chessmen.make(name)
        return solid(obj[0] if isinstance(obj, tuple) else obj)

    chess = {name: man(name) for name in ("king", "queen", "knight", "rook", "bishop", "pawn")}
    stone = solid(stones.make_stone_object())
    draught = checkers.make("man")
    draught = solid(draught[0] if isinstance(draught, tuple) else draught)
    cube = dice.die()
    cube = solid(cube[0] if isinstance(cube, tuple) else cube)
    centre = {id(m): sum((Vector(c) for c in bounds(m)), Vector()) / 2 for m in [*chess.values(), stone, draught, cube]}

    def put(mesh, material, at, turns, size=1.0):
        turn = Euler([math.radians(t) for t in turns]).to_matrix().to_4x4()
        obj = lay(mesh, material, Matrix.Translation(at) @ turn @ Matrix.Scale(size, 4) @ Matrix.Translation(-centre[id(mesh)]))
        for slot in obj.material_slots[1:]:
            slot.link = "OBJECT"
            slot.material = made["pips"] if material is not made["ivory"] else made["ebony"]
        return obj

    # Along the way they go round, from the box: which, of what, and how turned.
    round_it = [
        (0.125, "pawn", "ivory", (35, 30, 0)), (0.215, "die", "ruby", (30, 40, 10)), (0.27, "stone", "slate_stone", (35, 10, 0)),
        (0.322, "draught", "ebony", (32, -18, 0)), (0.375, "rook", "ebony", (-25, 35, 0)), (0.475, "die", "ivory", (20, 35, 50)),
        (0.535, "knight", "ivory", (12, -24, 150)), (0.595, "stone", "slate_stone", (30, -20, 0)), (0.645, "pawn", "ebony", (-30, 25, 0)),
        (0.70, "draught", "ruby", (38, -24, 0)), (0.755, "bishop", "ebony", (10, 30, 0)), (0.80, "die", "ruby", (55, 25, 20)),
        (0.845, "queen", "ivory", (14, 22, 0)), (0.90, "stone", "slate_stone", (35, 25, 0)), (0.945, "king", "ivory", (8, -20, 0)),
        (1.02, "die", "ruby", (35, 15, 65)),
    ]  # fmt: skip
    shapes = {"stone": stone, "die": cube, "draught": draught, **chess}
    for t, what, of, turns in round_it:
        put(shapes[what], made[of], path(t), turns, 1.42 if what in chess else 1.3)

    # And a few lying on the table, near its edges, out of the way of the words.
    def lie(mesh, material, x, y, turns, up=None):
        obj = put(mesh, material, (0, 0, 0), turns)
        low = min((obj.matrix_world @ v.co).z for v in mesh.vertices)
        obj.matrix_world = Matrix.Translation((x, y, -low if up is None else up)) @ obj.matrix_world

    lie(chess["knight"], made["ebony"], -0.226, -0.085, (0, 0, 40))
    lie(stone, made["shell"], -0.188, -0.150, (0, 0, 0))
    lie(stone, made["slate_stone"], -0.214, -0.168, (0, 0, 0))
    lie(cube, made["ivory"], 0.206, -0.142, (0, 0, 28))
    lie(cube, made["ruby"], 0.236, -0.108, (90, 0, 62))
    lie(draught, made["ruby"], 0.262, -0.020, (0, 0, 0))
    lie(draught, made["ivory"], 0.262, -0.020, (0, 0, 0), up=0.0092)
    lie(chess["pawn"], made["ivory"], -0.262, 0.004, (0, 0, 0))
    lie(chess["rook"], made["ivory"], 0.308, 0.052, (0, 0, 0))


def bounds(mesh):
    points = np.array([v.co for v in mesh.vertices])
    return points.min(axis=0), points.max(axis=0)


def sparks(made):
    """Motes of light that come out of the box and go the pieces' way: one mesh, for there are thousands."""
    rng = random.Random(11)
    motes = []
    for i in range(3400):
        t = rng.random() ** 0.8 * 1.10
        # Most keep to the way; some have strayed from it.
        loose = 0.0022 + 0.0060 * t if i % 9 else 0.010 + 0.030 * t
        motes.append((path(t) + Vector([rng.gauss(0, loose) for _ in range(3)]), 0.00016 + 0.00062 * rng.random() ** 5))
    for _ in range(150):
        at = Vector((rng.gauss(0, 0.075), rng.gauss(0, 0.05), RIM + abs(rng.gauss(0, 0.13))))
        motes.append((at, 0.00018 + 0.0004 * rng.random() ** 3))
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=2, radius=1.0)
    ball = bpy.context.object
    corners = np.array([v.co for v in ball.data.vertices])
    faces = np.array([p.vertices for p in ball.data.polygons])
    bpy.data.objects.remove(ball, do_unlink=True)
    places = np.concatenate([corners * size + np.array(at) for at, size in motes])
    turns = np.concatenate([faces + i * len(corners) for i in range(len(motes))])
    mesh = bpy.data.meshes.new("Sparks")
    mesh.from_pydata(places.tolist(), [], turns.tolist())
    lay(mesh, made["spark"])


# --- The room ----------------------------------------------------------------------------------


def room(made):
    """The table, and far behind it shelves of boxes with small lamps along them, out of focus."""
    top = previews.box("Table", (3.2, 2.0, 0.05), (0, 0.35, -0.025), made["table"])
    del top
    rng = random.Random(5)
    shades = [(0.16, 0.03, 0.03), (0.03, 0.07, 0.15), (0.05, 0.11, 0.06), (0.20, 0.12, 0.04), (0.09, 0.035, 0.11), (0.19, 0.16, 0.11)]
    covers = [paint(f"cover {i}", c, 0.6, vary=0.15, grain=8.0) for i, c in enumerate(shades)]
    case = paint("case", (0.055, 0.028, 0.016), 0.6)
    back = 2.9
    for level in range(5):
        z = -0.42 + 0.40 * level
        previews.box("Shelf", (5.2, 0.34, 0.03), (0, back, z), case)
        x = -2.55
        while x < 2.5:
            wide = rng.uniform(0.035, 0.085)
            if rng.random() < 0.13:
                x += rng.uniform(0.08, 0.26)
                continue
            tall = rng.uniform(0.20, 0.33)
            previews.box("Cover", (wide, 0.26, tall), (x + wide / 2, back + rng.uniform(-0.02, 0.03), z + 0.015 + tall / 2), rng.choice(covers))
            x += wide + 0.004
    previews.box("Wall", (6.4, 0.05, 3.0), (0, back + 0.2, 0.6), paint("wall", (0.030, 0.034, 0.055), 0.9))
    bulb = light("bulb", (1.0, 0.50, 0.16), 34.0)
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.011)
    ball = bpy.context.object
    mesh = ball.data
    bpy.data.objects.remove(ball, do_unlink=True)
    for level, start, end in ((1, -2.2, -0.75), (2, -2.4, -0.55), (3, -2.2, -0.75), (1, 0.75, 2.2), (2, 0.55, 2.4), (3, 0.75, 2.2)):
        n = 9
        for i in range(n):
            x = start + (end - start) * (i + rng.uniform(-0.25, 0.25)) / (n - 1)
            sag = 0.05 * math.sin(math.pi * 3 * i / (n - 1)) ** 2
            lay(mesh, bulb, Matrix.Translation((x, back - 0.24, -0.42 + 0.40 * level + 0.33 - sag)))


def lamp(kind, name, at, towards, color, watts, size, spread=None):
    data = bpy.data.lights.new(name, kind)
    data.color = color
    data.energy = watts
    if kind == "AREA":
        data.shape = "RECTANGLE" if isinstance(size, tuple) else "DISK"
        data.size = size[0] if isinstance(size, tuple) else size
        if isinstance(size, tuple):
            data.size_y = size[1]
        if spread:
            data.spread = math.radians(spread)
    else:
        data.shadow_soft_size = size
    obj = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(obj)
    obj.location = at
    obj.rotation_euler = (Vector(towards) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    return obj


def lights():
    world = bpy.data.worlds.new("Night")
    bpy.context.scene.world = world
    world.use_nodes = True
    sky = world.node_tree.nodes["Background"]
    sky.inputs["Color"].default_value = (0.055, 0.085, 0.19, 1.0)
    sky.inputs["Strength"].default_value = 0.16
    # What comes out of the box.
    lamp("AREA", "Within", (0, 0, 0.022), (0, 0, 1), AMBER, 2.0, (0.20, 0.12), spread=110)
    lamp("POINT", "Heart", (0, -0.01, 0.125), (0, 0, 1), AMBER, 0.10, 0.03)
    # The moon from behind on the left, a lamp of the room's on the right, and a little from the front.
    lamp("AREA", "Moon", (-0.85, 0.75, 0.95), MIDDLE, (0.42, 0.60, 1.0), 34.0, 0.30)
    lamp("AREA", "Lamp", (0.95, -0.55, 0.85), MIDDLE, (1.0, 0.76, 0.52), 13.0, 0.40)
    lamp("AREA", "Front", (-0.35, -1.2, 0.75), MIDDLE, (0.80, 0.86, 1.0), 5.0, 0.6)
    lamp("AREA", "Shelves", (0, 1.7, 1.5), (0, 2.9, 0.3), (1.0, 0.62, 0.32), 11.0, 1.6)


def air():
    """The air over the box, which the light is seen in."""
    bpy.ops.mesh.primitive_cone_add(vertices=48, radius1=0.10, radius2=0.33, depth=0.42, location=(0, 0.0, RIM - 0.03 + 0.21))
    obj = bpy.context.object
    obj.scale = (1.15, 0.8, 1.0)
    mat = bpy.data.materials.new("air")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial")
    fog = nodes.new("ShaderNodeVolumePrincipled")
    fog.inputs["Color"].default_value = (1.0, 0.72, 0.40, 1.0)
    fog.inputs["Anisotropy"].default_value = 0.25
    coords = nodes.new("ShaderNodeTexCoord")
    # Thickest over the box, nothing at the edges.
    ball = nodes.new("ShaderNodeTexGradient")
    ball.gradient_type = "SPHERICAL"
    place = nodes.new("ShaderNodeMapping")
    place.inputs["Location"].default_value = (0, 0, 0.82)
    place.inputs["Scale"].default_value = (3.4, 3.4, 4.0)
    links.new(coords.outputs["Object"], place.inputs["Vector"])
    links.new(place.outputs["Vector"], ball.inputs["Vector"])
    thick = nodes.new("ShaderNodeMath")
    thick.operation = "MULTIPLY"
    thick.inputs[1].default_value = 0.85
    links.new(ball.outputs["Fac"], thick.inputs[0])
    links.new(thick.outputs["Value"], fog.inputs["Density"])
    links.new(fog.outputs["Volume"], out.inputs["Volume"])
    obj.data.materials.append(mat)


def camera():
    data = bpy.data.cameras.new("Camera")
    cam = bpy.data.objects.new("Camera", data)
    bpy.context.scene.collection.objects.link(cam)
    bpy.context.scene.camera = cam
    cam.location = (0.0, -1.06, 0.385)
    cam.rotation_euler = (Vector((0.0, 0.0, 0.177)) - cam.location).to_track_quat("-Z", "Y").to_euler()
    data.lens = 42.5
    data.clip_start = 0.01
    data.dof.use_dof = True
    data.dof.focus_distance = (Vector((0.0, -0.05, 0.28)) - cam.location).length
    data.dof.aperture_fstop = 3.6
    data.dof.aperture_blades = 7


# --- The picture ---------------------------------------------------------------------------------


def scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    made = materials()
    box, parts = sculpt("loading_box"), sculpt("loading_world")
    for name, mesh in {**box, **parts}.items():
        if name in ROUND:
            smooth(mesh, ROUND[name])
        else:
            mesh.shade_flat()
    for name in ("box_wood", "box_lining", "box_metal"):
        lay(box[name], made[name])
    lid = Matrix.Translation((0, HINGE, RIM)) @ Matrix.Rotation(math.radians(-OPEN), 4, "X")
    for name, of in (("lid_wood", "box_wood"), ("lid_lining", "box_lining"), ("lid_metal", "box_metal"), ("lid_gilt", "gilt")):
        lay(box[name], made[of], lid)
    world(parts, made)
    pieces(made)
    sparks(made)
    room(made)
    lights()
    air()
    camera()


def blurred(pixels, radius):
    """Softened by this many texels: a Gaussian, one way and then the other."""
    reach = max(1, int(radius * 3))
    x = np.arange(-reach, reach + 1)
    kernel = np.exp(-0.5 * (x / radius) ** 2)
    kernel /= kernel.sum()
    spread = [np.fft.rfft(kernel, n) for n in (pixels.shape[0] + 2 * reach, pixels.shape[1] + 2 * reach)]
    out = pixels
    for axis, k in enumerate(spread):
        pad = [(0, 0)] * 3
        pad[axis] = (reach, reach)
        wide = np.pad(out, pad, mode="edge")
        n = wide.shape[axis]
        shape = [1, 1, 1]
        shape[axis] = -1
        wide = np.fft.irfft(np.fft.rfft(wide, axis=axis) * k.reshape(shape), n, axis=axis)
        cut = [slice(None)] * 3
        cut[axis] = slice(2 * reach, 2 * reach + out.shape[axis])
        out = wide[tuple(cut)]
    return out


def film(x):
    """Light as a film takes it: what is bright bends over rather than being cut off."""
    a, b, c, d, e = 2.51, 0.03, 2.43, 0.59, 0.14
    return np.clip(x * (a * x + b) / (x * (c * x + d) + e), 0.0, 1.0)


def finish(light_in):
    """The drawn light as a picture: a glow round what is bright, its tones, and its edges."""
    h, w, _ = light_in.shape
    share = w / 2560.0
    lit = np.maximum(light_in[..., :3], 0.0).astype(np.float64)
    bright = np.minimum(np.maximum(lit - 0.9, 0.0), 14.0)
    glow = 0.24 * blurred(bright, 5 * share) + 0.12 * blurred(bright, 24 * share) + 0.09 * blurred(bright, 100 * share)
    lit = lit + glow
    y, x = np.mgrid[0:h, 0:w]
    away = np.hypot((x / w - 0.5) * 1.12, (y / h - 0.46) * 0.98)
    lit *= (1.0 - 0.72 * np.clip((away - 0.24) / 0.52, 0.0, 1.0) ** 1.5)[..., None]
    # Its foot goes dark, for the words.
    foot = np.clip((y / h - 0.80) / 0.20, 0.0, 1.0)
    lit *= (1.0 - 0.55 * foot * foot * (3 - 2 * foot))[..., None]
    toned = film(lit * 0.92)
    grey = toned @ np.array([0.2126, 0.7152, 0.0722])
    # A little more color, the shadows cooler and the lights warmer.
    toned = grey[..., None] + (toned - grey[..., None]) * 1.10
    dark = (1.0 - np.clip(grey * 2.6, 0.0, 1.0))[..., None]
    toned = toned + dark * np.array([-0.0015, 0.0008, 0.0070])
    out = common.linear_to_srgb(np.clip(toned, 0.0, 1.0))
    grain = np.random.default_rng(3).normal(0.0, 0.0045, (h, w, 1))
    return np.clip(out + grain, 0.0, 1.0)


def run():
    scene()
    share = DRAFT or 1.0
    s = bpy.context.scene
    s.render.image_settings.file_format = "OPEN_EXR"
    s.render.image_settings.color_depth = "32"
    s.cycles.volume_step_rate = 1.0
    s.cycles.max_bounces = 10
    s.cycles.sample_clamp_indirect = 6.0
    s.cycles.seed = 1
    os.makedirs(common.PREVIEWS, exist_ok=True)
    raw = os.path.join(common.PREVIEWS, "loading.exr")
    size = tuple(int(round(v * share)) for v in SIZE)
    previews.render(raw, samples=96 if DRAFT else SAMPLES, size=size)
    done = finish(common.read_image(raw))
    out = os.path.join(common.PREVIEWS, "loading.jpg") if DRAFT else common.output(*OUT)
    common.write_jpeg(out, done, QUALITY)
