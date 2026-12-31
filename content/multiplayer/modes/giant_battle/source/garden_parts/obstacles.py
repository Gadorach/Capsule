"""What stands on the lawn and can be broken: toys and garden things, each one with the pieces it breaks into.

Each kind faces Z, stands on the ground around its own origin, and is made of parts that become its pieces.
"""
import math
from dataclasses import dataclass, field
from functools import partial
from typing import Callable

import numpy as np

from . import shapes as draw
from .making import OWN, add, moved, thing
from .space import axes_along, rolled, tilted, turned

RED, ORANGE, YELLOW, GREEN, BLUE, TEAL = (0.93, 0.27, 0.22), (0.98, 0.56, 0.20), (0.99, 0.80, 0.20), (0.36, 0.72, 0.32), (0.22, 0.48, 0.88), (0.20, 0.66, 0.68)
SKY = (0.42, 0.72, 0.98)
WHITE, CREAM, NAVY, SKIN, BROWN = (0.98, 0.98, 0.97), (0.99, 0.95, 0.84), (0.20, 0.22, 0.40), (0.99, 0.79, 0.64), (0.45, 0.30, 0.22)
SAND, CLAY, EARTH, PINE = (0.98, 0.84, 0.56), (0.90, 0.50, 0.32), (0.46, 0.30, 0.20), (0.99, 0.80, 0.54)
HEALTH = 100.0
# Ticks before one that has broken comes back, ticks it rises for, and how far under its top it starts from.
WAIT_TICKS, RISE_TICKS, BURIED = 600, 60, 50.0
# How much wider than what it carries the shade is.
SHADE_WIDTH = 1.45


@dataclass(frozen=True)
class Kind:
    """Something that can be broken."""

    # Where each of its pieces is, and what makes it around its own middle.
    pieces: tuple
    height: float
    # Radius of what touches the ground.
    radius: float
    volumes: tuple
    # Which of the volumes have a flat top.
    platforms: tuple = ()
    # What makes it whole, when that is not all of its pieces together.
    whole: Callable | None = field(default=None)


def cylinder(low, high, radius):
    return {"centre": [0.0, (low + high) / 2, 0.0], "shape": "cylinder", "half_height": (high - low) / 2, "radius": radius}


def box(centre, half):
    return {"centre": [float(at) for at in centre], "shape": "box", "half_size": [float(at) for at in half]}


def capsule(low, high, radius, aside=0.0):
    """A column with round ends, between two heights."""
    return {"centre": [aside, (low + high) / 2, 0.0], "shape": "capsule", "half_length": [0.0, (high - low) / 2 - radius, 0.0], "radius": radius}


def mark(outline, place, out, tint):
    """A flat drawing on a side that looks towards `out`, a little over it."""
    out = np.asarray(out, dtype=float)
    axes = axes_along((0, 1, 0), out)
    points = np.asarray(place, dtype=float) + out * 2.5 + np.asarray(outline, dtype=float) @ np.stack([axes[:, 0], (0, 1, 0)])
    middle, after = points.mean(axis=0), np.roll(points, -1, axis=0)
    points = points if np.cross(points - middle, after - middle).sum(axis=0) @ out > 0 else points[::-1]
    count = len(points)
    add(np.vstack([middle, points]), [(0, 1 + index, 1 + (index + 1) % count) for index in range(count)], np.zeros((count + 1, 2)), "paint", tint)


def disc(radius, sides=12):
    angles = 2 * math.pi * np.arange(sides) / sides
    return np.stack([np.sin(angles) * radius, np.cos(angles) * radius], axis=1)


CUBE = 215.0
MARKS = {
    "star": draw.star(5, 74, 34), "disc": disc(58), "triangle": disc(76, 3) - [0, 14], "square": disc(74, 4) @ np.array([[0.707, 0.707], [-0.707, 0.707]]),
    "heart": np.array([(0, -66), (62, -4), (66, 34), (40, 58), (14, 50), (0, 30), (-14, 50), (-40, 58), (-66, 34), (-62, -4)], dtype=float),
}


def cube(tint, shape, turn, side=CUBE):
    """A painted block with the same drawing on its sides."""
    with moved((0, 0, 0), turn):
        draw.block((0, 0, 0), (side,) * 3, "paint", tint=tint, chamfer=15)
        for out in ((0, 0, 1), (1, 0, 0), (0, 0, -1), (-1, 0, 0)):
            mark(MARKS[shape] * side / CUBE, np.array(out) * side / 2, out, CREAM)


