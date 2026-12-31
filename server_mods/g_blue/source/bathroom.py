"""Makes bathroom.blend, where each piece of furniture carries what stops the units around it.

blender --background --python bathroom.py -- OUTPUT.blend
One Blender unit is one unit of the game. Change the result in Blender, then export it with export_stage.py.
"""
import math
import sys
from contextlib import contextmanager
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

OUTPUT = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
RANDOM = np.random.default_rng(7)
HALF = 5800.0
WALL = 4200.0
TUB = {"middle": (0.0, 3500.0), "half": (2700.0, 1300.0), "height": 1300.0, "rim": 210.0, "water": 900.0}

# Polygons in the space of the game of the furniture that is being made.
floors, walls, ceilings = [], [], []


def to_blender(point):
    """The game has its height along Y, Blender along Z."""
    return Vector((point[0], -point[2], point[1]))


def collection(name):
    """A collection of the file. export_stage.py gives each one its role."""
    found = bpy.data.collections.get(name)
    if found is None:
        found = bpy.data.collections.new(name)
        bpy.context.scene.collection.children.link(found)
    return found


@contextmanager
def furniture(name, place):
    """What is made inside goes with an empty at `place`, and so do its surfaces."""
    before = set(bpy.data.objects)
    yield
    made = [thing for thing in bpy.data.objects if thing not in before]
    handle = bpy.data.objects.new(name, None)
    handle.empty_display_size = 200.0
    handle.location = to_blender(place)
    collection("seen").objects.link(handle)
    for role, polygons in (("floor", floors), ("walls", walls), ("ceiling", ceilings)):
        if polygons:
            made.append(surface(f"{role}_{name}", role, polygons))
            polygons.clear()
    bpy.context.view_layer.update()
    for thing in made:
        thing.parent = handle
        thing.matrix_parent_inverse = handle.matrix_world.inverted()


def surface(name, role, polygons):
    """A surface nobody sees, in the collection of its role."""
    mesh = bpy.data.meshes.new(name)
    points, faces = [], []
    for polygon in polygons:
        faces.append(tuple(range(len(points), len(points) + len(polygon))))
        points += [to_blender(point) for point in polygon]
    mesh.from_pydata(points, [], faces)
    thing = bpy.data.objects.new(name, mesh)
    thing.display_type = "WIRE"
    thing.hide_render = True
    collection(role).objects.link(thing)
    return thing


# ---------------------------------------------------------------- pictures

def noise(size, cells, octaves=4):
    """Soft noise from 0 to 1 that repeats at its edges."""
    total, weight = np.zeros((size, size)), 0.0
    for octave in range(octaves):
        count = cells * 2 ** octave
        grid = RANDOM.random((count, count))
        steps = np.arange(size) * count / size
        low = steps.astype(int)
        share = steps - low
        share = share * share * (3 - 2 * share)
        high = (low + 1) % count
        top = grid[np.ix_(low, low)] * (1 - share) + grid[np.ix_(low, high)] * share
        bottom = grid[np.ix_(high, low)] * (1 - share) + grid[np.ix_(high, high)] * share
        total += (top * (1 - share[:, None]) + bottom * share[:, None]) / 2 ** octave
        weight += 1 / 2 ** octave
    return total / weight


def picture(name, colours):
    size = colours.shape[0]
    image = bpy.data.images.new(name, size, colours.shape[1])
    pixels = np.ones((size, colours.shape[1], 4), dtype=np.float32)
    pixels[..., :3] = np.clip(colours, 0, 1)
    image.pixels.foreach_set(pixels.ravel())
    image.pack()
    return image


def tiles(size, count, colours, joint, joint_colour, shine=0.05):
    rows, columns = np.mgrid[0:size, 0:size] * count / size
    across, down = columns % 1, rows % 1
    chosen = (rows.astype(int) + columns.astype(int)) % len(colours)
    shades = 1 + (RANDOM.random((count, count)) - 0.5) * 0.07
    colour = np.array(colours)[chosen] * shades[rows.astype(int), columns.astype(int), None]
    edge = np.minimum(np.minimum(across, 1 - across), np.minimum(down, 1 - down))
    colour = colour + shine * (np.clip((across + down) / 2, 0, 1) - 0.5)[..., None]
    bevel = np.clip((edge - joint) / 0.05, 0, 1)[..., None]
    colour = colour * (0.86 + 0.14 * bevel)
    in_joint = (edge < joint)[..., None]
    grain = (noise(size, 16) * 0.12 - 0.06)[..., None]
    return np.where(in_joint, np.array(joint_colour) + grain, colour)


