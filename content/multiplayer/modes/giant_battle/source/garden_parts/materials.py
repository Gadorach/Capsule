"""The materials of the garden, each one with its picture and what the export has to know of it."""
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

import bpy
import numpy as np

from . import pictures, plants, surfaces

# Side of the whole ground, whose light is a picture of its own.
GROUND_SIDE = 32000.0
JPEG_QUALITY = 92


@dataclass(frozen=True)
class Look:
    """How a material is made."""

    picture: Callable
    size: int | tuple
    # Units of the game that the picture covers.
    scale: float
    is_two_sided: bool = False
    has_holes: bool = False
    is_clear: bool = False
    # How much of the painted gleam it shows.
    shine: float = 0.0
    # Whether its light is in the picture of the light of the ground.
    is_ground: bool = False


LOOKS = {
    "grass": Look(surfaces.grass, 1024, 3200.0, is_ground=True),
    "paving": Look(surfaces.paving, 1024, 3600.0, is_ground=True),
    "path_stone": Look(surfaces.stone, 512, 1500.0, is_ground=True),
    "sand": Look(surfaces.sand, 512, 2400.0, is_ground=True),
    "soil": Look(surfaces.soil, 512, 1500.0, is_ground=True),
    "gravel": Look(surfaces.gravel, 512, 1500.0, is_ground=True),
    "stone": Look(surfaces.stone, 512, 1500.0),
    "heap": Look(surfaces.soil, 512, 1500.0),
    "dry_sand": Look(surfaces.sand, 512, 2400.0),
    "wood": Look(surfaces.wood, 1024, 2200.0),
    "planks": Look(surfaces.planks, 1024, 1800.0),
    "bark": Look(surfaces.bark, 512, 1500.0),
    "plaster": Look(pictures.flat, 16, 2600.0),
    "brick": Look(surfaces.brick, 512, 2640.0),
    "roof_tiles": Look(surfaces.roof_tiles, 512, 3000.0),
    "pool_tiles": Look(surfaces.pool_tiles, 256, 1000.0),
    "fabric": Look(pictures.flat, 16, 700.0, is_two_sided=True),
    "hedge": Look(surfaces.hedge, 512, 1900.0),
    "paint": Look(pictures.flat, 16, 1000.0),
    "gloss": Look(pictures.flat, 16, 1000.0),
    # The round parts of what is glossy.
    "shiny": Look(pictures.flat, 16, 1000.0, shine=0.85),
    "metal": Look(pictures.flat, 16, 1000.0),
    "panes": Look(surfaces.panes, 512, 1.0),
    "water": Look(surfaces.water, 1024, 3800.0, is_clear=True),
    "plants": Look(plants.plants, 1024, 1.0, is_two_sided=True, has_holes=True),
    # What is under the things that can be broken.
    "shade": Look(surfaces.shade, 64, 1.0, is_clear=True),
    "sky": Look(plants.sky, (1024, 512), 1.0),
    "horizon": Look(plants.horizon, (2048, 256), 1.0, has_holes=True),
}
# The picture of the gleam of what is shiny.
HIGHLIGHT, HIGHLIGHT_SIZE = "highlight", 256


def image(name, colours):
    """Keeps a picture in the file, in the smallest form it can have."""
    height, width, channels = colours.shape
    has_holes = channels > pictures.CHANNELS
    raw = bpy.data.images.new(name, width, height, alpha=has_holes)
    pixels = np.ones((height, width, 4), dtype=np.float32)
    pixels[..., :channels] = np.clip(colours, 0, 1)
    raw.pixels.foreach_set(pixels.ravel())
    raw.file_format = "PNG" if has_holes else "JPEG"
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / f"{name}.{'png' if has_holes else 'jpg'}"
        raw.save(filepath=str(path), quality=JPEG_QUALITY)
        bpy.data.images.remove(raw)
        kept = bpy.data.images.load(str(path))
        kept.pack()
        kept.name = name
        # The file does not tell the folders of the computer it was made on.
        kept.filepath = kept.filepath_raw = f"//{path.name}"
        for packed in kept.packed_files:
            packed.filepath = f"//{path.name}"
    return kept


def picture_of(name):
    """The picture of a function, which several materials can share."""
    look = LOOKS[name]
    key = look.picture.__name__
    found = bpy.data.images.get(key)
    if found:
        return found
    size = look.size if isinstance(look.size, tuple) else (look.size,)
    return image(key, look.picture(*size))


def made(name):
    """The material of a name, which is only made once."""
    found = bpy.data.materials.get(name)
    if found:
        return found
    look = LOOKS[name]
    found = bpy.data.materials.new(name)
    found.use_backface_culling = not look.is_two_sided
    found.use_nodes = True
    nodes, links = found.node_tree.nodes, found.node_tree.links
    shader = nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 0.95
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = picture_of(name)
    colour = texture.outputs["Color"]
    if look.is_ground:
        # The coordinates cover the whole ground once, for the picture of its light.
        coordinates, stretch = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeMapping")
        stretch.inputs["Scale"].default_value = (GROUND_SIDE / look.scale,) * 3
        links.new(coordinates.outputs["UV"], stretch.inputs["Vector"])
        links.new(stretch.outputs["Vector"], texture.inputs["Vector"])
    tint, product = nodes.new("ShaderNodeVertexColor"), nodes.new("ShaderNodeMix")
    tint.layer_name = "tint"
    product.data_type, product.blend_type = "RGBA", "MULTIPLY"
    product.inputs["Factor"].default_value = 1.0
    links.new(colour, product.inputs["A"])
    links.new(tint.outputs["Color"], product.inputs["B"])
    links.new(product.outputs["Result"], shader.inputs["Base Color"])
    if look.has_holes or look.is_clear:
        links.new(texture.outputs["Alpha"], shader.inputs["Alpha"])
    return found
