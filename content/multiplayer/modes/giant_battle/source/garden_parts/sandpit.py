"""The sandpit: its wooden frame, its flat sand, and a bucket and a mould in its corner."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .lawn import SANDPIT
from .making import moved, thing
from .space import circle, rectangle

PINE, RED, YELLOW = (0.96, 0.78, 0.54), (0.92, 0.25, 0.20), (0.99, 0.80, 0.18)
SAND = (0.99, 0.93, 0.80)
FRAME, FRAME_TOP, LEVEL, OVER_GRASS = 420.0, 250.0, 90.0, 60.0
LEFT, RIGHT, NEAR, FAR = SANDPIT


def make_sand():
    """The sand and the boards around it."""
    left, right, near, far = LEFT + FRAME * 0.6, RIGHT - FRAME * 0.6, NEAR + FRAME * 0.6, FAR - FRAME * 0.6
    corners = [(left, LEVEL, far), (right, LEVEL, far), (right, LEVEL, near), (left, LEVEL, near)]
    with thing("sand", piece="ground"):
        draw.ground(corners, [(0, 1, 2, 3)], "sand", tint=SAND)
        stops.floor(*corners)
    with thing("sandpit_frame", piece="sandpit"):
        middle_x, middle_z = (LEFT + RIGHT) / 2, (NEAR + FAR) / 2
        # The boards go a little over the grass and into the ground, which hides the hole they stand in.
        wide, high = FRAME + OVER_GRASS, FRAME_TOP + OVER_GRASS
        level = FRAME_TOP - high / 2
        for z in (NEAR - OVER_GRASS + wide / 2, FAR + OVER_GRASS - wide / 2):
            draw.block((middle_x, level, z), (RIGHT - LEFT + 2 * OVER_GRASS, high, wide), "wood", tint=PINE, chamfer=46, cut=900, skip=("-y",))
        for x in (LEFT - OVER_GRASS + wide / 2, RIGHT + OVER_GRASS - wide / 2):
            draw.block((x, level, middle_z), (wide, high, FAR - NEAR - 2 * FRAME), "wood", tint=np.array(PINE) * 0.95, chamfer=46, cut=900, skip=("-y",))
        outside = [(LEFT, FAR), (RIGHT, FAR), (RIGHT, NEAR), (LEFT, NEAR)]
        for (x, z), (next_x, next_z) in zip(outside, outside[1:] + outside[:1]):
            # Slopes on both sides of the boards let the smallest units go over them.
            corners = []
            for away, y in ((-190, 0), (60, FRAME_TOP), (FRAME - 60, FRAME_TOP), (FRAME + 190, LEVEL - 40)):
                corners.append(tuple((at_x + away * np.sign(middle_x - at_x), y, at_z + away * np.sign(middle_z - at_z)) for at_x, at_z in ((x, z),
                    (next_x, next_z))))
            for (first, second), (third, fourth) in zip(corners, corners[1:]):
                stops.floor(first, second, fourth, third)
        for x, z, turn in ((LEFT + 520, FAR - 520, 45), (RIGHT - 520, NEAR + 520, 45)):
            with moved((x, 0, z), turn):
                draw.block((0, FRAME_TOP + 45, 0), (1500, 90, 620), "wood", tint=(0.98, 0.84, 0.62), chamfer=20, cut=600)
                stops.mound(rectangle((0, 0), (800, 360)), LEVEL, FRAME_TOP + 90, 260)


def make_tools():
    """The bucket and the mould, far from where one fights."""
    with thing("bucket", (-13650, LEVEL - 10, -7750), 20):
        profile = [(420, 0), (440, 20), (560, 860), (610, 870), (610, 930), (540, 930), (420, 60), (0, 60)]
        draw.turned_shape(profile, "gloss", sides=22, tint=[RED] * 5 + [np.array(RED) * 0.8] * 3, sharp=(2, 4, 5))
        handle = [(math.cos(angle) * 600, 890 + math.sin(angle) * 520, math.sin(angle) * 260) for angle in np.linspace(0, math.pi, 11)]
        draw.tube(handle, 30, "gloss", sides=7, tint=(0.98, 0.97, 0.94))
        draw.turned_shape([(480, 620), (300, 700), (0, 760)], "dry_sand", sides=16, tint=SAND)
        stops.solid(circle((0, 0), 540, 10), 0, 900)
    with thing("mould"):
        outline = draw.star(5, 420, 210) + [-12250, -8050]
        draw.prism(outline, LEVEL - 10, LEVEL + 210, "gloss", tint=YELLOW, bevel=0.10)
        stops.mound(circle((-12250, -8050), 400, 8), LEVEL - 20, LEVEL + 205, 240)


def make_sandpit():
    make_sand()
    make_tools()
