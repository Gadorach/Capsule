"""Writes the shapes the head of G Blue is shown on: a round one for the bubbles, and its outline for its portrait.

python g_blue_head.py OUTPUT_FILE
They have no picture of their own: those of the disc go on them.
"""
import json
import math
import struct
import sys
from pathlib import Path

# The face that speaks: size of its picture, then the middle and the radius of the round part that is shown, in pixels.
SPEAKING = (128, 128)
MIDDLE = (45.5, 41.5)
RADIUS = 37.5
# Radius and number of sides of the round shape.
DISC_RADIUS = 71.0
SIDES = 64
# The figure of the scenes: size of its picture, then the outline of the head, in pixels.
FIGURE = (384, 208)
OUTLINE = [(190, 0), (281.5, 0), (281.5, 43), (273.5, 79), (190, 79)]
# Units of a pixel of the outline, and how low its bottom is.
SCALE = 1.9
BOTTOM = -85.3
# A single white pixel, until another picture comes.
PIXEL = bytes.fromhex(
    "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d4944415478da63f8ffffff"
    "7f0009fb03fdf5d8f19a0000000049454e44ae426082"
)
FLOAT, SHORT = 5126, 5123
CORNERS, TRIANGLES = 34962, 34963


def disc():
    """The middle, then the rim."""
    turns = [2 * math.pi * side / SIDES for side in range(SIDES)]
    rim = [(math.cos(turn), math.sin(turn)) for turn in turns]
    places = [(x * DISC_RADIUS, y * DISC_RADIUS) for x, y in [(0, 0)] + rim]
    pixels = [(MIDDLE[0] + x * RADIUS, MIDDLE[1] - y * RADIUS) for x, y in [(0, 0)] + rim]
    corners = [(0, side + 1, (side + 1) % SIDES + 1) for side in range(SIDES)]
    return places, share(pixels, SPEAKING), corners


def head():
    """The outline, whose middle is above the origin and whose bottom is at its height."""
    left, right = min(x for x, _ in OUTLINE), max(x for x, _ in OUTLINE)
    low = max(y for _, y in OUTLINE)
    places = [((x - (left + right) / 2) * SCALE, BOTTOM + (low - y) * SCALE) for x, y in OUTLINE]
    corners = [(0, corner + 1, corner) for corner in range(1, len(OUTLINE) - 1)]
    return places, share(OUTLINE, FIGURE), corners


def share(pixels, size):
    return [(x / size[0], y / size[1]) for x, y in pixels]


def main():
    views, accessors, nodes, meshes = [], [], [], []
    content = bytearray()

    def store(data, target=None):
        views.append({"buffer": 0, "byteOffset": len(content), "byteLength": len(data)})
        if target:
            views[-1]["target"] = target
        content.extend(data)
        content.extend(b"\0" * (-len(content) % 4))
        return len(views) - 1

    def access(rows, kind, component, target):
        width = len(rows[0])
        code = "f" if component == FLOAT else "H"
        data = b"".join(struct.pack(f"<{width}{code}", *row) for row in rows)
        count = len(rows) if component == FLOAT else len(rows) * width
        accessors.append({"bufferView": store(data, target), "componentType": component, "count": count, "type": kind})
        if kind == "VEC3":
            accessors[-1]["min"] = [min(axis) for axis in zip(*rows)]
            accessors[-1]["max"] = [max(axis) for axis in zip(*rows)]
        return len(accessors) - 1

    for name, (places, pixels, corners) in (("face", disc()), ("portrait", head())):
        attributes = {
            "POSITION": access([(x, y, 0.0) for x, y in places], "VEC3", FLOAT, CORNERS),
            "TEXCOORD_0": access(pixels, "VEC2", FLOAT, CORNERS),
        }
        indices = access(corners, "SCALAR", SHORT, TRIANGLES)
        meshes.append({"name": name, "primitives": [{"attributes": attributes, "indices": indices, "material": 0}]})
        nodes.append({"name": name, "mesh": len(meshes) - 1})
    picture = store(PIXEL)
    document = {
        "asset": {"version": "2.0"},
        "extensionsUsed": ["KHR_materials_unlit"],
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{
            "name": "picture",
            "alphaMode": "BLEND",
            "doubleSided": True,
            "extensions": {"KHR_materials_unlit": {}},
            "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0},
        }],
        "textures": [{"source": 0}],
        "images": [{"bufferView": picture, "mimeType": "image/png"}],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(content)}],
    }
    text = json.dumps(document, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    chunks = struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(content), b"BIN\0") + bytes(content)
    Path(sys.argv[1]).write_bytes(struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks)


main()