def roof(tint, size=1.0):
    """A block with two slopes."""
    outline = np.array([(-130, -75), (130, -75), (0, 95)], dtype=float) * size
    # The outline is upright, which turns the front of its sides around.
    draw.prism(outline, -100 * size, 100 * size, "paint", axes=np.stack([(1, 0, 0), (0, 0, 1), (0, 1, 0)], axis=1), tint=tint, bevel=0.08)


def toy_blocks():
    half, low = CUBE / 2 + 5, CUBE / 2
    return Kind(
        pieces=(
            ((-half, low, half), partial(cube, RED, "star", 3)), ((half, low, half), partial(cube, YELLOW, "disc", -4)),
            ((-half, low, -half), partial(cube, BLUE, "triangle", -2)), ((half, low, -half), partial(cube, GREEN, "heart", 5)),
            ((-half - 2, low * 3, 6), partial(cube, ORANGE, "square", 8)), ((half, low * 3, -4), partial(cube, TEAL, "star", -6)),
            ((0, low * 4 + 75, 0), partial(roof, RED)),
        ),
        height=low * 4 + 170, radius=270,
        volumes=(box((0, low, 0), (222, low, 222)), box((0, low * 3, 0), (222, low, 112)), box((0, low * 4 + 60, 0), (80, 60, 100))), platforms=(0, 1),
    )


def beam(tint, shape, size):
    """A long block with two drawings on each of its long sides."""
    draw.block((0, 0, 0), size, "paint", tint=tint, chamfer=15)
    for out in (1, -1):
        for side in (-1, 1):
            mark(MARKS[shape] * 0.85, (side * size[0] / 4, 0, out * size[2] / 2), (0, 0, out), CREAM)


def block_tower():
    """A stack of blocks that hides a whole borg, in storeys of two by two, one long and one."""
    side, long = 270.0, (550.0, 180.0, 280.0)
    half, second, third = side / 2 + 5, side + long[1] / 2, side + long[1] + side / 2
    top = third + side / 2
    return Kind(
        pieces=(
            ((-half, side / 2, half), partial(cube, TEAL, "star", 2, side)), ((half, side / 2, half), partial(cube, ORANGE, "heart", -3, side)),
            ((-half, side / 2, -half), partial(cube, YELLOW, "square", -3, side)), ((half, side / 2, -half), partial(cube, RED, "disc", 4, side)),
            ((0, second, 0), partial(beam, BLUE, "triangle", long)), ((-20, third, 0), partial(cube, RED, "star", 12, side)),
            ((-20, top + 94, 0), partial(roof, GREEN, 1.25)),
        ),
        height=top + 213, radius=350,
        volumes=(box((0, side / 2, 0), (276, side / 2, 276)), box((0, second, 0), (276, long[1] / 2, 140)), box((-20, third, 0), (145, side / 2, 145)),
        box((-20, top + 80, 0), (100, 80, 125))),
        platforms=(0, 1, 2),
    )


def teeth(radius, count, height, wide):
    """Small blocks around the top of a tower."""
    for index in range(count):
        angle = 2 * math.pi * index / count
        draw.block((math.sin(angle) * radius, height, math.cos(angle) * radius), (wide, 70, wide * 0.7), "paint", axes=turned(math.degrees(angle)), tint=SAND,
            chamfer=10, skip=("-y",))


def sand_tower(radius, tall, count):
    """A tower a bucket has left, with its windows."""
    draw.turned_shape([(radius * 1.10, 0), (radius * 1.04, 22), (radius * 0.92, tall - 14), (radius * 0.86, tall), (0, tall)], "paint", sides=16, tint=SAND,
        sharp=(3,))
    teeth(radius * 0.74, count, tall + 30, radius * 0.36)
    for angle in np.radians((0, 120, 240)):
        way = np.array([math.sin(angle), 0.0, math.cos(angle)])
        window = np.array([(-26, -44), (26, -44), (26, 20), (0, 46), (-26, 20)], dtype=float)
        mark(window, way * radius * 0.985 + [0, tall * 0.50, 0], way, (0.62, 0.42, 0.24))


