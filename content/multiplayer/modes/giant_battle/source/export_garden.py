"""Exports the garden: what is seen, its surfaces, how its materials are drawn, and the stage.

blender --background garden.blend --python export_garden.py -- MOD_FOLDER [draft]
The light of the day is painted once and for all: in a picture for the ground, in the colours of the corners for the rest.
"""
import json
import sys
from pathlib import Path

import bpy
import numpy as np

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

from garden_parts import lawn, painting, stage  # noqa: E402
from garden_parts.making import BAKED, CEILING, FLOOR, GROUND, LIGHTS, OWN, SEEN, SKY, WALLS  # noqa: E402
from garden_parts.materials import GROUND_SIDE, HIGHLIGHT, HIGHLIGHT_SIZE, LOOKS, image  # noqa: E402
from garden_parts.painting import document_of, export, joined, objects_of, paint_corners, read, select, show_as_painted, shown, vivid, write_colour  # noqa: E402
from garden_parts.surfaces import highlight  # noqa: E402

ARGUMENTS = sys.argv[sys.argv.index("--") + 1:]
MOD, IS_DRAFT = Path(ARGUMENTS[0]).resolve(), "draft" in ARGUMENTS
ASSETS = MOD / "assets"
NAME = "garden"
SAMPLES, GROUND_SAMPLES = (32, 24) if IS_DRAFT else (256, 128)
GROUND_PIXELS = 1024 if IS_DRAFT else 2048
# Points of the sheet that receives the light of the ground, along a side.
SHEET_POINTS = 1201
# How far the light of the ground is spread, in units, for the shadows to have no grain.
SHADOW_SOFTNESS = 55.0
# What the shade leaves of the colours of the ground, and the shares of the full light between which it ends.
GROUND_SHADE, GROUND_SHADE_ENDS = np.array([0.64, 0.67, 0.70], dtype=np.float32), (0.48, 0.86)
GROUND_LIGHT = "ground_light"
# The pieces that leave the garden in the sun: what is beyond the fence, and the stones and the grass, which are lit like the ground.
UNSHADED = ("neighbours", "path", "tufts")


def painted_ground(light):
    """The part of the colours of the ground that is seen, whose shade keeps the hue of the grass."""
    return shown(light, GROUND_SHADE, GROUND_SHADE_ENDS)


def prepare_light():
    """What lights the garden is what is painted, not what lights the units."""
    painting.prepare()
    for one in objects_of(LIGHTS, "LIGHT") + objects_of(SKY):
        one.hide_render = True
    for one in objects_of(SEEN):
        # The light goes through water too.
        one.hide_render = one.parent["piece"] in UNSHADED or any(LOOKS[material.name].is_clear for material in one.data.materials)


def heights_of_ground(objects):
    """The highest place of the ground at the points of a grid that covers the garden, from its first row to the last one."""
    count = SHEET_POINTS
    heights = np.full((count, count), -1e9, dtype=np.float32)
    for one in objects:
        mesh = one.data
        mesh.calc_loop_triangles()
        points = read(mesh.vertices, "co", 3)
        for corners in read_triangles(mesh):
            triangle = points[corners]
            place = np.stack([triangle[:, 0], -triangle[:, 1]], axis=1) / GROUND_SIDE * (count - 1) + (count - 1) / 2
            low = np.maximum(np.ceil(place.min(axis=0) - 1e-4).astype(int), 0)
            high = np.minimum(np.floor(place.max(axis=0) + 1e-4).astype(int), count - 1)
            if (high < low).any():
                continue
            rows, columns = np.mgrid[low[1]:high[1] + 1, low[0]:high[0] + 1]
            first, second, third = place
            across, along = second - first, third - first
            area = across[0] * along[1] - across[1] * along[0]
            if abs(area) < 1e-9:
                continue
            aside, below = columns - first[0], rows - first[1]
            share, other = (aside * along[1] - below * along[0]) / area, (across[0] * below - across[1] * aside) / area
            inside = (share > -1e-3) & (other > -1e-3) & (share + other < 1.001)
            height = triangle[0, 2] + share * (triangle[1, 2] - triangle[0, 2]) + other * (triangle[2, 2] - triangle[0, 2])
            part = heights[low[1]:high[1] + 1, low[0]:high[0] + 1]
            part[inside] = np.maximum(part[inside], height[inside])
    return np.where(heights < -1e8, 0.0, heights)


