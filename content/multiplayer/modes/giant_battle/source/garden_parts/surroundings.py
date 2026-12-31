"""What closes the garden: the fence, the hedges, the houses beyond them and the sky."""
import math

import numpy as np

from . import shapes as draw
from .greenery import endless, hedge, make_neighbours
from .making import OWN, SKY, collection, moved, thing
from .pictures import RANDOM

# The sky goes with the camera, which sees up to 40000.
SKY_RADIUS = 38500.0
FENCE, HEDGE = 15560.0, 14950.0
FENCE_HEIGHT = 5400.0
FENCE_TINT, POST_TINT = (0.80, 0.62, 0.46), (0.70, 0.54, 0.40)
# Outline of what stops the units, the garden being on the left, and what is drawn along each side.
FENCED = (
    ((-FENCE, -15300), (-FENCE, -9500)), ((-FENCE, 8400), (-FENCE, FENCE)), ((-FENCE, FENCE), (-4800, FENCE)),
    ((9200, FENCE), (FENCE, FENCE)), ((FENCE, FENCE), (FENCE, 9100)), ((FENCE, -600), (FENCE, -15300)),
)
HEDGED = (
    ((-HEDGE, -9700), (-HEDGE, 8600), 5700), ((-5000, HEDGE), (9400, HEDGE), 5000), ((HEDGE, 9300), (HEDGE, -800), 6100),
)
OUTLINE = (
    (-FENCE, -15400), (-FENCE, -9600), (-HEDGE, -9600), (-HEDGE, 8500), (-FENCE, 8500), (-FENCE, FENCE), (-4900, FENCE), (-4900, HEDGE),
    (9300, HEDGE), (9300, FENCE), (FENCE, FENCE), (FENCE, 9200), (HEDGE, 9200), (HEDGE, -700), (FENCE, -700), (FENCE, -15400),
)


def fence(start, end):
    """Boards that overlap, with posts and pointed tops, seen from the garden only."""
    start, end = np.asarray(start, dtype=float), np.asarray(end, dtype=float)
    length = np.linalg.norm(end - start)
    ahead = (end - start) / length
    # The garden is on the left, and the boards are laid from the right for one who looks at them.
    with moved((end[0], 0, end[1]), axes=np.stack([(-ahead[0], 0, -ahead[1]), (0, 1, 0), (ahead[1], 0, -ahead[0])], axis=1)):
        count = max(1, round(length / 330))
        step = length / count
        for index in range(count):
            is_front = index % 2 == 0
            left, wide = index * step - 26, step + 52
            tall = FENCE_HEIGHT + RANDOM.normal(0, 18)
            z = 70 if is_front else 20
            tint = np.array(FENCE_TINT) * (0.88 + 0.06 * int(RANDOM.integers(0, 4)))
            shift = RANDOM.random(2)
            draw.patch((left, 0, z), (wide, 0, 0), (0, tall, 0), "wood", tint=tint, cut=1350, shift=shift)
            low = np.array([[left, tall, z], [left + wide, tall, z], [left + wide * 0.72, tall + 120, z], [left + wide * 0.28, tall + 120, z]])
            draw.add(low, [(0, 1, 2, 3)], low[:, :2] / draw.scale_of("wood") + shift, "wood", tint)
            if is_front:
                draw.patch((left, 0, 20), (0, 0, 50), (0, tall, 0), "wood", tint=tint * 0.5, cut=1350)
                draw.patch((left + wide, 0, 70), (0, 0, -50), (0, tall, 0), "wood", tint=tint * 0.5, cut=1350)
        for index in range(round(length / 3000) + 1):
            x = length * index / max(1, round(length / 3000))
            draw.block((x, FENCE_HEIGHT / 2 + 60, 110), (270, FENCE_HEIGHT + 120, 200), "wood", tint=POST_TINT, chamfer=26, cut=1300, skip=("-y", "-z"))
            draw.block((x, FENCE_HEIGHT + 160, 110), (350, 90, 280), "wood", tint=POST_TINT, chamfer=30, skip=("-y",))
        draw.block((length / 2, 420, 115), (length, 230, 60), "wood", tint=POST_TINT, cut=1500, skip=("-z",))
        draw.block((length / 2, 4650, 115), (length, 230, 60), "wood", tint=POST_TINT, cut=1500, skip=("-z",))


def make_sides():
    """The fence, the hedges, and the walls that nothing goes over."""
    with thing("fence"):
        for start, end in FENCED:
            fence(start, end)
        for start, end in zip(OUTLINE, OUTLINE[1:]):
            endless(start, end)
    with thing("hedges", piece="fence"):
        for start, end, height in HEDGED:
            hedge(start, end, height)