def lump(size, turn):
    """A piece of sand with one of the teeth of its tower."""
    with moved((0, 0, 0), axes=turned(turn) @ rolled(8)):
        draw.block((0, 0, 0), size, "paint", tint=SAND, chamfer=46)
        draw.block((0, size[1] / 2 + 26, 0), (90, 60, 80), "paint", tint=SAND, chamfer=12, skip=("-y",))


def flag(tall):
    draw.tube([(0, -tall / 2, 0), (0, tall / 2, 0)], 11, "paint", sides=6, tint=WHITE)
    for side in (1, -1):
        points = np.array([(8, tall / 2 - 10, 3 * side), (8, tall / 2 - 130, 3 * side), (180, tall / 2 - 70, 3 * side)], dtype=float)
        draw.add(points if side > 0 else points[::-1], [(0, 1, 2)], np.zeros((3, 2)), "paint", RED)


def sand_castle():
    low, high = 420.0, 260.0

    def whole():
        sand_tower(232, low, 8)
        with moved((0, low - 12, 0)):
            sand_tower(132, high, 5)
        with moved((0, low + high + 120, 0)):
            flag(270)

    return Kind(
        pieces=(
            ((-115, 130, 100), partial(lump, (230, 250, 190), 25)), ((120, 130, 95), partial(lump, (220, 260, 200), -30)),
            ((-100, 140, -110), partial(lump, (210, 260, 210), 60)),
            ((115, 120, -105), partial(lump, (230, 230, 200), 10)), ((0, 350, 0), partial(lump, (290, 170, 280), 45)),
            ((0, 540, 0), partial(lump, (200, 230, 200), 0)),
            ((0, low + high + 120, 0), partial(flag, 270)),
        ),
        height=low + high + 255, radius=255, whole=whole,
        volumes=(cylinder(0, low, 235), cylinder(low - 10, low + high - 10, 128)), platforms=(0, 1),
    )


POT, POT_TOP = 330.0, 215.0
# Radii and heights of the pot, from its foot to its rim.
POT_PROFILE = ((POT_TOP * 0.66, 0.0), (POT_TOP * 0.88, POT - 88), (POT_TOP * 1.02, POT - 84), (POT_TOP * 1.02, POT - 4), (POT_TOP * 0.98, POT),
    (POT_TOP * 0.86, POT))


def shard(profile, place, turn, tint, half=43, columns=4, smooth=False):
    """A part of the wall of something round, around its own middle which is at `place`."""
    angles = np.radians(np.linspace(turn - half, turn + half, columns))
    outside = np.array([[(math.sin(angle) * radius, y, math.cos(angle) * radius) for angle in angles] for radius, y in profile])
    inside = outside * [0.87, 1, 0.87] - place
    outside = outside - place
    draw.sheet(outside, "paint", tint=tint, smooth=smooth)
    draw.sheet(inside[:, ::-1], "paint", tint=np.array(tint) * 0.68, smooth=smooth)
    close(outside, inside, tint)


def shards(profile, away, tint, count=4, **look):
    """The wall of something round in parts, `away` from its middle, each one with its place."""
    middle = (profile[0][1] + profile[-1][1]) / 2
    result = []
    for turn in 360.0 * np.arange(count) / count:
        place = (away * math.sin(math.radians(turn)), middle, away * math.cos(math.radians(turn)))
        result.append((place, partial(shard, profile, place, turn, tint, **look)))
    return result


def close(outside, inside, tint):
    """The edges between the two sides of a thick piece."""
    whole = np.concatenate([outside, inside]).reshape(-1, 3).mean(axis=0)
    for edge in ((slice(None), 0), (slice(None), -1), (0, slice(None)), (-1, slice(None))):
        grid = np.stack([outside[edge], inside[edge]])
        front = np.cross(grid[0, -1] - grid[0, 0], grid[1, 0] - grid[0, 0])
        grid = grid if front @ (grid.reshape(-1, 3).mean(axis=0) - whole) > 0 else grid[::-1]
        draw.sheet(grid, "paint", tint=draw.lit(tint), smooth=False)


