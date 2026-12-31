"""The flower beds along two hedges, with the toadstools of one of them."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .lawn import BORDER, FLOWERS, kerb
from .making import moved, thing
from .pictures import RANDOM
from .space import circle, rolled, turned

LEVEL = 110.0
STONE = (0.90, 0.88, 0.84)
# Plant, how far from the border, width, height, distance between two of them and tints.
BANDS = (
    ("fern", 2150, 1150, 1250, 760, ((1.0, 1.0, 1.0),)),
    ("lavender", 1650, 780, 1050, 480, ((1.0, 1.0, 1.0), (0.96, 0.86, 1.0))),
    ("tulip", 1050, 640, 900, 330, ((1.0, 1.0, 1.0), (1.0, 0.86, 0.90))),
    ("poppy", 560, 560, 720, 420, ((1.0, 1.0, 1.0), (1.0, 0.92, 0.80))),
)
CLOVER_STEP = 330.0
# Middle, height and radius of each toadstool, and how far it leans.
TOADSTOOLS = ((-13500, 5450, 1250, 760, 3), (-13150, 6250, 820, 520, -6), (-14150, 6050, 640, 400, 5))


def make_bed(name, place, turn, half, deep, seen):
    """The earth, its border of stones, over which units walk, and its flowers.

    It is `half` on each side of `place`, and goes from there along Z before it is turned, `seen` being what the hedge leaves of it.
    """
    # The earth starts under the stones, where they are higher than it.
    first = 300.0
    corners = [(-half + first, LEVEL, deep), (half - first, LEVEL, deep), (half - first, LEVEL, first), (-half + first, LEVEL, first)]
    with thing(f"{name}_earth", (place[0], 0, place[1]), turn, piece="ground"):
        draw.ground(corners, [(0, 1, 2, 3)], "soil", tint=(1.0, 0.92, 0.84))
        profile = ((0.0, 0.0), (250.0, 190.0), (420.0, 190.0), (530.0, LEVEL - 6))
        # Its floor starts where their slope ends, which would not be walked on otherwise.
        inset = 480.0
        stops.floor((-half + inset, LEVEL, deep), (half - inset, LEVEL, deep), (half - inset, LEVEL, inset), (-half + inset, LEVEL, inset))
        kerb([(half, deep), (half, 0), (-half, 0), (-half, deep)], profile, length=700, tint=STONE)
    with thing(name, (place[0], LEVEL - 10, place[1]), turn, piece="flowers"):
        for plant, away, wide, tall, step, tints in BANDS:
            if away > seen:
                continue
            count = round(2 * (half - 700) / step) + 1
            along = np.linspace(700 - half, half - 700, count) + RANDOM.normal(0, 70, count)
            places = np.stack([along, np.zeros(count), away + RANDOM.normal(0, 90, count)], axis=1)
            places = places[is_free(places, place, turn)]
            sizes = 0.85 + 0.3 * RANDOM.random(len(places))
            colours = np.array(tints)[((places[:, 0] + half) / 1500).astype(int) % len(tints)]
            draw.cards(places, wide * sizes, tall * sizes, plant, leans=0.12 * RANDOM.random(len(places)), tints=colours,
                crossed=3 if plant == "lavender" else 2)
        count = round(2 * half / CLOVER_STEP)
        places = np.stack([(half - 500) * (2 * RANDOM.random(count) - 1), np.zeros(count), 520 + (seen - 620) * RANDOM.random(count)], axis=1)
        draw.cards(places, 330, 330, "clover")


def is_free(places, middle, turn):
    """Whether places of a bed are away from the toadstools."""
    x, _, z = (places @ turned(turn).T + [middle[0], 0, middle[1]]).T
    return np.min([np.hypot(x - at_x, z - at_z) - radius for at_x, at_z, _, radius, _ in TOADSTOOLS], axis=0) > 0


def toadstool(x, z, tall, radius, lean=0.0):
    """A toadstool whose cap is a small round floor."""
    with moved((x, LEVEL - 20, z), axes=rolled(lean)):
        draw.turned_shape([(radius * 0.36, 0), (radius * 0.26, tall * 0.25), (radius * 0.20, tall * 0.62), (radius * 0.24, tall * 0.86)], "paint", sides=14,
            tint=(0.98, 0.95, 0.88))
        draw.turned_shape([(radius * 0.22, tall * 0.64), (radius * 0.40, tall * 0.57), (radius * 0.38, tall * 0.60), (radius * 0.20, tall * 0.70)], "paint",
            sides=14, tint=(0.94, 0.90, 0.82))
        draw.turned_shape([(radius * 0.2, tall * 0.84), (radius * 0.94, tall * 0.76), (radius, tall * 0.78)], "paint", sides=20, tint=(0.94, 0.88, 0.76))
        cap = [(math.cos(angle) * radius, tall * 0.78 + math.sin(angle) * radius * 0.52) for angle in np.linspace(0, math.pi / 2, 9)]
        draw.turned_shape(cap, "gloss", sides=20, tint=(0.90, 0.18, 0.14))
        for number in range(13):
            angle, up = number * 2.4, 0.25 + 1.2 * ((number * 0.37) % 1)
            way = np.array([math.sin(angle) * math.cos(up), math.sin(up), math.cos(angle) * math.cos(up)])
            place = way * [radius, radius * 0.52, radius] + [0, tall * 0.78, 0]
            out = way / np.array([radius, radius * 0.52, radius])
            draw.ball(place, (radius * 0.12, radius * 0.035, radius * 0.12), "paint", tint=(0.99, 0.97, 0.92), axes=upright(out), sides=9, rings=5)
        stops.solid(circle((0, 0), radius * 0.28, 6), 0, tall * 0.78, has_floor=False)
        ring, top = circle((0, 0), radius * 0.96, 10), tall * 0.78 + radius * 0.52
        inner = circle((0, 0), radius * 0.55, 10)
        middle = tall * 0.78 + radius * 0.52 * math.sqrt(1 - 0.55 ** 2)
        stops.floor(*[(at_x, middle, at_z) for at_x, at_z in inner])
        for index in range(10):
            after = (index + 1) % 10
            stops.floor((ring[index][0], tall * 0.78, ring[index][1]), (ring[after][0], tall * 0.78, ring[after][1]),
                (inner[after][0], middle, inner[after][1]), (inner[index][0], middle, inner[index][1]))
        stops.ceiling(*[(at_x, tall * 0.74, at_z) for at_x, at_z in ring])
        stops.column_volume((0, 0), radius * 0.9, tall * 0.74, top)


def upright(way):
    """Axes whose second one goes along a direction."""
    way = np.asarray(way, dtype=float) / np.linalg.norm(way)
    side = np.cross(way, (0.2, 0.1, 1.0))
    side /= np.linalg.norm(side)
    return np.stack([side, way, np.cross(side, way)], axis=1)


def make_toadstools():
    with thing("toadstools"):
        for toadstool_of in TOADSTOOLS:
            toadstool(*toadstool_of)


def make_flowers():
    left, right, near, far = FLOWERS
    make_bed("flower_bed", (right, (near + far) / 2), -90, (far - near) / 2, right - left, 2350)
    left, right, near, far = BORDER
    make_bed("flower_border", ((left + right) / 2, near), 0, (right - left) / 2, far - near, 1100)
    make_toadstools()
