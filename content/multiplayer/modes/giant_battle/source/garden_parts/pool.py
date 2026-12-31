"""The pool: its stone edge, its water that carries the units, its flamingo and its diving board."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .lawn import POOL, kerb
from .making import OWN, moved, thing
from .space import circle, curve_point, rolled, tilted, turned
from .terrace import plank

WATER, DEPTH, COPING = 60.0, -1500.0, 1000.0
PINK, STEEL = (0.98, 0.50, 0.62), (0.84, 0.88, 0.92)
# How far inside the side of the area each edge of the stones is, and its height: up from the grass, flat, then down to the water.
EDGE = ((0.0, 0.0), (240.0, 165.0), (880.0, 165.0), (1000.0, 150.0), (1135.0, WATER - 6))


def make_pool():
    """The stones around the pool, its basin and its water."""
    left, right, near, far = POOL
    ring = [(left, far), (right, far), (right, near), (left, near), (left, far)]
    with thing("pool_edge", piece="ground"):
        kerb(ring, EDGE, length=1300, tint=(0.99, 0.95, 0.88))
    inner = [left + COPING, right - COPING, near + COPING, far - COPING]
    with thing("pool"):
        low_x, high_x, low_z, high_z = inner
        blue = (0.62, 0.88, 0.98)
        wide, long, tall = high_x - low_x, high_z - low_z, WATER - DEPTH + 90
        for corner, across in (
            ((low_x, low_z), (wide, 0, 0)), ((high_x, low_z), (0, 0, long)), ((high_x, high_z), (-wide, 0, 0)), ((low_x, high_z), (0, 0, -long)),
        ):
            draw.patch((corner[0], DEPTH, corner[1]), across, (0, tall, 0), "pool_tiles", tint=blue, cut=800, shift=(0, 0), way=OWN, light=0.86)
        draw.patch((low_x, DEPTH, high_z), (wide, 0, 0), (0, 0, -long), "pool_tiles", tint=blue, cut=900, shift=(0, 0), way=OWN, light=0.95)
        edge = 60
        water = np.array([[(x, WATER, z) for x in np.linspace(low_x - edge, high_x + edge, 9)] for z in np.linspace(high_z + edge, low_z - edge, 7)])
        draw.sheet(water, "water", way=OWN)
        stops.floor((low_x, WATER, high_z), (high_x, WATER, high_z), (high_x, WATER, low_z), (low_x, WATER, low_z))
        make_steps(low_x + 1200, low_z)


def make_steps(x, z):
    """The rails of the ladder, bent over the edge."""
    with moved((x, 0, z)):
        for side in (-1, 1):
            path = [(side * 330, 160, -760), (side * 330, 900, -700), (side * 330, 1180, -470), (side * 330, 1180, -160), (side * 330, 900, 60),
                (side * 330, 0, 90), (side * 330, -1100, 90)]
            draw.tube(path, 48, "metal", sides=9, tint=STEEL)
            stops.box((side * 330, -330), (60, 440), 100, 1200, has_floor=False)
        for y in (-300, -750):
            draw.block((0, y, 90), (640, 40, 150), "metal", tint=STEEL)


def make_flamingo():
    """A big flamingo to float on, with its closed middle."""
    with thing("flamingo", (12500, WATER, -6250), 215):
        radius, thick = 1150, 400
        angles = np.linspace(0, 2 * math.pi, 29)
        ring = np.stack([np.sin(angles) * radius, np.full(29, 300.0), np.cos(angles) * radius], axis=1)
        draw.tube(ring, thick, "gloss", sides=12, tint=PINK, has_ends=False)
        draw.turned_shape([(900, 330), (450, 370), (0, 380)], "gloss", sides=20, tint=(0.99, 0.72, 0.78))
        neck = [(0, 420, 1150), (0, 1050, 1420), (0, 1700, 1380), (0, 2250, 1080), (0, 2620, 1130), (0, 2700, 1420), (0, 2560, 1640)]
        neck = smooth_path(neck, 4)
        draw.tube(neck, np.interp(np.linspace(0, 1, len(neck)), [0, 0.3, 0.7, 0.86, 1.0], [330, 250, 210, 290, 200]), "gloss", sides=12, tint=PINK)
        draw.tube([(0, 2580, 1600), (0, 2440, 1850), (0, 2260, 1960)], [185, 150, 60], "gloss", sides=10, tint=(0.98, 0.94, 0.90))
        draw.tube([(0, 2300, 1935), (0, 2200, 1975), (0, 2090, 1960)], [105, 80, 16], "gloss", sides=10, tint=(0.14, 0.12, 0.14))
        for side in (-1, 1):
            draw.ball((side * 215, 2690, 1420), (50, 70, 70), "gloss", tint=(0.10, 0.08, 0.10), sides=9, rings=6)
            for feather in range(3):
                turn = turned(side * (16 + feather * 14)) @ rolled(side * (62 - feather * 8))
                draw.ball((side * (1250 + feather * 60), 640 + feather * 120, -300 - feather * 250), (120, 420, 700 - feather * 80), "gloss",
                    tint=(np.array(PINK) * (1.0 - feather * 0.06)), axes=turn, sides=14, rings=8)
        draw.ball((0, 820, -1420), (330, 260, 420), "gloss", tint=PINK, axes=tilted(-38), sides=14, rings=8)
        ring = circle((0, 0), 1480, 10)
        for (x, z), (next_x, next_z) in zip(ring, ring[1:] + ring[:1]):
            low, high = (x, 0, z), (next_x, 0, next_z)
            stops.wall(low, high, (next_x, 420, next_z), (x, 420, z))
            middle = (next_x * 0.76, 700, next_z * 0.76), (x * 0.76, 700, z * 0.76)
            stops.floor((x, 420, z), (next_x, 420, next_z), *middle)
            stops.floor(*middle, (0, 440, 0))
        stops.solid(circle((0, 1330), 270, 6), 640, 2300, has_floor=False)
        stops.solid(circle((0, 1330), 330, 6), 2250, 2900, has_ceiling=True)
        stops.column_volume((0, 1300), 400, 700, 2900)


def smooth_path(places, count):
    """A smooth curve through some places."""
    places = np.asarray(places, dtype=float)
    corners = np.vstack([places[:1] * 2 - places[1:2], places, places[-1:] * 2 - places[-2:-1]])
    curve = []
    for before, start, end, after in zip(corners, corners[1:], corners[2:], corners[3:]):
        for share in np.arange(count) / count:
            curve.append(curve_point(before, start, end, after, share))
    return np.array([*curve, places[-1]])


def make_board():
    """The diving board, and the slope that leads to it."""
    with thing("diving_board", (12400, 0, -100)):
        top = 1250.0
        draw.block((0, top - 45, -2100), (900, 90, 4400), "paint", tint=(0.90, 0.96, 0.99), chamfer=30, cut=700)
        for index in range(12):
            draw.block((0, top + 4, -400 - index * 290), (820, 14, 120), "paint", tint=(0.34, 0.66, 0.84))
        draw.block((0, (top - 90) / 2, -150), (700, top - 90, 460), "stone", tint=(0.92, 0.92, 0.94), chamfer=30, cut=500, skip=("-y",))
        draw.block((0, (top - 90) / 2, -1010), (560, top - 90, 200), "metal", tint=STEEL, chamfer=20, cut=600, skip=("-y",))
        stops.box((0, -2100), (450, 2200), top - 90, top, has_ceiling=True)
        stops.box((0, -150), (350, 230), 0, top - 90, has_floor=False)
        stops.box((0, -1010), (280, 100), 0, top - 90, has_floor=False)
        rail = [(490, top - 80, 60), (490, top + 600, 40), (490, top + 640, -900), (490, top - 80, -1050)]
        draw.tube(smooth_path(rail, 4), 34, "metal", sides=7, tint=STEEL)
        plank((-2900, 0, -30), (-440, top, -30), 330)
        stops.box_volume((-450, top - 90, -4300), (450, top, 100))


def make_pool_corner():
    make_pool()
    make_flamingo()
    make_board()