def flower(tall):
    """A big flower with its stalk and two leaves, around the middle of its stalk."""
    top = tall / 2 - 120
    draw.tube([(0, -tall / 2, 0), (14, 0, -10), (0, top, 0)], [20, 17, 17], "paint", sides=6, tint=GREEN)
    for side, lift in ((-1, -0.30), (1, -0.16)):
        draw.ball((side * 105, tall * lift, 18), (112, 16, 48), "paint", tint=GREEN, sides=8, rings=4, axes=rolled(side * 26))
    angles = 2 * math.pi * np.arange(32) / 32
    radii = 178 * (0.80 + 0.20 * np.cos(8 * angles))
    axes = tilted(72)
    draw.prism(np.stack([np.sin(angles) * radii, np.cos(angles) * radii], axis=1), 0, 26, "paint", axes=axes, middle=(0, top, 20), tint=YELLOW, bevel=0.10)
    draw.turned_shape([(82, 24), (74, 46), (40, 58), (0, 60)], "paint", middle=(0, top, 20), axes=axes, sides=12, tint=(0.60, 0.33, 0.18))
    draw.turned_shape([(0, -14), (60, -10), (84, 2)], "paint", middle=(0, top, 20), axes=axes, sides=10, tint=GREEN)


def earth(radius):
    """The earth that a pot leaves."""
    draw.ball((0, 0, 0), (radius, radius * 0.72, radius * 0.94), "paint", tint=EARTH, sides=9, rings=5)


def flower_pot():
    tall = 520.0

    def whole():
        draw.turned_shape(POT_PROFILE, "paint", sides=18, tint=CLAY, sharp=(1, 2, 3, 4))
        draw.turned_shape([(POT_TOP * 0.87, POT - 1), (POT_TOP * 0.84, POT - 26), (0, POT - 18)], "paint", sides=18, tint=[np.array(CLAY) * 0.7, EARTH, EARTH],
            sharp=(1,))
        with moved((0, POT - 26 + tall / 2, 0)):
            flower(tall)

    return Kind(
        pieces=(
            *shards(POT_PROFILE[:4], POT_TOP * 0.80, CLAY),
            ((0, POT * 0.55, 0), partial(earth, 130)), ((0, POT - 26 + tall / 2, 0), partial(flower, tall)),
        ),
        height=POT + tall, radius=POT_TOP * 0.8, whole=whole, volumes=(cylinder(0, POT, POT_TOP), capsule(POT - 60, POT + tall - 10, 110)), platforms=(0,),
    )


CAN, CAN_RADIUS = 330.0, 185.0


def spout():
    draw.tube([(-120, -140, 0), (10, 10, 0), (120, 150, 0)], [52, 38, 32], "paint", sides=8, tint=TEAL)


def rose():
    axes = rolled(-52)
    draw.turned_shape([(34, -40), (98, 38), (98, 54)], "paint", axes=axes, sides=12, tint=YELLOW, sharp=(1,))
    draw.turned_shape([(98, 54), (0, 66)], "paint", axes=axes, sides=12, tint=np.array(YELLOW) * 0.82)


def grip(path):
    draw.tube(path, 23, "paint", sides=7, tint=YELLOW)


def watering_can():
    """A watering can that pours towards X."""
    back = [(-150 + 178 * math.cos(angle), 20 + 135 * math.sin(angle), 0) for angle in np.linspace(math.radians(48), math.radians(312), 9)]
    top = [(math.cos(angle) * 150, math.sin(angle) * 120 - 40, 0) for angle in np.linspace(math.pi, 0, 8)]
    halves = shards(((CAN_RADIUS, 0), (CAN_RADIUS * 0.90, CAN)), CAN_RADIUS * 0.6, TEAL, count=2, half=88, columns=7, smooth=True)
    pieces = (
        *halves, ((290, 230, 0), spout), ((432, 408, 0), rose),
        ((-120, 180, 0), partial(grip, back)), ((0, CAN + 40, 0), partial(grip, top)),
    )

    def whole():
        draw.turned_shape([(CAN_RADIUS * 1.03, 0), (CAN_RADIUS * 1.03, 26), (CAN_RADIUS, 30), (CAN_RADIUS * 0.90, CAN - 34), (CAN_RADIUS * 0.95, CAN - 30),
            (CAN_RADIUS * 0.95, CAN), (CAN_RADIUS * 0.82, CAN)],
                          "paint", sides=18, tint=[YELLOW, YELLOW, TEAL, TEAL, YELLOW, YELLOW, YELLOW], sharp=(1, 2, 3, 4, 5))
        draw.turned_shape([(CAN_RADIUS * 0.82, CAN), (CAN_RADIUS * 0.80, CAN - 60), (0, CAN - 60)], "paint", sides=18,
            tint=[np.array(TEAL) * 0.7, np.array(TEAL) * 0.5, (0.40, 0.72, 0.92)], sharp=(1,))
        for place, make in pieces[len(halves):]:
            with moved(place):
                make()

    return Kind(
        pieces=pieces, height=CAN + 120, radius=CAN_RADIUS, whole=whole,
        volumes=(cylinder(0, CAN, CAN_RADIUS), capsule(120, 440, 50, aside=310.0)), platforms=(0,),
    )


