"""How the light of the day becomes colours: it is received by the corners of the shapes, then painted in a few tones."""
import json
import struct

import bpy
import numpy as np

from .materials import HIGHLIGHT, LOOKS
from .pictures import softened

# Light that a flat place receives in the sun, which is shown as it is.
FULL_LIGHT = 1.12
# What is left of a colour in the shade, and the shares of the full light between which the shade ends.
SHADE, SHADE_ENDS = np.array([0.62, 0.66, 0.83], dtype=np.float32), (0.34, 0.82)
# How much of each channel is seen as light.
SEEN_LIGHT = np.array([0.30, 0.59, 0.11], dtype=np.float32)
# How much more vivid than the ones that are given the colours are shown.
VIVID = 1.22
# How far from a corner its light is received, towards the middle of its faces and above them.
MOST_SHARE, MOST_MOVE, LIFT = 0.28, 110.0, 6.0
# Opacity under which nothing is shown of the materials that have holes.
HOLES = {"plants": 0.42, "horizon": 0.5}


def prepare():
    """Lets the light be received by what is made."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.max_bounces, scene.cycles.diffuse_bounces, scene.cycles.transparent_max_bounces = 3, 2, 10


def objects_of(role, kind="MESH"):
    found = bpy.data.collections.get(role)
    return [one for one in found.all_objects if one.type == kind] if found else []


def select(objects):
    bpy.ops.object.select_all(action="DESELECT")
    for one in objects:
        one.hide_set(False)
        one.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]


def shown(light, shade=SHADE, ends=SHADE_ENDS):
    """The part of a colour that a screen shows under some light, `ends` being the shares of it between which the shade ends."""
    low, high = ends
    share = softened((np.asarray(light, dtype=np.float32) @ SEEN_LIGHT / FULL_LIGHT - low) / (high - low))[..., None]
    return (shade + (1 - shade) * share).astype(np.float32)


def vivid(colour):
    """The same colour further from grey."""
    grey = (colour @ SEEN_LIGHT)[:, None]
    return np.clip(grey + (colour - grey) * VIVID, 0, 1)


def kept(shown_colour):
    """The number a file keeps for a colour of a corner."""
    value = np.clip(shown_colour, 0, 1)
    return np.where(value <= 0.04045, value / 12.92, ((value + 0.055) / 1.055) ** 2.4)


def read(layer, name="color", width=4):
    values = np.empty(len(layer) * width, dtype=np.float32)
    layer.foreach_get(name, values)
    return values.reshape(-1, width)


def receiver(one):
    """A copy that receives the light a little away from the corners, which are often inside another shape."""
    copied = bpy.data.objects.new("receiver", one.data.copy())
    copied.matrix_world = one.matrix_world
    copied.hide_render = False
    bpy.context.scene.collection.objects.link(copied)
    mesh = copied.data
    points = read(mesh.vertices, "co", 3)
    corners, totals = (np.empty(size, dtype=np.int32) for size in (len(mesh.loops), len(mesh.polygons)))
    mesh.loops.foreach_get("vertex_index", corners)
    mesh.polygons.foreach_get("loop_total", totals)
    faces = np.repeat(np.arange(len(totals)), totals)
    centres, count = np.zeros((len(totals), 3)), np.zeros(len(points))
    np.add.at(centres, faces, points[corners])
    centres /= totals[:, None]
    middles = np.zeros_like(points)
    np.add.at(middles, corners, centres[faces])
    np.add.at(count, corners, 1)
    normals = read(mesh.vertices, "normal", 3)
    moves = middles / np.maximum(count, 1)[:, None] - points
    # Round shapes would receive it inside themselves otherwise.
    moves -= normals * np.sum(moves * normals, axis=1, keepdims=True)
    lengths = np.linalg.norm(moves, axis=1, keepdims=True)
    points = points + moves * np.minimum(MOST_SHARE, MOST_MOVE / np.maximum(lengths, 1e-6)) + normals * LIFT
    mesh.vertices.foreach_set("co", points.astype(np.float32).ravel())
    mesh.update()
    copied.visible_diffuse = copied.visible_glossy = copied.visible_transmission = copied.visible_shadow = False
    return copied


def paint_corners(objects, samples):
    """Writes in the colours of the corners how much light each place receives."""
    bpy.context.scene.cycles.samples = samples
    receivers = [receiver(one) for one in objects]
    select(receivers)
    for one in receivers:
        one.data.color_attributes.active_color = one.data.color_attributes["light"]
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, target="VERTEX_COLORS")
    for one, received in zip(objects, receivers):
        light = without_seams(one.data, read(received.data.color_attributes["light"].data))
        one.data.color_attributes["light"].data.foreach_set("color", light.ravel())
        bpy.data.objects.remove(received)


def without_seams(mesh, light):
    """The same light where the corners of round shapes meet, such as on the line that closes a ball."""
    smooth, totals, corners = np.empty(len(mesh.polygons), dtype=bool), np.empty(len(mesh.polygons), dtype=np.int32), np.empty(len(mesh.loops), dtype=np.int32)
    mesh.polygons.foreach_get("use_smooth", smooth)
    mesh.polygons.foreach_get("loop_total", totals)
    mesh.loops.foreach_get("vertex_index", corners)
    chosen = np.unique(corners[np.repeat(smooth, totals)])
    if not len(chosen):
        return light
    _, group = np.unique(np.round(read(mesh.vertices, "co", 3)[chosen]).astype(np.int64), axis=0, return_inverse=True)
    group, normals = group.ravel(), read(mesh.vertices, "normal", 3)[chosen]
    middle = np.zeros((group.max() + 1, 3))
    np.add.at(middle, group, normals)
    middle /= np.maximum(np.linalg.norm(middle, axis=1, keepdims=True), 1e-6)
    alike = np.sum(normals * middle[group], axis=1) > 0.6
    chosen, group = chosen[alike], group[alike]
    total, count = np.zeros((len(middle), 4)), np.zeros(len(middle))
    np.add.at(total, group, light[chosen])
    np.add.at(count, group, 1)
    light[chosen] = (total / np.maximum(count, 1)[:, None])[group]
    return light


def show_as_painted(ground_light=None):
    """The materials as the file keeps them: their picture, and the one that joins it where the light is not seen."""
    for material in bpy.data.materials:
        if material.name not in LOOKS:
            continue
        look, tree = LOOKS[material.name], material.node_tree
        nodes, links = tree.nodes, tree.links
        texture = next(node for node in nodes if node.type == "TEX_IMAGE")
        for node in [node for node in nodes if node.type in ("MIX", "VERTEX_COLOR", "MAPPING", "TEX_COORD")]:
            nodes.remove(node)
        shader = next(node for node in nodes if node.type == "BSDF_PRINCIPLED")
        links.new(texture.outputs["Color"], shader.inputs["Base Color"])
        if look.has_holes:
            # The exporter recognises a limit of opacity by this comparison.
            limit = nodes.new("ShaderNodeMath")
            limit.operation = "GREATER_THAN"
            limit.inputs[1].default_value = HOLES[material.name]
            links.new(texture.outputs["Alpha"], limit.inputs[0])
            links.new(limit.outputs[0], shader.inputs["Alpha"])
        other = ground_light if look.is_ground else bpy.data.images[HIGHLIGHT] if look.shine else None
        if other:
            extra = nodes.new("ShaderNodeTexImage")
            extra.image = other
            links.new(extra.outputs["Color"], shader.inputs["Emission Color"])
            shader.inputs["Emission Strength"].default_value = 1.0


def joined(name, objects):
    """A single object at the origin made of all of them."""
    for one in objects:
        place = one.matrix_world.copy()
        one.parent = None
        one.matrix_world = place
    select(objects)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if len(objects) > 1:
        bpy.ops.object.join()
    whole = bpy.context.view_layer.objects.active
    whole.name = whole.data.name = name
    colours = whole.data.color_attributes
    if colours:
        colours.active_color = colours["colour"]
        colours.render_color_index = colours.active_color_index
    return whole


def export(path, objects, is_seen=False):
    """Writes a model, without the ways its faces look: no light needs them, and the game finds them again for the gleams."""
    select(objects)
    bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", use_selection=True, export_yup=True, export_lights=is_seen,
        export_animations=False, export_import_convert_lighting_mode="RAW", export_image_format="AUTO", export_normals=False,
        export_materials="EXPORT" if is_seen else "NONE", export_texcoords=is_seen,
        export_vertex_color="ACTIVE" if is_seen else "NONE", export_all_vertex_colors=False,
    )


def write_colour(one, colour):
    """Gives the corners of an object their final colours, and nothing else."""
    attributes = one.data.color_attributes
    for name in [attribute.name for attribute in attributes]:
        attributes.remove(attributes[name])
    final = np.ones((len(colour), 4), dtype=np.float32)
    final[:, :3] = kept(colour)
    painted = attributes.new("colour", "FLOAT_COLOR", "POINT")
    painted.data.foreach_set("color", final.ravel())
    attributes.active_color = painted


def document_of(file):
    """What a .glb says of its materials and pictures."""
    content = file.read_bytes()
    length = struct.unpack_from("<I", content, 12)[0]
    return json.loads(content[20:20 + length])