def wood(size):
    rows = np.linspace(0, 1, size)[:, None]
    wave = noise(size, 3) * 0.6 + rows * 9
    grain = 0.5 + 0.5 * np.sin(wave * 2 * math.pi * 1.0)
    fine = np.repeat(RANDOM.random((size, 1)), size, axis=1) * 0.25 + noise(size, 8) * 0.2
    share = np.clip(grain * 0.55 + fine, 0, 1)[..., None]
    return np.array([0.78, 0.52, 0.29]) * (1 - share) + np.array([0.60, 0.36, 0.17]) * share


def cloth(size, stripes, base, other):
    rows, columns = np.mgrid[0:size, 0:size]
    is_striped = np.zeros((size, size), dtype=bool)
    for start, end in stripes:
        is_striped |= (rows / size >= start) & (rows / size < end)
    colour = np.where(is_striped[..., None], np.array(other), np.array(base))
    loops = 0.88 + 0.12 * ((np.sin(rows * 1.55) * np.sin(columns * 1.55)) * 0.5 + 0.5)
    return colour * (loops * (0.92 + 0.12 * noise(size, 12)))[..., None]


def water(size):
    base = np.array([0.24, 0.62, 0.86])
    lines = np.abs(noise(size, 5) - 0.5) + np.abs(noise(size, 9) - 0.5) * 0.6
    light = np.clip(1 - lines * 5.5, 0, 1) ** 2
    return base * (0.86 + 0.25 * noise(size, 4))[..., None] + light[..., None] * np.array([0.42, 0.34, 0.2])


def sky(size):
    height = np.linspace(-1, 1, size)[:, None]
    share = np.clip(height * 1.3, 0, 1)
    colour = np.array([0.93, 0.95, 0.97]) * (1 - share)[..., None] + np.array([0.42, 0.68, 0.93]) * share[..., None]
    clouds = np.clip((noise(size, 4, 6) - 0.52) * 4.5, 0, 1) * np.clip(1.2 - np.abs(height - 0.35) * 1.6, 0, 1)
    return colour * (1 - clouds[..., None]) + np.array([1.0, 1.0, 1.0]) * clouds[..., None]


def label(size, base, band, mark):
    rows, columns = np.mgrid[0:size, 0:size] / size
    colour = np.tile(np.array(base, dtype=float), (size, size, 1))
    in_band = (rows > 0.25) & (rows < 0.72)
    colour[in_band] = band
    for turn in range(2):
        away = np.hypot(columns - 0.25 - 0.5 * turn, (rows - 0.49) * 1.6)
        colour[away < 0.17] = mark
        colour[away < 0.10] = base
        colour[(np.abs(rows - 0.31) < 0.012) | (np.abs(rows - 0.66) < 0.012)] = mark
    return colour * (0.96 + 0.06 * noise(size, 6))[..., None]


def plain(colour, size=64, spread=0.05):
    return np.array(colour) * (1 - spread / 2 + spread * noise(size, 4))[..., None]


def dial(size):
    rows, columns = np.mgrid[0:size, 0:size] / size - 0.5
    away, turn = np.hypot(rows, columns), np.arctan2(rows, columns)
    colour = np.tile(np.array([0.93, 0.94, 0.95]), (size, size, 1))
    ribs = (np.sin(columns * size * 0.35) > 0.55) & (rows < 0.12)
    colour[ribs] = [0.78, 0.80, 0.83]
    face = np.hypot(rows - 0.28, columns)
    colour[face < 0.19] = [0.18, 0.20, 0.24]
    colour[face < 0.17] = [1.0, 1.0, 0.97]
    angle = np.arctan2(rows - 0.28, columns)
    ticks = (np.abs(((angle * 12 / math.pi) % 1) - 0.5) > 0.40) & (face > 0.125) & (face < 0.16)
    colour[ticks] = [0.15, 0.17, 0.2]
    needle = (np.abs(columns + (rows - 0.28) * 0.35) < 0.008) & (rows > 0.28) & (face < 0.14)
    colour[needle] = [0.85, 0.12, 0.10]
    return colour


# ---------------------------------------------------------------- surfaces

materials = {}


def material(name, colours, is_shiny=False, has_back=True):
    """A surface that shows a picture, on both sides unless it has no back."""
    made = bpy.data.materials.new(name)
    made.use_backface_culling = not has_back
    made.use_nodes = True
    nodes, links = made.node_tree.nodes, made.node_tree.links
    shader = nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 0.25 if is_shiny else 0.95
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = picture(name, colours)
    links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    materials[name] = made


def add(name, mesh, kind, flat=False):
    thing = bpy.data.objects.new(name, mesh)
    collection("seen").objects.link(thing)
    mesh.materials.append(materials[kind])
    for face in mesh.polygons:
        face.use_smooth = not flat
    return thing