def read_triangles(mesh):
    values = np.empty(len(mesh.loop_triangles) * 3, dtype=np.int32)
    mesh.loop_triangles.foreach_get("vertices", values)
    return values.reshape(-1, 3)


def paint_ground(objects):
    """The light of the whole ground, received by a single sheet that follows its highest places."""
    heights, count = heights_of_ground(objects), SHEET_POINTS
    row, column = np.mgrid[0:count, 0:count].astype(np.float32)
    x, z = (column / (count - 1) - 0.5) * GROUND_SIDE, (row / (count - 1) - 0.5) * GROUND_SIDE
    points = np.stack([x, -z, heights + 1.0], axis=-1).reshape(-1, 3).astype(np.float32)
    first = (row[:-1, :-1] * count + column[:-1, :-1]).astype(np.int32).ravel()
    faces = np.stack([first, first + count, first + count + 1, first + 1], axis=1)
    mesh = bpy.data.meshes.new("sheet")
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co", points.ravel())
    mesh.loops.add(faces.size)
    mesh.loops.foreach_set("vertex_index", faces.ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(len(faces), dtype=np.int32) * 4)
    mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), dtype=bool))
    places = np.stack([column / (count - 1), 1 - row / (count - 1)], axis=-1).reshape(-1, 2)
    mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", places[faces.ravel()].ravel())
    mesh.update()
    material = bpy.data.materials.new("sheet")
    material.use_nodes = True
    nodes = material.node_tree.nodes
    nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.13, 0.19, 0.06, 1.0)
    target = nodes.new("ShaderNodeTexImage")
    target.image = bpy.data.images.new("received", GROUND_PIXELS, GROUND_PIXELS, float_buffer=True)
    nodes.active = target
    mesh.materials.append(material)
    sheet = bpy.data.objects.new("sheet", mesh)
    bpy.context.scene.collection.objects.link(sheet)
    was_hidden = {one: one.hide_render for one in objects}
    for one in objects:
        one.hide_render = True
    bpy.context.scene.cycles.samples = GROUND_SAMPLES
    bpy.context.scene.render.bake.margin = 0
    select([sheet])
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, target="IMAGE_TEXTURES")
    light = pixels_of(target.image)
    bpy.data.objects.remove(sheet)
    for one, hidden in was_hidden.items():
        one.hide_render = hidden
    return calmed(light, SHADOW_SOFTNESS / GROUND_SIDE * GROUND_PIXELS)


def pixels_of(picture):
    width, height = picture.size
    values = np.empty(width * height * 4, dtype=np.float32)
    picture.pixels.foreach_get(values)
    return values.reshape(height, width, 4)[..., :3]


def calmed(picture, reach):
    """The same light without the noise of the rays, each pixel being mixed with those that are nearer than about `reach` pixels."""
    steps = np.arange(-int(3 * reach), int(3 * reach) + 1)
    weights = np.exp(-(steps / reach) ** 2 / 2)
    for axis in (0, 1):
        places = np.arange(picture.shape[axis])
        picture = sum(np.take(picture, np.clip(places + step, 0, len(places) - 1), axis=axis) * weight for step, weight in zip(steps, weights / weights.sum()))
    return picture.astype(np.float32)


def sampled(picture, places):
    """The colours of a picture at places, whose second coordinate goes up."""
    size = len(picture)
    column, row = (np.clip(places * size - 0.5, 0, size - 1.001)).T
    left, low = column.astype(int), row.astype(int)
    across, up = (column - left)[:, None], (row - low)[:, None]
    lower = picture[low, left] * (1 - across) + picture[low, left + 1] * across
    upper = picture[low + 1, left] * (1 - across) + picture[low + 1, left + 1] * across
    return lower * (1 - up) + upper * up