BUCKET = 620.0
# Radii and heights of the bucket upside down, from its rim on the ground to its bottom.
BUCKET_PROFILE = ((372.0, 0.0), (372.0, 66.0), (345.0, 74.0), (292.0, 548.0), (270.0, BUCKET - 14), (252.0, BUCKET))


def star_around(turn):
    """A big star that follows the side of the bucket, its sides being cut in two."""
    outline = draw.star(5, 150, 68)
    after = np.roll(outline, -1, axis=0)
    aside, up = np.vstack([np.zeros((1, 2)), np.stack([outline, (outline + after) / 2], axis=1).reshape(-1, 2)]).T
    (wide, low), (narrow, high) = BUCKET_PROFILE[2:4]
    height = up + 320
    radius = np.interp(height, (low, high), (wide, narrow)) + 13
    angle = math.radians(turn) + aside / radius
    points = np.stack([np.sin(angle) * radius, height, np.cos(angle) * radius], axis=1)
    count = len(points) - 1
    faces = np.array([(0, 1 + index, 1 + (index + 1) % count) for index in range(count)])
    is_outside = np.cross(points[1] - points[0], points[2] - points[0]) @ (points[0] * [1, 0, 1]) > 0
    add(points, faces if is_outside else faces[:, ::-1], np.zeros((len(points), 2)), "paint", YELLOW)


def bucket_grip():
    draw.tube([(math.sin(angle) * 408, 22, math.cos(angle) * 408 - 200) for angle in np.linspace(-math.pi / 2, math.pi / 2, 11)], 20, "paint", sides=7,
        tint=YELLOW)


def bucket_bottom():
    draw.turned_shape([(232, -22), (270, -14), (252, 0), (0, 0)], "paint", sides=18, tint=BLUE, sharp=(1, 2))
    draw.turned_shape([(0, -22), (232, -22)], "paint", sides=18, tint=np.array(BLUE) * 0.7)


def sand_bucket():
    """A bucket upside down on the grass, like a small house."""
    def whole():
        draw.turned_shape([*BUCKET_PROFILE, (0, BUCKET)], "paint", sides=22, tint=[SKY, SKY, BLUE, BLUE, BLUE, BLUE, BLUE], sharp=(1, 2, 3, 5))
        for turn in (0, 120, 240):
            star_around(turn)
        with moved((0, 0, 200)):
            bucket_grip()

    return Kind(
        pieces=(*shards(BUCKET_PROFILE[:5], 280, BLUE), ((0, BUCKET, 0), bucket_bottom), ((0, 0, 200), bucket_grip)),
        height=BUCKET, radius=390, whole=whole, volumes=(cylinder(0, BUCKET, 312),), platforms=(0,),
    )


def wheel(way):
    """A wheel that turns around X, whose outside looks along `way`."""
    axes = rolled(-90 * way)
    draw.turned_shape([(0, -46), (88, -46), (104, -32), (104, 32), (88, 46), (50, 46)], "paint", axes=axes, sides=14, tint=NAVY, sharp=(1, 2, 3, 4))
    draw.turned_shape([(50, 46), (44, 58), (0, 60)], "paint", axes=axes, sides=10, tint=YELLOW)


def cab():
    draw.block((0, -30, 0), (290, 200, 210), "paint", tint=RED, chamfer=26)
    draw.block((0, 88, -18), (250, 130, 160), "paint", tint=RED, chamfer=30, skip=("-y",))
    glass = np.array([(-92, -34), (92, -34), (78, 38), (-78, 38)], dtype=float)
    mark(glass, (0, 88, 62), (0, 0, 1), (0.56, 0.84, 0.97))
    for side in (-1, 1):
        mark(glass * [0.56, 0.95], (side * 125, 88, -18), (side, 0, 0), (0.56, 0.84, 0.97))
        mark(disc(28, 10), (side * 92, -40, 105), (0, 0, 1), YELLOW)