def from_faces(name, faces, kind, scale, flat=True, cut=0.0):
    """Polygons of the game, each one with a picture laid along its own plane, a picture being `scale` wide."""
    shape = bmesh.new()
    layer = shape.loops.layers.uv.new("UVMap")
    for corners in faces:
        face = shape.faces.new([shape.verts.new(to_blender(corner)) for corner in corners])
        face.normal_update()
        normal = face.normal
        along = Vector((1, 0, 0)) if abs(normal.x) < 0.7 else Vector((0, 1, 0))
        along = (along - normal * along.dot(normal)).normalized()
        down = normal.cross(along)
        for loop in face.loops:
            loop[layer].uv = (loop.vert.co.dot(along) / scale, loop.vert.co.dot(down) / scale)
    if cut:
        while True:
            long = [edge for edge in shape.edges if edge.calc_length() > cut]
            if not long:
                break
            bmesh.ops.subdivide_edges(shape, edges=long, cuts=1, use_grid_fill=True)
    bmesh.ops.triangulate(shape, faces=shape.faces)
    mesh = bpy.data.meshes.new(name)
    shape.to_mesh(mesh)
    shape.free()
    return add(name, mesh, kind, flat)


def corners_of(middle, half, turn=0.0):
    """Corners of a rectangle seen from above."""
    cosine, sine = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    return [
        (middle[0] + x * half[0] * cosine + z * half[1] * sine, middle[1] - x * half[0] * sine + z * half[1] * cosine)
        for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))
    ]


def solid(corners, low, high, has_ceiling=False):
    """What stops the units around a column, and what they stand on."""
    # Seen from above with Z going down the page, these corners turn clockwise.
    ring = list(corners)
    floors.append([(x, high, z) for x, z in reversed(ring)])
    for (x, z), (next_x, next_z) in zip(ring, ring[1:] + ring[:1]):
        walls.append([(x, low, z), (x, high, z), (next_x, high, next_z), (next_x, low, next_z)])
    if has_ceiling:
        ceilings.append([(x, low, z) for x, z in ring])


def rounded(name, middle, half, low, high, round_by, kind, turn=0.0, scale=None, cuts=4):
    """A box with soft edges, whose picture is laid from above and from the sides."""
    shape = bmesh.new()
    bmesh.ops.create_cube(shape, size=1.0)
    size = (half[0] * 2, half[1] * 2, high - low)
    bmesh.ops.scale(shape, vec=size, verts=shape.verts)
    bmesh.ops.bevel(shape, geom=shape.edges, offset=round_by, segments=cuts, affect="EDGES", profile=0.5)
    layer = shape.loops.layers.uv.new("UVMap")
    scale = scale or max(size)
    for face in shape.faces:
        axis = max(range(3), key=lambda one: abs(face.normal[one]))
        first, second = [one for one in range(3) if one != axis]
        for loop in face.loops:
            place = loop.vert.co
            loop[layer].uv = (place[first] / scale + 0.5, place[second] / scale + 0.5)
    mesh = bpy.data.meshes.new(name)
    shape.to_mesh(mesh)
    shape.free()
    thing = add(name, mesh, kind)
    thing.matrix_world = Matrix.Translation(to_blender((middle[0], (low + high) / 2, middle[1]))) @ Matrix.Rotation(
        math.radians(turn), 4, "Z"
    )
    return thing


def lathe(name, profile, kind, middle, sides=32, turns=1.0, matrix=None):
    """A shape turned around its height: `profile` gives its radius and its height, from the bottom to the top."""
    points, faces, places = [], [], []
    length = [0.0]
    for (radius, height), (next_radius, next_height) in zip(profile, profile[1:]):
        length.append(length[-1] + math.hypot(next_radius - radius, next_height - height))
    for (radius, height), along in zip(profile, length):
        for side in range(sides + 1):
            angle = 2 * math.pi * side / sides
            points.append((radius * math.cos(angle), radius * math.sin(angle), height))
            places.append((turns * side / sides, along / length[-1]))
    for ring in range(len(profile) - 1):
        for side in range(sides):
            first = ring * (sides + 1) + side
            faces.append((first, first + 1, first + sides + 2, first + sides + 1))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces)
    layer = mesh.uv_layers.new(name="UVMap")
    for loop in mesh.loops:
        layer.data[loop.index].uv = places[loop.vertex_index]
    thing = add(name, mesh, kind)
    thing.matrix_world = Matrix.Translation(to_blender(middle)) @ (matrix or Matrix.Identity(4))
    return thing


def circle(middle, radius, sides=12):
    return [
        (middle[0] + radius * math.cos(-2 * math.pi * side / sides), middle[1] + radius * math.sin(2 * math.pi * side / sides))
        for side in range(sides)
    ][::-1]