def finish_colours(one, ground, tint_of_grass):
    """The colour of each corner: its own one under the light it receives."""
    attributes, way = one.data.color_attributes, one["way"]
    tint, light = read(attributes["tint"].data)[:, :3], read(attributes["light"].data)[:, :3]
    if way == GROUND:
        colour = tint
    elif way == OWN:
        colour = tint * light
    elif way == BAKED:
        colour = vivid(tint) * shown(light)
    else:
        points = read(one.data.vertices, "co", 3)
        places = np.stack([points[:, 0], points[:, 1]], axis=1) / GROUND_SIDE + 0.5
        colour = tint * light * painted_ground(sampled(ground, places)) * sampled(tint_of_grass, places)
    write_colour(one, colour)


def tint_of_plants(ground_tint):
    """How the grass that stands follows the colours of the lawn."""
    size = len(ground_tint)
    average = np.array(lawn.GREENS[:2], dtype=np.float32).mean(axis=0)
    row, column = np.mgrid[0:size, 0:size] + 0.5
    x, z = (column / size - 0.5) * GROUND_SIDE, (0.5 - row / size) * GROUND_SIDE
    grass = (lawn.is_grass(x, z) & ~lawn.is_on_path(x, z))[..., None]
    return np.where(grass, np.clip((ground_tint / average) ** 0.6, 0.6, 1.15), 1.0).astype(np.float32)


def pieces_of(objects):
    """The objects of each piece of the model, and the volumes through which it is seen, the ground first."""
    pieces, volumes = {}, {}
    for one in objects:
        handle = one.parent
        pieces.setdefault(handle["piece"], []).append(one)
    for handle in objects_of(SEEN, "EMPTY"):
        if "volumes" in handle:
            volumes.setdefault(handle["piece"], []).extend(json.loads(handle["volumes"]))
    order = sorted(pieces, key=lambda name: (name != "ground", name))
    return {name: pieces[name] for name in order}, volumes


def main():
    seen = objects_of(SEEN)
    pieces, volumes = pieces_of(seen)
    prepare_light()
    grounds = [one for one in seen if one["way"] == GROUND]
    received = paint_ground(grounds)
    print("light of the ground", np.percentile(received, (5, 50, 95)), flush=True)
    paint_corners([one for one in seen if one["way"] == BAKED], SAMPLES)
    tint = lawn.tint_of_ground(GROUND_PIXELS).astype(np.float32)
    ground_light = image(GROUND_LIGHT, painted_ground(received) * tint)
    image(HIGHLIGHT, highlight(HIGHLIGHT_SIZE))
    plants_tint = tint_of_plants(tint)
    for one in seen + objects_of(SKY):
        finish_colours(one, received, plants_tint)
    show_as_painted(ground_light)
    names = list(pieces)
    parts = [joined(f"{number:02}_{name}", pieces[name]) for number, name in enumerate(names)]
    parts.append(joined("99_sky", objects_of(SKY)))
    for role in (FLOOR, WALLS, CEILING):
        export(ASSETS / f"{NAME}_{role}.glb", [joined(role, objects_of(role))])
    export(ASSETS / f"{NAME}.glb", parts + objects_of(LIGHTS, "LIGHT"), is_seen=True)
    stage.write_edit(ASSETS / "model_edits" / f"{NAME}.glb.toml", document_of(ASSETS / f"{NAME}.glb"), GROUND_LIGHT, HIGHLIGHT)
    stage.write_stage(MOD / "content" / "stages" / "giant_garden.toml", names, volumes)
    triangles = {part.name: sum(len(polygon.vertices) - 2 for polygon in part.data.polygons) for part in parts}
    print("triangles", sum(triangles.values()), triangles)


main()
