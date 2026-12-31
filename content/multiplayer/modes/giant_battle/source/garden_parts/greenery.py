"""Bushes, hedges and the crowns of trees: large round masses in three plain greens, with a few leaves on them."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .daylight import TOWARDS_SUN
from .making import OWN, add, thing
from .pictures import RANDOM, softened
from .space import UP

# What is in the shade, what is between, and what is in the sun.
LEAVES = np.array([(0.24, 0.57, 0.36), (0.37, 0.74, 0.35), (0.60, 0.87, 0.40)])
BLOSSOM = np.array([(0.88, 0.44, 0.68), (0.99, 0.63, 0.79), (1.0, 0.83, 0.91)])
# How much a leaf faces the sun where a tone becomes the next one, and how long the change is.
BORDERS, SOFTNESS = (-0.22, 0.34), 0.20
GOLDEN_TURN = math.pi * (3 - math.sqrt(5))


def tones(count, tint, value=0.06):
    """A tint for each card, a little lighter or darker than the others."""
    return np.clip(np.asarray(tint, dtype=float) * (1 + (RANDOM.random((count, 1)) - 0.5) * 2 * value), 0, 1)


def tone_of(faced, greens=LEAVES):
    """The colour of leaves that face the sun from -1 to 1."""
    middle, light = (softened((np.asarray(faced)[..., None] - border) / SOFTNESS + 0.5) for border in BORDERS)
    return greens[0] + (greens[1] - greens[0]) * middle + (greens[2] - greens[1]) * light


def clump(middle, sizes, greens=LEAVES, axes=None, out=None, lean=0.0, sides=12, rings=8):
    """A round mass of leaves, `sizes` being its half sizes and `lean` how much more than the others it is in the sun.

    Only the half that faces `out` is made, for the cameras that go behind it.
    """
    axes = np.eye(3) if axes is None else np.asarray(axes, dtype=float)
    sizes = np.broadcast_to(np.asarray(sizes, dtype=float), (3,))
    up, turn = np.linspace(-math.pi / 2, math.pi / 2, rings + 1), 2 * math.pi * np.arange(sides + 1) / sides
    grid_up, grid_turn = np.meshgrid(up, turn, indexing="ij")
    ways = np.stack([np.cos(grid_up) * np.sin(grid_turn), np.sin(grid_up), np.cos(grid_up) * np.cos(grid_turn)], axis=-1)
    first, second = RANDOM.random(2) * 6
    swell = 1 + 0.055 * np.sin(3 * grid_turn + first) * np.cos(grid_up) + 0.045 * np.sin(4 * grid_up + second)
    points = (ways * swell[..., None] * sizes).reshape(-1, 3) @ axes.T + np.asarray(middle, dtype=float)
    normals = ways / sizes
    normals = (normals / np.linalg.norm(normals, axis=-1, keepdims=True)).reshape(-1, 3) @ axes.T
    faces = draw.grid_faces(rings + 1, sides + 1)
    if out is not None:
        faces = faces[normals[faces].mean(axis=1) @ np.asarray(out, dtype=float) > -0.12]
    size = draw.scale_of("hedge")
    around, above = max(1, round(2 * math.pi * sizes.max() / size)), max(1, round(math.pi * sizes[1] / size))
    places = np.stack([grid_turn / (2 * math.pi) * around, grid_up / math.pi * above], axis=-1) + RANDOM.random(2)
    add(points, faces, places, "hedge", tone_of(normals @ TOWARDS_SUN * 0.75 + lean, greens), smooth=True, way=OWN)


def fans(places, ways, sizes, faced, greens=LEAVES):
    """Groups of large leaves that point up, whose tones follow how much they are in the sun."""
    count = len(places)
    draw.facing_cards(places, ways, sizes, "fan", tints=tone_of(np.broadcast_to(faced, (count,)), greens), rolls=RANDOM.normal(0, 0.45, count))


def ball_of_ways(count, above=-1.0):
    """Directions that are evenly spread on a ball, without those that are lower than `above`."""
    heights = above + (1 - above) * (np.arange(count) + 0.5) / count
    turns = np.arange(count) * GOLDEN_TURN + RANDOM.random() * 6
    reach = np.sqrt(np.clip(1 - heights ** 2, 0, 1))
    return np.stack([np.sin(turns) * reach, heights, np.cos(turns) * reach], axis=1)


def bush(middle, radius, flat=1.0, lumps=11, greens=LEAVES, leaves=16, above=-0.75):
    """A ball of round masses."""
    middle, shape = np.asarray(middle, dtype=float), np.array([1.0, flat, 1.0])
    clump(middle, shape * radius * 0.80, greens, lean=-0.25)
    for way in ball_of_ways(lumps, above):
        clump(middle + way * shape * radius * 0.58, shape * radius * (0.40 + 0.06 * RANDOM.random()), greens, lean=0.35 * way @ TOWARDS_SUN, sides=10, rings=6)
    if leaves:
        ways = ball_of_ways(leaves, -0.3)
        aside = ways * [1, 0.2, 1] + RANDOM.normal(0, 0.3, (leaves, 3))
        fans(middle + ways * shape * radius * 0.95, aside, radius * (0.40 + 0.15 * RANDOM.random(leaves)), ways @ TOWARDS_SUN + 0.1, greens)


def crown(middle, radius, flat=0.8, lumps=16, greens=LEAVES, leaves=0, above=-0.35):
    """The leaves of a big tree, as large round masses around its middle."""
    middle, shape = np.asarray(middle, dtype=float), np.array([1.0, flat, 1.0])
    clump(middle, shape * radius * 0.74, greens, lean=-0.35, sides=14, rings=9)
    ways = ball_of_ways(lumps, above)
    for way in ways:
        size = radius * (0.33 + 0.09 * RANDOM.random())
        clump(middle + way * shape * radius * 0.66, (size, size * 0.86, size), greens, lean=0.40 * way @ TOWARDS_SUN)
    if leaves:
        ways = ball_of_ways(leaves, above)
        fans(middle + ways * shape * radius * 0.99, ways * [1, 0.2, 1] + RANDOM.normal(0, 0.3, (leaves, 3)),
            radius * 0.16 * (0.8 + 0.4 * RANDOM.random(leaves)), ways @ TOWARDS_SUN, greens)


def hedge(start, end, height, depth=950.0):
    """A hedge from a place to another one seen from above, the garden being on the left of the way.

    Its back is open, for the cameras that go behind it.
    """
    start, end = np.asarray(start, dtype=float), np.asarray(end, dtype=float)
    length = np.linalg.norm(end - start)
    ahead = (end - start) / length
    front = np.array([ahead[1], -ahead[0]])
    axes = np.stack([(-ahead[0], 0, -ahead[1]), UP, (front[0], 0, front[1])], axis=1)
    profile = [(-0.05, -10.0), (-0.22, 0.10 * height), (-0.30, 0.80 * height), (-0.45, 0.96 * height), (-1.0, 0.97 * height)]
    rows = []
    for aside, up in profile:
        place = start + ahead * np.array([[0.0], [length]]) + front * aside * depth
        rows.append(np.stack([place[:, 0], np.full(2, up), place[:, 1]], axis=1))
    # Between the masses one sees the shade behind them.
    draw.sheet(np.array(rows)[:, ::-1], "hedge", tint=LEAVES[0] * 0.92, way=OWN)
    for row, (level, size, lean) in enumerate(((0.10, 0.17, -0.16), (0.35, 0.185, 0.06), (0.62, 0.19, 0.28), (0.87, 0.17, 0.54))):
        wide = size * height * 1.12
        count = round((length - wide * 1.2) / (wide * 1.42)) + 1
        for at in np.linspace(wide * 0.60, length - wide * 0.60, count) + (wide * 0.5 if row % 2 else 0.0):
            if at > length - wide * 0.55:
                continue
            swell = 0.90 + 0.22 * RANDOM.random()
            place = start + ahead * (at + RANDOM.normal(0, wide * 0.07)) + front * (150 - size * height * 0.62)
            middle = (place[0], level * height + RANDOM.normal(0, 70), place[1])
            clump(middle, (wide * swell, size * height * swell, size * height * 0.62), axes=axes, out=axes[:, 2], lean=lean + 0.10 * (RANDOM.random() - 0.5),
                sides=12, rings=7)
    count = int(length / 1000 * 2.0)
    share = 0.12 + 0.86 * RANDOM.random(count)
    place = start + ahead * (length * (0.04 + 0.92 * RANDOM.random(count)))[:, None] + front * 140
    ways = axes[:, 2] + RANDOM.normal(0, 0.18, (count, 3))
    fans(np.stack([place[:, 0], share * height, place[:, 1]], axis=1), ways, 560 + 260 * RANDOM.random(count), share * 1.3 - 0.55)


def endless(start, end):
    """The wall that nothing goes over, the garden being on the left of the way."""
    (x, z), (next_x, next_z) = end, start
    stops.wall((x, -300, z), (next_x, -300, next_z), (next_x, stops.ENDLESS, next_z), (x, stops.ENDLESS, z))


def make_neighbours():
    """The trees of the other gardens, above the fence."""
    with thing("neighbours"):
        for x, z, height, radius, greens in (
            (-20500, 3500, 8200, 5200, LEAVES), (-20000, 13200, 6900, 3900, LEAVES * (1.18, 1.02, 0.80)),
            (-19800, -8200, 7200, 4200, LEAVES * (0.84, 0.96, 1.18)),
            (-9000, 20500, 7400, 4700, LEAVES * (0.84, 0.96, 1.18)), (3400, 20200, 7900, 4400, BLOSSOM), (13000, 20600, 8000, 5000, LEAVES),
            (20400, 9800, 7400, 4500, LEAVES * (1.18, 1.02, 0.80)), (20800, -900, 8300, 5200, LEAVES), (19900, -9800, 7000, 3900, LEAVES * (0.84, 0.96, 1.18)),
        ):
            crown((x, height, z), radius, greens=greens)