def ball(name, middle, sizes, kind, turn=0.0):
    shape = bmesh.new()
    bmesh.ops.create_uvsphere(shape, u_segments=24, v_segments=14, radius=1.0, calc_uvs=True)
    bmesh.ops.scale(shape, vec=(sizes[0], sizes[2], sizes[1]), verts=shape.verts)
    mesh = bpy.data.meshes.new(name)
    shape.to_mesh(mesh)
    shape.free()
    thing = add(name, mesh, kind)
    thing.matrix_world = Matrix.Translation(to_blender(middle)) @ Matrix.Rotation(math.radians(turn), 4, "Z")
    return thing


# ---------------------------------------------------------------- the room

def make_materials():
    material("floor_tiles", tiles(512, 4, [(0.90, 0.95, 0.97), (0.55, 0.76, 0.86)], 0.018, (0.52, 0.55, 0.57)))
    # The room is seen from outside before a battle: the walls that are in front must not hide it.
    material("wall_tiles", tiles(512, 4, [(0.95, 0.96, 0.96)], 0.014, (0.70, 0.74, 0.77)), has_back=False)
    material("border_tiles", tiles(256, 2, [(0.20, 0.45, 0.78), (0.28, 0.56, 0.86)], 0.02, (0.85, 0.88, 0.9)), has_back=False)
    material("enamel", plain((0.96, 0.96, 0.95), spread=0.03), is_shiny=True)
    material("water", water(512), is_shiny=True)
    material("wood", wood(256))
    material("mat", cloth(256, [(0.1, 0.16), (0.84, 0.9)], (0.22, 0.42, 0.74), (0.93, 0.95, 0.97)))
    material("towel", cloth(256, [(0.08, 0.14), (0.18, 0.21), (0.79, 0.82), (0.86, 0.92)], (0.97, 0.90, 0.62), (0.93, 0.47, 0.28)))
    material("green_towel", cloth(128, [(0.45, 0.55)], (0.58, 0.82, 0.62), (0.97, 0.98, 0.95)))
    material("pink_towel", cloth(128, [(0.45, 0.55)], (0.95, 0.66, 0.72), (0.99, 0.97, 0.97)))
    material("white_towel", cloth(128, [(0.45, 0.55)], (0.95, 0.96, 0.97), (0.45, 0.62, 0.86)))
    material("duck", plain((0.99, 0.82, 0.14), spread=0.06), is_shiny=True)
    material("beak", plain((0.96, 0.45, 0.10)))
    material("black", plain((0.07, 0.07, 0.09)))
    material("chrome", np.repeat(np.clip(0.55 + 0.45 * np.sin(np.linspace(0, 9, 64)), 0.25, 1)[:, None, None], 64, axis=1) * np.array([0.93, 0.96, 1.0]), is_shiny=True)
    material("shampoo", label(256, (0.95, 0.42, 0.55), (0.99, 0.96, 0.9), (0.80, 0.20, 0.42)), is_shiny=True)
    material("gel", label(256, (0.30, 0.72, 0.62), (0.96, 0.99, 0.95), (0.12, 0.50, 0.55)), is_shiny=True)
    material("cap", plain((0.97, 0.97, 0.96)))
    material("soap", plain((0.98, 0.93, 0.80), spread=0.08))
    material("foam", plain((0.99, 1.0, 1.0), spread=0.06))
    material("bucket", plain((0.24, 0.50, 0.88), spread=0.05))
    material("paste", label(256, (0.97, 0.98, 0.99), (0.20, 0.52, 0.85), (0.93, 0.25, 0.22)))
    material("scale", dial(256))
    material("cup", plain((0.62, 0.86, 0.90), spread=0.04), is_shiny=True)
    material("brush", plain((0.93, 0.32, 0.30)))
    material("sky", sky(512))


def make_room():
    from_faces("room_floor", [[(-HALF, 0, HALF), (HALF, 0, HALF), (HALF, 0, -HALF), (-HALF, 0, -HALF)]], "floor_tiles", 2400.0, cut=130.0)
    floors.append([(-HALF, 0, HALF), (HALF, 0, HALF), (HALF, 0, -HALF), (-HALF, 0, -HALF)])
    border = (900.0, 1200.0)
    for turn in range(4):
        def placed(x, height, z):
            for _ in range(turn):
                x, z = z, -x
            return (x, height, z)
        for low, high, kind, scale in ((0, border[0], "wall_tiles", 1800.0), (*border, "border_tiles", 600.0), (border[1], WALL, "wall_tiles", 1800.0)):
            face = [placed(HALF, low, HALF), placed(-HALF, low, HALF), placed(-HALF, high, HALF), placed(HALF, high, HALF)]
            from_faces(f"room_wall_{turn}_{low}", [face], kind, scale, cut=330.0)
        walls.append([placed(HALF, 0, HALF), placed(-HALF, 0, HALF), placed(-HALF, WALL * 3, HALF), placed(HALF, WALL * 3, HALF)])