def neighbour(place, turn, half, eave, ridge, wall, roof):
    """A house in another garden."""
    wide, deep = half
    with moved((place[0], 0, place[1]), turn):
        draw.patch((-wide, 0, deep), (wide * 2, 0, 0), (0, eave, 0), "plaster", tint=wall, cut=3000)
        for side in (-1, 1):
            start, across = (side * wide, 0, deep * side), (0, 0, -2 * deep * side)
            draw.patch(start, across, (0, eave, 0), "plaster", tint=wall, cut=3000)
            gable = np.array([(side * wide, eave, deep * side), (side * wide, eave, -deep * side), (side * wide, ridge, 0)])
            draw.add(gable, [(0, 1, 2)], gable[:, 1:] / 2600, "plaster", wall)
        edge, over = 500, (ridge - eave) / deep * 500
        slope = np.array([[(x, eave - over, deep + edge) for x in np.linspace(-wide - 400, wide + 400, 5)],
            [(x, ridge, 0) for x in np.linspace(-wide - 400, wide + 400, 5)]])
        draw.sheet(slope, "roof_tiles", tint=roof, smooth=False)
        draw.block((wide * 0.5, ridge + 300, -deep * 0.2), (1100, 2600, 900), "brick")
        for x in (-wide * 0.55, wide * 0.05, wide * 0.6):
            draw.patch((x - 750, eave * 0.62, deep + 30), (1500, 0, 0), (0, 2200, 0), "panes", fit=((0.02, 0.02), (0.98, 0.98)))
            draw.block((x, eave * 0.62 - 70, deep + 90), (1900, 140, 240), "stone")


def make_far_ground():
    """The grass of the other gardens, which shows from the highest places."""
    inside, outside, level = 15600.0, 25000.0, -40.0
    with thing("far_ground", piece="neighbours"):
        for turn in (0, 90, 180, 270):
            with moved((0, level, 0), turn):
                corners = np.array([(-outside, 0, outside), (outside, 0, outside), (inside, 0, inside), (-inside, 0, inside)])
                draw.add(corners, [(0, 1, 2, 3)], corners[:, ::2] / 5000, "paint", (0.38, 0.70, 0.30), way=OWN)


def make_houses():
    with thing("houses", piece="neighbours"):
        neighbour((-3000, 21500), 180, (5200, 3000), 8600, 13500, (0.96, 0.88, 0.74), (0.56, 0.36, 0.32))
        neighbour((-21500, -2600), 90, (4600, 2800), 8200, 12800, (0.92, 0.94, 0.95), (0.44, 0.47, 0.54))
        neighbour((21600, 4600), -90, (4800, 2800), 8800, 13600, (0.98, 0.84, 0.70), (0.62, 0.34, 0.27))


def make_sky():
    """A dome with clouds, and the line of the trees and houses that are far away."""
    rows, columns = 11, 40
    up = np.array([-0.30, -0.02, 0.0, 0.08, 0.17, 0.28, 0.40, 0.53, 0.67, 0.83, 1.0]) * math.pi / 2
    turn = np.linspace(0, 2 * math.pi, columns + 1)
    grid_up, grid_turn = np.meshgrid(up, turn, indexing="ij")
    points = np.stack([np.cos(grid_up) * np.sin(grid_turn), np.sin(grid_up), np.cos(grid_up) * np.cos(grid_turn)], axis=-1) * SKY_RADIUS
    places = np.stack([grid_turn / math.pi, np.clip(grid_up / (math.pi / 2), 0.004, 0.996)], axis=-1)
    with thing("sky"):
        # Both are seen from inside.
        # What is under the line of the trees is green, for those who look from above the fence.
        tints = np.where(points.reshape(-1, 3)[:, 1:2] < -400, (0.38, 0.74, 0.42), (1.0, 1.0, 1.0))
        draw.add(points.reshape(-1, 3), draw.grid_faces(rows, columns + 1)[:, ::-1], places, "sky", tint=tints, smooth=True, way=OWN)
        line = np.stack([np.sin(turn), np.zeros(columns + 1), np.cos(turn)], axis=1) * SKY_RADIUS * 0.97
        points = np.stack([line + [0, -1500.0, 0], line + [0, 5200.0, 0]])
        places = np.stack([np.stack([turn / math.pi, np.full(columns + 1, at)], axis=1) for at in (0.004, 0.996)])
        draw.add(points.reshape(-1, 3), draw.grid_faces(2, columns + 1)[:, ::-1], places, "horizon", way=OWN)
    for one in [one for one in collection("seen").objects if one.name.startswith("sky")]:
        collection("seen").objects.unlink(one)
        collection(SKY).objects.link(one)


def make_surroundings():
    make_sides()
    make_neighbours()
    make_houses()
    make_far_ground()
    make_sky()