def tray():
    """The tray of the truck, open above."""
    draw.block((0, -78, 0), (320, 44, 340), "paint", tint=YELLOW, chamfer=12)
    for side in (-1, 1):
        draw.block((side * 146, 20, 0), (28, 160, 340), "paint", tint=YELLOW, chamfer=9)
        draw.block((0, 20, side * 156), (266, 160, 28), "paint", tint=YELLOW, chamfer=9)
    draw.ball((0, -30, 0), (124, 90, 130), "paint", tint=SAND, sides=10, rings=5)


def chassis():
    draw.block((0, 0, 0), (190, 56, 570), "paint", tint=NAVY, chamfer=12)
    draw.block((0, -6, 288), (300, 56, 40), "paint", tint=WHITE, chamfer=12)


def toy_truck():
    return Kind(
        pieces=(
            ((0, 270, 165), cab), ((0, 290, -120), tray), ((0, 128, 0), chassis),
            *(((side * 156, 104, at), partial(wheel, side)) for side in (-1, 1) for at in (170, -160)),
        ),
        height=430, radius=300, volumes=(box((0, 220, 160), (150, 195, 125)), box((0, 195, -125), (170, 195, 175))), platforms=(0, 1),
    )


BALL = 235.0


def patches():
    """The middles and the corners of the twelve dark patches of a football, on a sphere of radius 1."""
    golden = (1 + math.sqrt(5)) / 2
    middles = np.array([way for a in (-1, 1) for b in (-golden, golden) for way in ((0, a, b), (a, b, 0), (b, 0, a))]) / math.hypot(1, golden)
    result = []
    for middle in middles:
        near = middles[np.argsort(-(middles @ middle))[1:6]]
        # A corner is a third of the way to each neighbour, the neighbours turning around the middle.
        first = near[0] - middle * (near[0] @ middle)
        first /= np.linalg.norm(first)
        turns = np.arctan2(near @ np.cross(middle, first), near @ first)
        corners = middle + (near[np.argsort(turns)] - middle) / 3
        result.append((middle, corners / np.linalg.norm(corners, axis=1, keepdims=True)))
    return result


def dark_patch(middle, corners, centre=(0, 0, 0)):
    ring = corners * (BALL + 3)
    draw.add(np.vstack([middle * (BALL + 5), ring]) - centre, [(0, 1 + index, 1 + (index + 1) % 5) for index in range(5)], np.zeros((6, 2)), "gloss", NAVY,
        smooth=True)


def seam(start, end):
    """A thin line on the ball between the corners of two patches."""
    middle = start + end
    middle /= np.linalg.norm(middle)
    aside = np.cross(start, end)
    aside *= 4.5 / np.linalg.norm(aside)
    grid = np.array([[place * (BALL + 2.5) + aside * side for place in (start, middle, end)] for side in (-1, 1)])
    draw.sheet(grid if np.cross(grid[0, 1] - grid[0, 0], grid[1, 0] - grid[0, 0]) @ middle > 0 else grid[::-1], "paint", tint=(0.62, 0.65, 0.78), smooth=False)


def panel(way):
    """A sixth of the ball, around its own middle, with a patch."""
    axes = axes_along(way, (0.3, 0.8, 0.5))
    side = np.linspace(-1, 1, 4) * 0.94
    grid = np.array([[axes @ np.array([x, 1.0, z]) for x in side] for z in side[::-1]])
    grid = grid / np.linalg.norm(grid, axis=2, keepdims=True) * BALL
    middle = np.asarray(way, dtype=float) * BALL * 0.8
    grid = grid if np.cross(grid[0, 1] - grid[0, 0], grid[1, 0] - grid[0, 0]) @ way > 0 else grid[::-1]
    draw.sheet(grid - middle, "paint", tint=WHITE, smooth=True)
    draw.sheet((grid * 0.86)[:, ::-1] - middle, "paint", tint=(0.55, 0.58, 0.70), smooth=True)
    close(grid - middle, grid * 0.86 - middle, WHITE)
    angles = 2 * math.pi * np.arange(5) / 5
    ring = np.array([axes @ np.array([math.sin(angle) * 0.38, 1.0, math.cos(angle) * 0.38]) for angle in angles])
    ring /= np.linalg.norm(ring, axis=1, keepdims=True)
    ring = ring if np.cross(ring[1] - ring[0], ring[2] - ring[1]) @ way > 0 else ring[::-1]
    dark_patch(np.asarray(way, dtype=float), ring, middle)