def make_tub():
    x, z = TUB["middle"]
    half_x, half_z = TUB["half"]
    height, rim, level = TUB["height"], TUB["rim"], TUB["water"]

    def ring(half_width, half_depth, corner, at, count=8):
        points = []
        for quarter, (side_x, side_z) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
            for step in range(count + 1):
                angle = math.pi / 2 * (quarter + step / count)
                points.append((
                    x + side_x * (half_width - corner) + corner * math.cos(angle),
                    at,
                    z + side_z * (half_depth - corner) + corner * math.sin(angle),
                ))
        return points

    shape = [
        ring(half_x - 90, half_z - 90, 420, 0),
        ring(half_x - 30, half_z - 30, 450, height * 0.55),
        ring(half_x - 30, half_z - 30, 450, height - 110),
        ring(half_x + 40, half_z + 40, 480, height - 90),
        ring(half_x + 50, half_z + 50, 480, height - 40),
        ring(half_x + 20, half_z + 20, 470, height),
        ring(half_x - rim + 30, half_z - rim + 30, 400, height),
        ring(half_x - rim, half_z - rim, 390, height - 30),
        ring(half_x - rim - 60, half_z - rim - 60, 370, level - 200),
    ]
    count = len(shape[0])
    points = [to_blender(point) for one in shape for point in one]
    faces = [
        (row * count + (side + 1) % count, row * count + side, (row + 1) * count + side, (row + 1) * count + (side + 1) % count)
        for row in range(len(shape) - 1)
        for side in range(count)
    ]
    mesh = bpy.data.meshes.new("tub")
    mesh.from_pydata(points, [], faces)
    mesh.uv_layers.new(name="UVMap")
    add("tub", mesh, "enamel")

    inside = (half_x - rim + 20, half_z - rim + 20)
    surface = ring(inside[0], inside[1], 380, level)
    from_faces("tub_water", [list(reversed(surface))], "water", 1500.0, cut=260.0)
    floors.append([(x - inside[0], level, z + inside[1]), (x + inside[0], level, z + inside[1]), (x + inside[0], level, z - inside[1]), (x - inside[0], level, z - inside[1])])
    # The rim is four beams, with a wall outside and a lower one inside.
    for middle, half in (
        ((x, z - half_z + rim / 2), (half_x, rim / 2)),
        ((x, z + half_z - rim / 2), (half_x, rim / 2)),
        ((x - half_x + rim / 2, z), (rim / 2, half_z - rim)),
        ((x + half_x - rim / 2, z), (rim / 2, half_z - rim)),
    ):
        solid(corners_of(middle, half), 0, height)
    # The tap at one end.
    end = x + half_x - 150
    lathe("tap_foot", [(0, 0), (150, 0), (150, 40), (95, 80), (85, 420), (0, 440)], "chrome", (end, height, z))
    pipe = [(end - 60 * step, height + 420 + 170 * math.sin(math.pi * step / 11), z) for step in range(12)]
    for step, point in enumerate(pipe):
        ball(f"tap_pipe_{step}", point, (75, 75, 75), "chrome")
    for side in (-1, 1):
        lathe(f"tap_handle_{side}", [(0, 0), (110, 0), (110, 60), (60, 90), (60, 170), (130, 190), (130, 260), (0, 280)], "chrome", (end, height, z + side * 420))


def make_duck(x, z, level, size, turn):
    cosine, sine = math.cos(math.radians(turn)), math.sin(math.radians(turn))

    def at(ahead, height, side):
        return (x + (ahead * cosine + side * sine) * size, level + height * size, z + (-ahead * sine + side * cosine) * size)

    ball("duck_body", at(0, 0.36, 0), (0.78 * size, 0.46 * size, 0.60 * size), "duck", turn)
    ball("duck_tail", at(-0.68, 0.62, 0), (0.26 * size, 0.18 * size, 0.24 * size), "duck", turn)
    ball("duck_head", at(0.42, 1.02, 0), (0.42 * size, 0.40 * size, 0.40 * size), "duck", turn)
    ball("duck_beak", at(0.86, 0.96, 0), (0.22 * size, 0.09 * size, 0.24 * size), "beak", turn)
    for side in (-1, 1):
        ball(f"duck_wing_{side}", at(-0.10, 0.46, side * 0.52), (0.40 * size, 0.24 * size, 0.14 * size), "duck", turn)
        ball(f"duck_eye_{side}", at(0.70, 1.14, side * 0.24), (0.07 * size, 0.10 * size, 0.07 * size), "black", turn)
    solid(corners_of((x, z), (0.70 * size, 0.52 * size), turn), level - 100, level + 0.78 * size)
    solid(corners_of(at(0.42, 0, 0)[::2], (0.36 * size, 0.34 * size), turn), level + 0.78 * size, level + 1.40 * size)


