"""Makes and exports what can be broken in the garden: a model with its pieces, how they are drawn, and a definition for each kind.

blender --background --python export_obstacles.py -- MOD_FOLDER [draft]
"""
import sys
from pathlib import Path

import bpy
from mathutils import Matrix

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

from garden_parts import daylight, painting, stage  # noqa: E402
from garden_parts.making import BAKED, LIGHTS, SEEN  # noqa: E402
from garden_parts.materials import HIGHLIGHT, HIGHLIGHT_SIZE, image  # noqa: E402
from garden_parts.obstacles import BURIED, HEALTH, RISE_TICKS, WAIT_TICKS, make_kinds  # noqa: E402
from garden_parts.painting import objects_of  # noqa: E402
from garden_parts.surfaces import highlight  # noqa: E402

ARGUMENTS = sys.argv[sys.argv.index("--") + 1:]
MOD, IS_DRAFT = Path(ARGUMENTS[0]).resolve(), "draft" in ARGUMENTS
NAME = "garden_obstacles"
SAMPLES = 32 if IS_DRAFT else 256
# How far the things are from one another when they receive the light of the day, and how high their pieces are.
STEP, UP = 3000.0, 4000.0


def make_ground(count):
    """The grass that sends light back on what stands on it."""
    half = 4000.0
    mesh = bpy.data.meshes.new("grass")
    mesh.from_pydata([(-half, -half, 0), (STEP * count + half, -half, 0), (STEP * count + half, half, 0), (-half, half, 0)], [], [(0, 1, 2, 3)])
    material = bpy.data.materials.new("grass_of_the_light")
    material.use_nodes = True
    material.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.13, 0.19, 0.06, 1.0)
    mesh.materials.append(material)
    bpy.context.scene.collection.objects.link(bpy.data.objects.new("grass", mesh))


def paint(one):
    """Writes the final colour of each corner of an object."""
    attributes = one.data.color_attributes
    tint, light = painting.read(attributes["tint"].data)[:, :3], painting.read(attributes["light"].data)[:, :3]
    colour = painting.vivid(tint) * painting.shown(light) if one["way"] == BAKED else tint * light
    painting.write_colour(one, colour)


def write_kind(file, kind, first):
    """The definition of a kind, whose pieces start at the number `first`: itself, its shade, then what it breaks into."""
    lines = [f'scene = {{ file = "{NAME}.glb" }}', f"piece = {first}", f"base = {first + 1}", f"health = {HEALTH}"]
    lines += stage.rows("volumes", kind.volumes)
    if kind.platforms:
        lines += stage.rows("platforms", [kind.volumes[index] for index in kind.platforms])
    lines += stage.rows("debris", [{"piece": first + 2 + number, "offset": [float(at) for at in place]} for number, (place, _) in enumerate(kind.pieces)])
    lines += ["", "[returns]", f"wait_ticks = {WAIT_TICKS}", f"depth = {kind.height + BURIED}", f"rise_ticks = {RISE_TICKS}"]
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    kinds, names = make_kinds(STEP, UP)
    make_ground(len(names))
    daylight.make_lights()
    painting.prepare()
    for light in objects_of(LIGHTS, "LIGHT"):
        light.hide_render = True
    seen = objects_of(SEEN)
    painting.paint_corners([one for one in seen if one["way"] == BAKED], SAMPLES)
    image(HIGHLIGHT, highlight(HIGHLIGHT_SIZE))
    for one in seen:
        paint(one)
    painting.show_as_painted()
    things = [(one.name, one.matrix_world.translation.copy(), list(one.children)) for one in map(bpy.data.objects.get, names)]
    parts = []
    for number, (name, place, objects) in enumerate(things):
        part = painting.joined(f"{number:02}_{name}", objects)
        # Each piece is around its own origin in the file.
        part.data.transform(Matrix.Translation(-place))
        parts.append(part)
    file = MOD / "assets" / f"{NAME}.glb"
    painting.export(file, parts, is_seen=True)
    stage.write_edit(MOD / "assets" / "model_edits" / f"{NAME}.glb.toml", painting.document_of(file), None, HIGHLIGHT)
    for name, kind in kinds.items():
        write_kind(MOD / "content" / "obstacles" / f"{name}.toml", kind, names.index(name))
    triangles = {part.name: sum(len(polygon.vertices) - 2 for polygon in part.data.polygons) for part in parts}
    print("triangles", {name[3:]: count for name, count in triangles.items() if name[3:] in kinds}, "in all", sum(triangles.values()), "in", len(parts),
        "pieces")


main()
