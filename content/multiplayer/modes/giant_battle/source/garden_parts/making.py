"""The thing that is being made: its shapes, what stops the units around it, and what hides them from a camera."""
import json
from contextlib import contextmanager
from dataclasses import dataclass, field

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from . import materials
from .space import to_blender, turned

# Ways in which the light of the day is painted on a shape.
BAKED = "baked"
GROUND = "ground"
LIKE_GROUND = "like_ground"
OWN = "own"
# Collections of the file, which give each object its role for the export.
SEEN, SKY, FLOOR, WALLS, CEILING, LIGHTS, PAINTED_LIGHTS = "seen", "sky", "floor", "walls", "ceiling", "lights", "painted_lights"


@dataclass
class Part:
    """Some faces of the same material."""

    points: np.ndarray
    faces: np.ndarray
    places: np.ndarray
    tints: np.ndarray
    lights: np.ndarray
    material: str
    is_smooth: bool


@dataclass
class Making:
    """Everything that is made for one thing, in the space of the game."""

    parts: dict = field(default_factory=dict)
    surfaces: dict = field(default_factory=lambda: {FLOOR: [], WALLS: [], CEILING: []})
    volumes: list = field(default_factory=list)


CURRENT = Making()
# Turn and place of what is being made, the last ones being those of the innermost thing.
FRAMES = [(np.eye(3), np.zeros(3))]


def to_world(points):
    """From the space of what is being made to the one of the game."""
    turn, place = FRAMES[-1]
    return np.asarray(points, dtype=float).reshape(-1, 3) @ turn.T + place


@contextmanager
def moved(place, turn=0.0, axes=None):
    """What is made inside is around another place, turned by some degrees or along some axes."""
    last_turn, last_place = FRAMES[-1]
    own = np.asarray(axes) if axes is not None else turned(turn)
    FRAMES.append((last_turn @ own, last_turn @ np.asarray(place, dtype=float) + last_place))
    yield
    FRAMES.pop()


def add(points, faces, places, material, tint=(1.0, 1.0, 1.0), smooth=False, way=BAKED, light=1.0):
    """Adds faces to the thing that is being made.

    `places` are the coordinates in the picture of the material, and `light` what a shape lights itself with.
    """
    points = to_world(points)
    count = len(points)
    # What is round and glossy has a gleam painted on it.
    material = "shiny" if material == "gloss" and smooth else material
    part = Part(
        points, np.asarray(faces, dtype=int), np.asarray(places, dtype=float).reshape(-1, 2),
        np.broadcast_to(np.asarray(tint, dtype=float), (count, 3)).copy(),
        np.broadcast_to(np.asarray(light, dtype=float), (count,)).copy(), material, smooth,
    )
    CURRENT.parts.setdefault(way, []).append(part)


def add_surface(role, points):
    """Adds a polygon that stops the units."""
    CURRENT.surfaces[role].append(to_world(points))


def add_volume(volume):
    """Adds a volume through which the cameras see the thing."""
    CURRENT.volumes.append(volume)


def collection(name):
    """A collection of the file."""
    found = bpy.data.collections.get(name)
    if found is None:
        found = bpy.data.collections.new(name)
        bpy.context.scene.collection.children.link(found)
    return found


@contextmanager
def thing(name, place=(0.0, 0.0, 0.0), turn=0.0, piece=None):
    """What is made inside goes with an empty at `place`, and so do its surfaces.

    The things of the same piece of the model are seen through together when they hide a unit.
    """
    global CURRENT
    CURRENT = Making()
    with moved(place, turn):
        yield
    made = CURRENT
    handle = bpy.data.objects.new(name, None)
    handle.empty_display_size = 300.0
    handle.location = to_blender(place)[0]
    handle["piece"] = piece or name
    if made.volumes:
        handle["volumes"] = json.dumps(made.volumes)
    collection(SEEN).objects.link(handle)
    objects = [seen(f"{name}_{way}", parts, way) for way, parts in made.parts.items()]
    objects += [hidden(f"{role}_{name}", role, polygons) for role, polygons in made.surfaces.items() if polygons]
    bpy.context.view_layer.update()
    for one in objects:
        one.parent = handle
        one.matrix_parent_inverse = handle.matrix_world.inverted()