def make_board():
    """A wooden board with slats that leans on the rim of the bathtub, and goes a little beyond."""
    near = TUB["middle"][1] - TUB["half"][1]
    middle, half, foot, end = -1550.0, 560.0, -250.0, near + 170.0
    # The board lies on the outer edge of the rim, so that units walk over it.
    top = (TUB["height"] + 45) * (end - foot) / (near - foot)
    length, slope = math.hypot(end - foot, top), math.atan2(top, end - foot)

    def lean(thing, along, above):
        """Lays something on the board, `along` from its foot."""
        height = along * math.sin(slope) + above * math.cos(slope)
        depth = foot + along * math.cos(slope) - above * math.sin(slope)
        thing.matrix_world = Matrix.Translation(to_blender((middle, height, depth))) @ Matrix.Rotation(-slope, 4, "X")

    lean(rounded("board", (0, 0), (half, length / 2), -35, 35, 18, "wood", scale=1500.0, cuts=2), length / 2, 0)
    for step in range(1, 12):
        lean(rounded("slat", (0, 0), (half - 30, 26), -14, 14, 8, "wood", scale=900.0, cuts=1), length * step / 12, 42)
    left, right = middle - half, middle + half
    crest = 35 / math.cos(slope)
    floors.append([(left, top + crest, end), (right, top + crest, end), (right, crest, foot), (left, crest, foot)])
    under = near - 10
    height = (under - foot) * math.tan(slope)
    walls.append([(left, 0, foot), (left, height, under), (left, 0, under)])
    walls.append([(right, 0, foot), (right, 0, under), (right, height, under)])


