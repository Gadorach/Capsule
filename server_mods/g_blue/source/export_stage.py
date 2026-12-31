"""Exports a stage made in Blender: what is seen, its surfaces and its picture.

blender --background stage.blend --python export_stage.py -- OUTPUT_FOLDER
The collections of the file give each object its role:
seen            what is drawn, with the light painted in the colours of its corners
sky             what goes with the cameras
floor           what units stand on
walls           what stops them
ceiling         what limits how high they go
lights          what lights the units
painted_lights  what lights the surfaces
The files are named after the .blend, and the camera of the scene takes the picture of the menus.
"""
import sys
from pathlib import Path

import bpy
import numpy as np

OUTPUT = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
NAME = Path(bpy.data.filepath).stem
PICTURE = (1024, 448)
# Units of the game between two pixels of the picture, which is then as large as those of the disc.
PIXEL = 0.55
# Brightness of the picture, in stops above the one of the place.
EXPOSURE = 0.45
SAMPLES = 48
# Part of the light that reaches even the darkest corner.
LEAST_LIGHT = 0.06


def objects_of(role, kind="MESH"):
    found = bpy.data.collections.get(role)
    return [thing for thing in found.all_objects if thing.type == kind] if found else []


def select(things):
    bpy.ops.object.select_all(action="DESELECT")
    for thing in things:
        thing.hide_set(False)
        thing.select_set(True)
    bpy.context.view_layer.objects.active = things[0]


def settle(things):
    """What the modifiers make becomes the shape of each object."""
    for thing in things:
        if thing.modifiers:
            shape = thing.evaluated_get(bpy.context.evaluated_depsgraph_get())
            made = bpy.data.meshes.new_from_object(shape)
            thing.modifiers.clear()
            thing.data = made


def paint_light(things):
    """Writes in the colours of the corners how much light each place receives."""
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = SAMPLES
    scene.cycles.max_bounces = 3
    for light in objects_of("lights", "LIGHT") + objects_of("sky"):
        light.hide_render = True
    select(things)
    for thing in things:
        colours = thing.data.color_attributes
        if "light" not in colours:
            colours.new("light", "FLOAT_COLOR", "POINT")
        colours.active_color = colours["light"]
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, target="VERTEX_COLORS")
    for thing in things:
        colours = thing.data.color_attributes["light"]
        values = np.empty(len(colours.data) * 4, dtype=np.float32)
        colours.data.foreach_get("color", values)
        values = values.reshape(-1, 4)
        values[:, :3] = np.clip(LEAST_LIGHT + values[:, :3] * (1 - LEAST_LIGHT), 0, 1)
        values[:, 3] = 1.0
        colours.data.foreach_set("color", values.ravel())


def show_as_painted():
    """The light is in the colours: no other one changes the surfaces."""
    for material in bpy.data.materials:
        nodes, links = material.node_tree.nodes, material.node_tree.links
        texture = next((node for node in nodes if node.type == "TEX_IMAGE"), None)
        output = next((node for node in nodes if node.type == "OUTPUT_MATERIAL"), None)
        if texture and output:
            light = nodes.new("ShaderNodeBackground")
            links.new(texture.outputs["Color"], light.inputs["Color"])
            links.new(light.outputs["Background"], output.inputs["Surface"])


def joined(name, things):
    """A single object at the origin made of all of them."""
    for thing in things:
        place = thing.matrix_world.copy()
        thing.parent = None
        thing.matrix_world = place
        if thing.data.users > 1:
            thing.data = thing.data.copy()
    select(things)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if len(things) > 1:
        bpy.ops.object.join()
    whole = bpy.context.view_layer.objects.active
    whole.name = name
    return whole


def export(file, things):
    select(things)
    bpy.ops.export_scene.gltf(
        filepath=str(OUTPUT / file), export_format="GLB", use_selection=True, export_yup=True, export_lights=True,
        export_animations=False, export_import_convert_lighting_mode="RAW", export_image_format="AUTO",
        export_vertex_color="ACTIVE", export_all_vertex_colors=False,
    )


def take_picture():
    """The picture of the place, on a sheet."""
    scene = bpy.context.scene
    scene.render.resolution_x, scene.render.resolution_y = PICTURE
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.exposure = EXPOSURE
    file = OUTPUT / f"{NAME}_picture.png"
    # The picture does not tell the name of the computer nor its folders.
    for stamp in [name for name in dir(scene.render) if name.startswith("use_stamp_")]:
        setattr(scene.render, stamp, False)
    scene.render.filepath = str(file)
    for sky in objects_of("sky"):
        sky.hide_render = False
    bpy.ops.render.render(write_still=True)
    width, height = (length * PIXEL / 2 for length in PICTURE)
    mesh = bpy.data.meshes.new("picture")
    mesh.from_pydata([(-width, 0, -height), (width, 0, -height), (width, 0, height), (-width, 0, height)], [], [(0, 1, 2, 3)])
    layer = mesh.uv_layers.new(name="UVMap")
    for loop, place in zip(layer.data, ((0, 0), (1, 0), (1, 1), (0, 1))):
        loop.uv = place
    material = bpy.data.materials.new("picture")
    material.use_nodes = True
    texture = material.node_tree.nodes.new("ShaderNodeTexImage")
    texture.image = bpy.data.images.load(str(file))
    mesh.materials.append(material)
    sheet = bpy.data.objects.new("picture_sheet", mesh)
    scene.collection.objects.link(sheet)
    return sheet, file


def main():
    OUTPUT.mkdir(parents=True, exist_ok=True)
    sheet, picture = take_picture() if bpy.context.scene.camera else (None, None)
    seen = objects_of("seen")
    if sheet:
        sheet.hide_render = True
    settle(seen)
    paint_light(seen)
    show_as_painted()
    parts = [joined("1_stage", seen)]
    if objects_of("sky"):
        parts.append(joined("2_sky", objects_of("sky")))
    export(f"{NAME}.glb", parts + objects_of("lights", "LIGHT"))
    for role in ("floor", "walls", "ceiling"):
        surfaces = objects_of(role)
        if surfaces:
            export(f"{NAME}_{role}.glb", [joined(role, surfaces)])
    if sheet:
        export(f"{NAME}_picture.glb", [sheet])
        picture.unlink()


main()