def under_things(points, tall, aside):
    """Whether something stands on places of the ground, or hangs lower than `tall` over them, or is nearer than `aside`."""
    corners, faces = [], []
    for one in collection(SEEN).all_objects:
        if one.type != "MESH" or one["way"] in (GROUND, LIKE_GROUND):
            continue
        first = len(corners)
        corners += [one.matrix_world @ vertex.co for vertex in one.data.vertices]
        faces += [[first + index for index in polygon.vertices] for polygon in one.data.polygons]
    tree = BVHTree.FromPolygons(corners, faces)
    result = []
    for point in to_blender(points):
        start, up = Vector(point), Vector((0.0, 0.0, 1.0))
        is_over = tree.ray_cast(start, up, tall)[0] is not None or tree.ray_cast(start + up * tall, -up, tall)[0] is not None
        result.append(is_over or tree.find_nearest(start + up * aside, aside)[0] is not None)
    return np.array(result)


def seen(name, parts, way):
    """An object made of all the parts that are lit in the same way."""
    mesh = bpy.data.meshes.new(name)
    first, corners, starts, totals, smooth, chosen = 0, [], [], [], [], []
    names = list(dict.fromkeys(part.material for part in parts))
    for part in parts:
        sides = part.faces.shape[1]
        starts.append(np.arange(len(part.faces)) * sides + sum(len(one) for one in corners))
        corners.append((part.faces + first).ravel())
        totals.append(np.full(len(part.faces), sides))
        smooth.append(np.full(len(part.faces), part.is_smooth))
        chosen.append(np.full(len(part.faces), names.index(part.material)))
        first += len(part.points)
    corners, starts, totals = (np.concatenate(values).astype(np.int32) for values in (corners, starts, totals))
    mesh.vertices.add(first)
    mesh.vertices.foreach_set("co", to_blender(np.concatenate([part.points for part in parts])).astype(np.float32).ravel())
    mesh.loops.add(len(corners))
    mesh.loops.foreach_set("vertex_index", corners)
    mesh.polygons.add(len(starts))
    mesh.polygons.foreach_set("loop_start", starts)
    mesh.polygons.foreach_set("use_smooth", np.concatenate(smooth))
    mesh.polygons.foreach_set("material_index", np.concatenate(chosen).astype(np.int32))
    layer = mesh.uv_layers.new(name="UVMap")
    layer.data.foreach_set("uv", np.concatenate([part.places for part in parts])[corners].astype(np.float32).ravel())
    for name_of, values in (("tint", [part.tints for part in parts]), ("light", [np.repeat(part.lights[:, None], 3, axis=1) for part in parts])):
        colours = mesh.color_attributes.new(name_of, "FLOAT_COLOR", "POINT")
        whole = np.ones((first, 4), dtype=np.float32)
        whole[:, :3] = np.concatenate(values)
        colours.data.foreach_set("color", whole.ravel())
    mesh.update()
    mesh.validate()
    for one in names:
        mesh.materials.append(materials.made(one))
    made = bpy.data.objects.new(name, mesh)
    made["way"] = way
    collection(SEEN).objects.link(made)
    return made


def change_surfaces(role, change):
    """Gives each polygon of the surfaces of a role to `change`, which returns those that take its place."""
    for one in list(collection(role).objects):
        mesh = one.data
        # The turn from the space of the game to the one of Blender, taken backwards.
        world = np.array([one.matrix_world @ vertex.co for vertex in mesh.vertices]) @ to_blender(np.eye(3)).T
        polygons = [part for polygon in mesh.polygons for part in change(world[list(polygon.vertices)])]
        mesh.clear_geometry()
        fill(mesh, polygons)


def fill(mesh, polygons):
    """Gives polygons of the space of the game to an empty mesh."""
    faces, first = [], 0
    for polygon in polygons:
        faces.append(tuple(range(first, first + len(polygon))))
        first += len(polygon)
    mesh.from_pydata(to_blender(np.concatenate(polygons)).tolist(), [], faces)


def hidden(name, role, polygons):
    """A surface nobody sees, in the collection of its role."""
    mesh = bpy.data.meshes.new(name)
    fill(mesh, polygons)
    made = bpy.data.objects.new(name, mesh)
    made.display_type = "WIRE"
    made.hide_render = True
    collection(role).objects.link(made)
    return made