def make_towel():
    """A towel that is dropped on the rim of the bathtub and takes its own folds."""
    # Cloth behaves as it should in metres: a thousand units are one.
    metre = 1000.0
    scene = bpy.context.scene
    near = TUB["middle"][1] - TUB["half"][1]
    rim, top = TUB["rim"], TUB["height"]
    width, columns = 1250.0, 36
    inside, outside = near + rim + 420.0, near - 1000.0
    rows = 54

    shape = bmesh.new()
    layer = shape.loops.layers.uv.new("UVMap")
    grid = [
        [
            shape.verts.new(to_blender((-700 + width * column / columns, top + 40, inside + (outside - inside) * row / rows)) / metre)
            for column in range(columns + 1)
        ]
        for row in range(rows + 1)
    ]
    for row in range(rows):
        for column in range(columns):
            face = shape.faces.new((grid[row][column], grid[row + 1][column], grid[row + 1][column + 1], grid[row][column + 1]))
            for loop, (along, across) in zip(face.loops, ((row, column), (row + 1, column), (row + 1, column + 1), (row, column + 1))):
                loop[layer].uv = (along / rows, across / columns)
    mesh = bpy.data.meshes.new("towel")
    shape.to_mesh(mesh)
    shape.free()
    towel = add("towel", mesh, "towel")

    solids = []
    middle_x, middle_z = TUB["middle"]
    half_x, half_z = TUB["half"]
    sheets = (((middle_x, TUB["water"], middle_z), (half_x, half_z)), ((middle_x, 0.0, near - 900.0), (half_x, 900.0)))
    shapes = [bpy.data.objects["tub"].data.copy()]
    for (x, height, z), (across, deep) in sheets:
        sheet = bpy.data.meshes.new("sheet")
        corners = ((x - across, height, z + deep), (x + across, height, z + deep), (x + across, height, z - deep), (x - across, height, z - deep))
        sheet.from_pydata([to_blender(corner) for corner in corners], [], [(0, 1, 2, 3)])
        shapes.append(sheet)
    for solid_mesh in shapes:
        solid_mesh.transform(Matrix.Scale(1 / metre, 4))
        thing = bpy.data.objects.new("solid", solid_mesh)
        collection("seen").objects.link(thing)
        thing.modifiers.new("Collision", "COLLISION")
        thing.collision.thickness_outer = 0.012
        thing.collision.cloth_friction = 40.0
        solids.append(thing)

    cloth = towel.modifiers.new("Cloth", "CLOTH")
    settings = cloth.settings
    settings.quality = 6
    settings.mass = 0.5
    settings.tension_stiffness = settings.compression_stiffness = 25.0
    settings.shear_stiffness = 12.0
    settings.bending_stiffness = 0.6
    settings.air_damping = 2.0
    cloth.collision_settings.collision_quality = 3
    cloth.collision_settings.distance_min = 0.010
    cloth.collision_settings.friction = 40.0
    cloth.collision_settings.use_self_collision = True
    cloth.collision_settings.self_distance_min = 0.012
    frames = 80
    cloth.point_cache.frame_end = frames
    for frame in range(1, frames + 1):
        scene.frame_set(frame)
        print("cloth", frame, flush=True)
    fallen = bpy.data.meshes.new_from_object(towel.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    towel.modifiers.clear()
    towel.data = fallen
    fallen.name = "towel"
    fallen.transform(Matrix.Scale(metre, 4))
    for thing in solids:
        bpy.data.meshes.remove(thing.data)
    scene.frame_set(1)
    # Two sides, and an edge that is seen.
    thick = towel.modifiers.new("Thickness", "SOLIDIFY")
    thick.thickness = 16.0
    thick.offset = 0.0


def make_things():
    # The mat.
    with furniture("mat", (-100, 0, -1750)):
        rounded("mat", (-100, -1750), (1900, 1150), 0, 34, 14, "mat", scale=3800.0, cuts=2)
        floors.append([(x, 34, z) for x, z in reversed(corners_of((-100, -1750), (1900, 1150)))])
    # Towels piled up as steps to the tub.
    with furniture("pile_of_towels", (1650, 0, 1500)):
        for level, (kind, depth) in enumerate((("green_towel", 780), ("pink_towel", 520), ("white_towel", 260))):
            low, high = level * 320.0, (level + 1) * 320.0
            near = TUB["middle"][1] - TUB["half"][1] - 40
            middle = (1650.0, near - depth)
            rounded(f"pile_{level}", middle, (680, depth), low, high, 120, kind, scale=1400.0)
            solid(corners_of(middle, (670, depth - 10)), low, high - 8)
    # The stool.
    with furniture("stool", (3150, 0, -900)):
        stool = (3150.0, -900.0)
        rounded("stool_seat", stool, (800, 800), 930, 1060, 50, "wood", turn=18, scale=1600.0)
        solid(corners_of(stool, (790, 790), 18), 930, 1055, has_ceiling=True)
        for x, z in corners_of(stool, (600, 600), 18):
            lathe("stool_leg", [(62, 0), (75, 500), (85, 935)], "wood", (x, 0, z), sides=12, turns=0.5)
            solid(circle((x, z), 78, 6), 0, 930)
    # The bottles.
    with furniture("shampoo", (4100, 0, 1500)):
        bottle = [(0, 0), (300, 0), (330, 40), (330, 1050), (290, 1170), (150, 1250), (150, 1300)]
        lathe("shampoo", bottle, "shampoo", (4100, 0, 1500), turns=1.0)
        lathe("shampoo_cap", [(190, 1290), (190, 1560), (160, 1590), (0, 1595)], "cap", (4100, 0, 1500))
        solid(circle((4100, 1500), 325), 0, 1290)
        solid(circle((4100, 1500), 185, 8), 1290, 1590)
    with furniture("gel", (-3500, 0, 900)):
        lying = Matrix.Rotation(math.radians(32), 4, "Z") @ Matrix.Rotation(math.radians(90), 4, "Y")
        lathe("gel", [(0, -850), (280, -850), (310, -810), (310, 480), (270, 590), (140, 660), (140, 700)], "gel", (-3500, 312, 900), matrix=lying)
        lathe("gel_cap", [(180, 690), (180, 900), (150, 930), (0, 935)], "cap", (-3500, 312, 900), matrix=lying)
        solid(corners_of((-3500, 900), (740, 240), 32), 0, 600)
    # The cup with a brush.
    with furniture("cup", (-3900, 0, -3300)):
        cup = (-3900.0, -3300.0)
        lathe("cup", [(0, 0), (330, 0), (360, 30), (420, 900), (400, 915), (380, 900), (330, 120), (0, 110)], "cup", (cup[0], 0, cup[1]))
        solid(circle(cup, 410), 0, 905)
        lean = Matrix.Rotation(math.radians(20), 4, "Y")
        lathe("brush", [(0, 100), (55, 110), (60, 700), (40, 1100), (45, 1500), (90, 1540), (90, 1980), (0, 2010)], "brush", (cup[0] - 190, 60, cup[1]), sides=12, matrix=lean)
    # The tube of paste, on its side.
    with furniture("paste", (-900, 0, -4100)):
        rounded("paste", (-900, -4100), (930, 270), 0, 330, 110, "paste", turn=-14, scale=1860.0)
        solid(corners_of((-900, -4100), (920, 250), -14), 0, 320)
    # The soap and its foam.
    with furniture("soap", (1700, 0, -3900)):
        rounded("soap", (1700, -3900), (520, 330), 0, 270, 120, "soap", turn=24)
        solid(corners_of((1700, -3900), (500, 310), 24), 0, 262)
        for _ in range(26):
            angle, away = RANDOM.random() * 2 * math.pi, 420 + RANDOM.random() * 330
            size = 45 + RANDOM.random() * 95
            ball("foam", (1700 + away * math.cos(angle) * 1.2, size * 0.45, -3900 + away * math.sin(angle)), (size, size * 0.8, size), "foam")
    # The scale.
    with furniture("scale", (-3900, 0, -900)):
        rounded("scale", (-3900, -900), (720, 720), 0, 130, 45, "scale", turn=-90, scale=1440.0)
        solid(corners_of((-3900, -900), (715, 715)), 0, 128)
    # The bucket, upside down.
    with furniture("bucket", (4000, 0, -3900)):
        lathe("bucket", [(640, 0), (640, 60), (600, 70), (470, 1000), (440, 1030), (0, 1030)], "bucket", (4000, 0, -3900))
        solid(circle((4000, -3900), 560), 0, 1026)
    # The ducks.
    with furniture("duck_in_the_water", (900, TUB["water"], 3650)):
        make_duck(900, 3650, TUB["water"] - 60, 560, 200)
    with furniture("duck_on_the_floor", (-3100, 0, -400)):
        make_duck(-3100, -400, 0, 330, 35)


def make_sky():
    points, faces, places = [], [], []
    rows, columns, radius = 14, 32, 21000.0
    for row in range(rows + 1):
        up = math.radians(-25 + 115 * row / rows)
        for column in range(columns + 1):
            turn = 2 * math.pi * column / columns
            points.append((radius * math.cos(up) * math.cos(turn), radius * math.cos(up) * math.sin(turn), radius * math.sin(up)))
            places.append((3 * column / columns, 0.5 + 0.5 * math.sin(up)))
    for row in range(rows):
        for column in range(columns):
            first = row * (columns + 1) + column
            faces.append((first, first + columns + 1, first + columns + 2, first + 1))
    mesh = bpy.data.meshes.new("sky")
    mesh.from_pydata(points, [], faces)
    layer = mesh.uv_layers.new(name="UVMap")
    for loop in mesh.loops:
        layer.data[loop.index].uv = places[loop.vertex_index]
    return add("sky", mesh, "sky")


def make_lights():
    """The light of the day that is painted on the surfaces, and the softer one the units receive."""
    world = bpy.data.worlds.new("day")
    world.use_nodes = True
    background = world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (0.80, 0.90, 1.0, 1.0)
    background.inputs["Strength"].default_value = 0.62
    bpy.context.scene.world = world
    day, tiles_shine = (1.0, 0.94, 0.84), (0.80, 0.90, 1.0)
    # The light tiles send light back on every side of the units.
    for name, role, energy, colour, turn in (
        ("day", "painted_lights", 2.6, day, (38, 20, -28)),
        ("units", "lights", 1.0, day, (38, 20, -28)),
        ("units_left", "lights", 0.55, tiles_shine, (75, 0, 120)),
        ("units_right", "lights", 0.55, tiles_shine, (75, 0, -120)),
        ("units_front", "lights", 0.55, tiles_shine, (75, 0, 0)),
    ):
        sun = bpy.data.objects.new(name, bpy.data.lights.new(name, "SUN"))
        sun.data.energy = energy
        sun.data.color = colour
        sun.data.angle = math.radians(6)
        sun.rotation_euler = tuple(math.radians(angle) for angle in turn)
        sun.location = (0, 0, 5000)
        collection(role).objects.link(sun)


def make_camera():
    """Where the picture of the place in the menus is taken from."""
    camera = bpy.data.objects.new("picture", bpy.data.cameras.new("picture"))
    camera.data.lens = 21
    camera.data.clip_end = 60000
    camera.location = to_blender((-4700, 3300, -4900))
    aim = to_blender((500, 350, 1100)) - camera.location
    camera.rotation_euler = aim.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(camera)
    bpy.context.scene.camera = camera


def forget_folders():
    """Empties the folders of the file browsers, which Blender opens in the one of its user."""
    for area in (area for screen in bpy.data.screens for area in screen.areas):
        for browser in (space for space in area.spaces if space.type == "FILE_BROWSER"):
            # The end of a longer name stays in the file behind a shorter one.
            browser.params.directory = b"/" * len(browser.params.directory)
            browser.params.directory = b"//"


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    make_materials()
    with furniture("room", (0, 0, 0)):
        make_room()
    with furniture("bathtub", (TUB["middle"][0], 0, TUB["middle"][1])):
        make_tub()
    with furniture("board", (-1550, 0, 1000)):
        make_board()
    with furniture("towel", (-100, TUB["height"], 2200)):
        make_towel()
    make_things()
    dome = make_sky()
    collection("seen").objects.unlink(dome)
    collection("sky").objects.link(dome)
    make_lights()
    make_camera()
    for area in (area for screen in bpy.data.screens for area in screen.areas if area.type == "VIEW_3D"):
        area.spaces.active.clip_end = 100000
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    forget_folders()
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(OUTPUT), compress=True)


main()