def football():
    ways = np.array([(0, 1, 0), (0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)], dtype=float)

    def whole():
        with moved((0, BALL, 0), axes=turned(14) @ tilted(20)):
            draw.ball((0, 0, 0), BALL, "gloss", tint=WHITE, sides=18, rings=12)
            made = patches()
            for middle, corners in made:
                dark_patch(middle, corners)
            points = np.concatenate([corners for _, corners in made])
            near = points @ points.T
            for index, row in enumerate(near):
                # The corner of the neighbour in front of this one is the nearest of those of the other patches.
                row[index // 5 * 5:index // 5 * 5 + 5] = -1
                other = int(np.argmax(row))
                if other > index:
                    seam(points[index], points[other])

    return Kind(
        pieces=tuple((tuple(way * BALL * 0.8 + [0, BALL, 0]), partial(panel, way)) for way in ways),
        height=2 * BALL, radius=170, whole=whole, volumes=({"centre": [0.0, BALL, 0.0], "shape": "sphere", "radius": BALL},),
    )


def boot():
    draw.ball((0, 0, 20), (78, 60, 122), "paint", tint=BROWN, sides=10, rings=6)


def gnome_body():
    draw.turned_shape([(0, -150), (150, -140), (178, -60), (160, 60), (112, 150), (0, 160)], "paint", sides=14, tint=BLUE)
    draw.turned_shape([(177, -72), (184, -66), (182, -26), (174, -20)], "paint", sides=14, tint=BROWN, sharp=(1, 2))
    draw.block((0, -46, 180), (66, 56, 18), "paint", tint=YELLOW, chamfer=6)


def gnome_head():
    # The hat leaves no shade on the face.
    clear = {"way": OWN}
    draw.ball((0, 0, 0), (118, 112, 108), "paint", tint=SKIN, sides=12, rings=8, **clear)
    grid = np.array([[(math.sin(angle) * wide, y, math.cos(angle) * deep + 14) for angle in np.linspace(-1.5, 1.5, 7)] for wide, deep, y in ((16, 150, -168),
        (88, 146, -96), (128, 122, -24), (124, 104, 24))])
    draw.sheet(grid, "paint", tint=WHITE, **clear)
    draw.ball((0, 6, 122), (34, 30, 30), "paint", tint=(0.99, 0.62, 0.50), sides=8, rings=6, **clear)
    for side in (-1, 1):
        draw.ball((side * 44, 40, 102), (13, 19, 9), "paint", tint=NAVY, sides=6, rings=4, **clear)
        draw.ball((side * 46, -24, 122), (52, 22, 24), "paint", tint=WHITE, axes=rolled(side * -16), sides=8, rings=4, **clear)


def gnome_hat():
    draw.turned_shape([(0, -112), (142, -108), (150, -90), (124, -44), (78, 50), (26, 142), (0, 158)], "paint", sides=14, tint=RED, sharp=(1,))


def arm(side):
    draw.tube([(-side * 52, 66, -20), (side * 20, 4, 4), (0, -46, 62)], [52, 48, 38], "paint", sides=8, tint=BLUE)
    draw.ball((-side * 4, -62, 82), 42, "paint", tint=SKIN, sides=8, rings=6)


def garden_gnome():
    return Kind(
        pieces=(
            ((-80, 58, 26), boot), ((80, 58, 26), boot), ((0, 240, 0), gnome_body), ((-176, 300, 24), partial(arm, -1)), ((176, 300, 24), partial(arm, 1)),
            ((0, 452, 14), gnome_head), ((0, 632, 4), gnome_hat),
        ),
        height=790, radius=190, volumes=(capsule(0, 760, 185),),
    )


@dataclass(frozen=True)
class Crate:
    """A wooden crate, whose sides and half lids are its pieces."""

    wide: float
    tall: float
    # Boards one over the other on a side, and side by side on half of the lid.
    boards: int
    lid_boards: int
    has_braces: bool
    # Draws what is painted on a side that looks along Z.
    drawing: Callable

    def side(self, turn, half):
        """The boards of a side with what holds them."""
        with moved((0, 0, 0), turn):
            high = self.tall / self.boards
            for index in range(self.boards):
                draw.block((0, (index + 0.5) * high - self.tall / 2, 0), (2 * half, high - 16, 34), "wood",
                    tint=np.array(PINE) * (1.0, 0.94, 1.03, 0.97)[index], chamfer=9)
            for side in (-1, 1):
                draw.block((side * (half - 44), 0, 26), (74, self.tall, 26), "wood", tint=np.array(PINE) * 0.92, chamfer=9)
            if self.has_braces:
                for side in (-1, 1):
                    draw.block((0, side * (self.tall / 2 - 40), 26), (2 * half - 166, 66, 26), "wood", tint=np.array(PINE) * 0.92, chamfer=9)

    def lid(self, side):
        """Half of the lid, with half of the board that holds it."""
        half, count = self.wide / 2, self.lid_boards
        for index in range(count):
            at = (index + 0.5) / count - 0.5
            draw.block((at * half * 0.98, 0, 0), (half / count - 10, 34, self.wide + 20), "wood", tint=np.array(PINE) * (1.0 + at * 0.12), chamfer=9)
        draw.block((0, 24, side * self.wide * 0.2), (half - 12, 22, 60), "wood", tint=np.array(PINE) * 0.90, chamfer=8)

    def kind(self):
        away, middle, top = self.wide / 2 - 20, self.tall / 2, self.tall + 17
        pieces = (
            ((0, middle, away), partial(self.side, 0, away + 18)), ((0, middle, -away), partial(self.side, 180, away + 18)),
            ((away, middle, 0), partial(self.side, 90, away - 18)), ((-away, middle, 0), partial(self.side, 270, away - 18)),
            ((-self.wide / 4, top, 0), partial(self.lid, -1)), ((self.wide / 4, top, 0), partial(self.lid, 1)),
        )

        def whole():
            for place, make in pieces:
                with moved(place):
                    make()
            for turn in (0, 90, 180, 270):
                with moved((0, middle, 0), turn), moved((0, 0, away + 17)):
                    self.drawing()

        half = self.wide / 2 + 8
        return Kind(
            pieces=pieces, height=top + 40, radius=self.wide * 0.65, whole=whole, volumes=(box((0, top / 2 + 8, 0), (half, top / 2 + 8, half)),),
            platforms=(0,),
        )


def apple():
    """An apple with its leaf."""
    outline = np.array([(0, 62), (44, 84), (96, 66), (112, 6), (84, -70), (36, -104), (0, -94), (-36, -104), (-84, -70), (-112, 6), (-96, 66), (-44, 84)],
        dtype=float)
    mark(outline, (0, -16, 0), (0, 0, 1), RED)
    mark([(4, 70), (30, 112), (92, 126), (64, 84)], (0, -16, 0), (0, 0, 1), GREEN)


def wooden_crate():
    return Crate(wide=460, tall=400, boards=3, lid_boards=2, has_braces=False, drawing=partial(mark, MARKS["star"] * 1.35, (0, 0, 0), (0, 0, 1), RED)).kind()


def big_crate():
    return Crate(wide=690, tall=590, boards=4, lid_boards=3, has_braces=True, drawing=apple).kind()


KINDS = {
    "big_crate": big_crate, "block_tower": block_tower, "football": football, "flower_pot": flower_pot, "garden_gnome": garden_gnome,
    "sand_bucket": sand_bucket,
    "sand_castle": sand_castle, "toy_blocks": toy_blocks, "toy_truck": toy_truck, "watering_can": watering_can, "wooden_crate": wooden_crate,
}


def make_shade(radius):
    """The soft shade on the ground, seen from above."""
    half = radius * SHADE_WIDTH
    points = np.array([(-half, 0, half), (half, 0, half), (half, 0, -half), (-half, 0, -half)])
    draw.add(points, [(0, 1, 2, 3)], [(0, 0), (1, 0), (1, 1), (0, 1)], "shade", way=OWN)


def make_kinds(step, up):
    """Everything that can be broken, whole on the ground then in pieces at the height `up`, each thing being `step` away from the last one.

    Returns the kinds, and the names of the things in the order the file keeps them.
    """
    kinds, names = {name: make() for name, make in KINDS.items()}, []

    def make(name, content, height=0.0):
        with thing(name, (step * len(names), height, 0)):
            content()
        names.append(name)

    for name, kind in kinds.items():
        def whole(kind=kind):
            for place, part in kind.pieces:
                with moved(place):
                    part()

        make(name, kind.whole or whole)
        make(f"{name}_shade", partial(make_shade, kind.radius))
        for number, (_, part) in enumerate(kind.pieces):
            make(f"{name}_{number}", part, up)
    return kinds, names
