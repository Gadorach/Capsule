"""The back of the house, which closes the garden on its first side."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .greenery import tone_of
from .lawn import HALF, KENNEL
from .making import OWN, thing
from .pictures import RANDOM
from .space import rectangle
from .terrace import BLACK, STEEL, TOP, WALL

EAVE = 8700.0
PLINTH = 700.0
# Height of the shade of the eave on the wall.
SHADED = 7900.0
PLASTER, PLASTER_SHADE = (1.0, 0.95, 0.82), (0.80, 0.77, 0.80)
WHITE, SHUTTER, STONE, ROOF = (0.98, 0.98, 0.96), (0.36, 0.58, 0.68), (0.88, 0.84, 0.78), (0.86, 0.50, 0.37)
# Middle, half width, bottom and top of the openings, and whether each one is a door.
OPENINGS = ((-9400.0, 2100.0, 2950.0, 6700.0, False), (-1300.0, 2300.0, 240.0, 6700.0, True), (7000.0, 1500.0, 2950.0, 6700.0, False),
    (12600.0, 1500.0, 2950.0, 6700.0, False))
DEPTH = 210.0


def make_wall():
    """The plaster around the openings, above a plinth of bricks."""
    with thing("house"):
        edges = [-HALF - 700]
        for middle, half, _, _, _ in OPENINGS:
            edges += [middle - half, middle + half]
        edges.append(HALF + 700)
        for index, (left, right) in enumerate(zip(edges, edges[1:])):
            spans = [(PLINTH, EAVE + 300)]
            if index % 2:
                _, _, low, high, is_door = OPENINGS[index // 2]
                spans = [(high, EAVE + 300)] if is_door else [(PLINTH, low), (high, EAVE + 300)]
            for low, high in spans:
                for bottom, top, tint in ((low, min(high, SHADED), PLASTER), (max(low, SHADED), high, PLASTER_SHADE)):
                    if top > bottom:
                        draw.patch((left, bottom, WALL), (right - left, 0, 0), (0, top - bottom, 0), "plaster", tint=tint, way=OWN)
            if not (index % 2 and OPENINGS[index // 2][4]):
                draw.patch((left, 0, WALL + 60), (right - left, 0, 0), (0, PLINTH, 0), "brick", cut=900, shift=(left / 2640, 0))
                draw.patch((left, PLINTH, WALL + 60), (right - left, 0, 0), (0, 0, -60), "stone", tint=STONE)
        for opening in OPENINGS:
            make_opening(*opening)
        make_eave()
        stops.wall((-HALF, -300, WALL + 60), (HALF, -300, WALL + 60), (HALF, stops.ENDLESS, WALL + 60), (-HALF, stops.ENDLESS, WALL + 60))


def make_opening(middle, half, low, high, is_door):
    """A window with its shutters and its sill, or the glass doors of the terrace."""
    back = WALL - DEPTH
    left, right = middle - half, middle + half
    reveal = {"tint": (0.97, 0.94, 0.86)}
    draw.patch((left, low, WALL), (0, 0, -DEPTH), (0, high - low, 0), "plaster", **reveal)
    draw.patch((right, low, back), (0, 0, DEPTH), (0, high - low, 0), "plaster", **reveal)
    draw.patch((left, high, back), (0, 0, DEPTH), (right - left, 0, 0), "plaster", **reveal)
    leaves = 4 if is_door else 2
    wide = (right - left) / leaves
    for leaf in range(leaves):
        start = left + leaf * wide
        frame = 105
        for x in (start + frame / 2, start + wide - frame / 2):
            draw.block((x, (low + high) / 2, back + 40), (frame, high - low, 90), "paint", tint=WHITE, chamfer=14, cut=1200)
        rails = (low + frame / 2, high - frame / 2) if not is_door else (low + 260, low + 2300, high - frame / 2)
        for y in rails:
            tall = 420 if is_door and y == rails[0] else frame
            draw.block((start + wide / 2, y, back + 36), (wide - 2 * frame, tall, 80), "paint", tint=WHITE, chamfer=12)
        half_picture = 0.5 * (leaf % 2)
        draw.patch((start + frame, low, back + 20), (wide - 2 * frame, 0, 0), (0, high - low, 0), "panes",
            fit=((half_picture + 0.02, 0.02), (half_picture + 0.48, 0.98)), cut=1300)
    if is_door:
        for side in (-1, 1):
            draw.tube([(middle + side * 130, low + 2750, back + 90), (middle + side * 130, low + 2750, back + 190),
                (middle + side * 420, low + 2750, back + 190)], 26, "metal", sides=7, tint=STEEL)
        # The step of the door goes down to the slabs.
        edge = WALL + 460
        draw.block((middle, low + 40, WALL + 125), (right - left + 500, 80, 670), "stone", tint=STONE, chamfer=30, cut=700)
        step = [(left - 250, low + 80, WALL - 200), (left - 250, low + 80, edge - 30), (right + 250, low + 80, edge - 30), (right + 250, low + 80, WALL - 200)]
        stops.mound(rectangle(((left + right) / 2, WALL + 100), ((right - left) / 2 + 370, 450)), low, low + 80, 120)
        lamp(left - 850, low + 5000)
        lamp(right + 850, low + 5000)
        return
    draw.block((middle, low - 50, WALL + 130), (right - left + 420, 110, 640), "stone", tint=STONE, chamfer=24, cut=700)
    if middle < KENNEL[0]:
        # Over the kennel, the sill would hold the head of a giant that stands on the beams.
        stops.box((middle, WALL + 260), (half + 210, 190), low - 105, low + 5, has_ceiling=True)
    for side in (-1, 1):
        make_shutter(middle + side * (half + 60 + half / 2), half, low, high)


def make_shutter(middle, wide, low, high):
    """A shutter folded back against the wall."""
    z = WALL + 60
    for x in (middle - wide / 2 + 60, middle + wide / 2 - 60):
        draw.block((x, (low + high) / 2, z), (120, high - low, 80), "paint", tint=SHUTTER, chamfer=14, cut=1300, skip=("-z",))
    for y in (low + 60, (low + high) / 2, high - 60):
        draw.block((middle, y, z), (wide - 240, 120, 80), "paint", tint=SHUTTER, chamfer=12, skip=("-z",))
    count = 26
    for index in range(count):
        y = low + 130 + (index + 0.5) * (high - low - 260) / count
        if abs(y - (low + high) / 2) < 90:
            continue
        tall = (high - low - 260) / count
        draw.patch((middle - wide / 2 + 120, y - tall / 2, z + 32), (wide - 240, 0, 0), (0, tall, -42), "paint", tint=np.array(SHUTTER) * 0.94)


def lamp(x, y):
    """A lantern on the wall."""
    draw.beam((x, y + 500, WALL), (x, y + 500, WALL + 330), 60, 60, "metal", tint=BLACK)
    middle = (x, y, WALL + 330)
    draw.turned_shape([(90, 0), (150, 30), (190, 380), (240, 390), (60, 560), (0, 580)], "gloss", middle=middle, sides=8,
        tint=[BLACK, (0.98, 0.90, 0.62), (0.98, 0.90, 0.62), BLACK, BLACK, BLACK], sharp=(1, 2, 3))


def make_eave():
    """The gutter, its pipes and the roof above them."""
    start, end = -HALF - 700, HALF + 700
    under = np.array([[(x, EAVE + 260, z) for x in np.linspace(start, end, 25)] for z in (WALL, WALL + 560)])
    draw.sheet(under, "planks", tint=(0.96, 0.92, 0.84), smooth=False)
    # Half a pipe, open to the sky.
    angles = np.linspace(math.pi, 2 * math.pi, 8)
    middle_z = WALL + 760
    profile = [(EAVE + 330 + math.sin(angle) * 250, middle_z + math.cos(angle) * 230) for angle in angles]
    lengths = np.linspace(start, end, 21)
    outside = np.array([[(x, y, z) for x in lengths] for y, z in profile])
    draw.sheet(outside, "paint", tint=(0.90, 0.92, 0.94))
    draw.tube([(start, EAVE + 335, middle_z + 235), (end, EAVE + 335, middle_z + 235)], 32, "paint", sides=6, tint=(0.95, 0.96, 0.97), has_ends=False)
    rows = 9
    rise, run = 0.62, 700.0
    for row in range(rows):
        # Each row of tiles lies on the one under it.
        near, far = WALL + 640 - row * run, WALL + 640 - (row + 1) * run
        low, high = EAVE + 360 + row * run * rise, EAVE + 360 + (row + 1) * run * rise
        grid = np.array([[(x, y, z) for x in np.linspace(start, end, 21)] for y, z in ((low, near), (low + 110, near), (high + 10, far))])
        draw.sheet(grid, "roof_tiles", tint=ROOF, smooth=False)
    for x in (-15250.0, 4650.0):
        y = EAVE + 60
        draw.tube([(x, y + 80, middle_z), (x, y - 180, middle_z), (x, y - 560, WALL + 200), (x, 900, WALL + 200), (x, 560, WALL + 260), (x, 470, WALL + 420)],
            125, "paint", sides=10, tint=(0.90, 0.92, 0.94))
        for ring in (1500, 4200, 6900):
            draw.turned_shape([(125, 0), (150, 0), (150, 90), (125, 90)], "paint", middle=(x, ring, WALL + 200), sides=10, tint=(0.82, 0.85, 0.88),
                sharp=(1, 2))


def make_climber():
    """A trellis with a plant that climbs up the wall between the doors and the kitchen."""
    with thing("climber", piece="house"):
        left, right, low, high = 1700, 3900, 900, 7600
        for x in np.linspace(left, right, 6):
            draw.beam((x, TOP + 650, WALL + 110), (x, high, WALL + 110), 50, 34, "wood", up=(1, 0, 0), tint=(0.95, 0.90, 0.80))
        for y in np.linspace(low, high - 100, 9):
            draw.beam((left - 60, y, WALL + 140), (right + 60, y, WALL + 140), 34, 50, "wood", tint=(0.95, 0.90, 0.80))
        count = 95
        up = RANDOM.random(count) ** 0.8
        spread = 0.35 + 0.65 * np.sin(np.clip(up * 1.15, 0, 1) * math.pi) ** 0.6
        x = (left + right) / 2 + (RANDOM.random(count) - 0.5) * (right - left) * 1.15 * spread
        places = np.stack([x, 800 + up * (high - 700), WALL + 170 + 190 * RANDOM.random(count)], axis=1)
        ways = np.stack([RANDOM.normal(0, 0.4, count), RANDOM.normal(0.35, 0.3, count), np.ones(count)], axis=1)
        draw.facing_cards(places, ways, 820 + 340 * RANDOM.random(count), "branch", tints=tone_of(RANDOM.random(count) * 1.6 - 0.8))
        blooms = RANDOM.random(count) < 0.26
        draw.facing_cards(places[blooms] + [0, 0, 130], ways[blooms], 430, "daisy", tints=(1.0, 0.54, 0.76))


def make_house():
    make_wall()
    make_climber()
