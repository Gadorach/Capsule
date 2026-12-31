"""The big tree in a corner of the garden, the way around its trunk and the house among its leaves."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .greenery import crown
from .lawn import TREE, height
from .making import moved, thing
from .pictures import RANDOM, noise
from .space import circle

BARK, PINE = (0.98, 0.86, 0.72), (0.96, 0.78, 0.54)
TRUNK, INNER, OUTER = 1080.0, 1180.0, 2080.0
DECK = 4300.0
# Sides of the floor of the house, from the middle of the trunk.
LEFT, RIGHT, NEAR, FAR = -3900.0, 2600.0, -2900.0, 2900.0
HUT_RIGHT, HUT_WALL, HUT_RIDGE = -2250.0, 1750.0, 2850.0
STEPS, SLOPE_TURN, FIRST_TURN = 30, 385.0, 205.0
GROUND = float(height(*TREE))


def around(radius, degrees, y):
    """A place around the trunk."""
    return np.array([radius * math.sin(math.radians(degrees)), y, radius * math.cos(math.radians(degrees))])


def make_trunk():
    """The trunk with its roots, whose bark has hollows and swellings."""
    sides, bark = 28, noise(64, 6, 3)
    levels = [(-GROUND - 40, 2150), (-150, 1750), (120, 1420), (500, 1230), (1100, 1130), (2300, TRUNK), (3800, 1040), (5200, 1080), (6600, 1160), (8400, 980)]
    turn = np.linspace(0, 2 * math.pi, sides + 1)
    rows = []
    for number, (y, radius) in enumerate(levels):
        roots = np.maximum(np.cos(turn * 6 + 0.8 + 0.25 * number), -0.2) * max(0.0, 1.0 - max(y, 0) / 900) * 0.30
        ridges = (bark[(number * 7) % 64, (np.arange(sides + 1) % sides) * 2] - 0.5) * 0.10
        radii = radius * (1 + roots + ridges)
        rows.append(np.stack([np.sin(turn) * radii, np.full(sides + 1, y), np.cos(turn) * radii], axis=1))
    draw.sheet(np.array(rows), "bark", tint=BARK, scale=1700)
    for degrees, start, length, rise, radius in ((40, 6300, 3700, 2700, 520), (165, 6500, 3500, 2500, 480), (285, 6200, 3800, 2800, 540),
        (100, 7200, 2400, 2900, 380), (225, 7200, 2200, 3000, 380)):
        path = [around(300, degrees, start), around(length * 0.45, degrees + 7, start + rise * 0.36), around(length, degrees - 4, start + rise)]
        draw.tube(path, [radius, radius * 0.7, radius * 0.25], "bark", sides=9, tint=BARK, has_ends=False)
    stops.solid(circle((0, 0), TRUNK + 60, 12), 60, stops.ENDLESS, has_floor=False)


def lows_of(step):
    """The height at which a plank starts, over the ground."""
    return step * DECK / STEPS


def make_way_up():
    """The planks that turn around the trunk up to the house."""
    rise = DECK / STEPS
    corners = []
    for step in range(STEPS + 1):
        degrees = FIRST_TURN + SLOPE_TURN * step / STEPS
        # The first plank starts at the level of the ground.
        lows = [step * rise if step else float(height(TREE[0] + place[0], TREE[1] + place[2])) - GROUND for place in (around(INNER, degrees, 0),
            around(OUTER, degrees, 0))]
        corners.append((around(INNER - 60, degrees, lows[0]), around(OUTER, degrees, lows[1])))
    for step, ((inner, outer), (next_inner, next_outer)) in enumerate(zip(corners, corners[1:])):
        middle_in, middle_out = (inner + next_inner) / 2, (outer + next_outer) / 2
        across = np.linalg.norm(next_outer - outer)
        way = np.cross(middle_out - middle_in, next_outer - outer)
        way = way if way[1] > 0 else -way
        tint = np.array(PINE) * (0.84 + 0.2 * RANDOM.random())
        draw.beam(middle_in - [0, 34, 0], middle_out - [0, 34, 0], across * 0.86, 64, "wood", up=way, tint=tint, chamfer=12, cut=600)
        stops.floor(inner, outer, next_outer, next_inner)
        if step > 1:
            stops.ceiling(*[corner - [0, 90, 0] for corner in (inner, outer, next_outer, next_inner)])
        if lows_of(step) > DECK - 260:
            # Units do not leave the last planks by their side, under the floor of the house.
            stops.wall(next_outer, outer, outer + [0, 400, 0], next_outer + [0, 400, 0])
        if step % 3 == 1:
            # A stay from the trunk carries every third plank.
            foot = around(TRUNK - 40, FIRST_TURN + SLOPE_TURN * (step + 0.5) / STEPS, middle_out[1] - 820)
            if foot[1] > 100:
                draw.beam(foot, middle_in * 0.25 + middle_out * 0.75 - [0, 70, 0], 90, 90, "wood", tint=np.array(PINE) * 0.8)
    for step in range(2, STEPS, 2):
        outer = corners[step][1]
        draw.beam(outer * [0.985, 1, 0.985], outer * [0.985, 1, 0.985] + [0, 620, 0], 60, 60, "wood", up=(1, 0, 0), tint=PINE)
    rail = np.array([outer * [0.985, 1, 0.985] + [0, 620, 0] for _, outer in corners[2:STEPS - 1]])
    draw.tube(rail, 34, "wood", sides=6, tint=(0.90, 0.78, 0.56))


def make_deck():
    """The floor of the house, with a hole through which the planks arrive."""
    hole, sides = OUTER + 60, 24
    last = FIRST_TURN + SLOPE_TURN - 360

    def closed(degrees):
        """The floor reaches the trunk where the planks end."""
        return (degrees - last) % 360 < 100

    count = 18
    wide = (RIGHT - LEFT) / count
    for index in range(count):
        x = LEFT + (index + 0.5) * wide
        spans = [(NEAR, FAR)]
        if abs(x) < hole:
            half = math.sqrt(hole ** 2 - x ** 2)
            spans = [(NEAR, -half), (half, FAR)]
            # The part of the hole that is closed.
            cut = [z for z in np.linspace(-half, half, 60) if closed(math.degrees(math.atan2(x, z))) and math.hypot(x, z) > TRUNK - 60]
            if cut:
                low, high = min(cut), max(cut)
                spans = [(NEAR, high if low - 80 <= -half else -half), (low if high + 80 >= half else half, FAR)]
                if low - 80 > -half and high + 80 < half:
                    spans.append((low, high))
        tint = np.array(PINE) * (0.82 + 0.22 * RANDOM.random())
        for low, high in spans:
            if high - low > 60:
                draw.block((x, DECK - 40, (low + high) / 2), (wide - 20, 80, high - low), "wood", tint=tint, chamfer=12, cut=800)
    # One of its sides starts where the planks end, at its height.
    turns = last + 360 * np.arange(sides + 1) / sides
    ring = [around(1, degrees, 0) for degrees in turns]
    for index in range(sides):
        middle = (turns[index] + turns[index + 1]) / 2
        inner = TRUNK if closed(middle) else hole
        if 0 < (last - middle) % 360 < 60:
            # The last planks touch the floor of the house.
            inner = OUTER - 10
        edges = [edge_of(ring[index]), edge_of(ring[index + 1])]
        quad = [ring[index] * inner, edges[0], edges[1], ring[index + 1] * inner]
        for corner in ((LEFT, FAR), (RIGHT, FAR), (RIGHT, NEAR), (LEFT, NEAR)):
            degrees = math.degrees(math.atan2(*corner)) % 360
            if (degrees - turns[index]) % 360 < 360 / sides:
                corner = np.array([corner[0], 0, corner[1]])
                stops.floor(*[place + [0, DECK, 0] for place in (edges[0], corner, edges[1])])
                stops.ceiling(*[place + [0, DECK - 80, 0] for place in (edges[0], corner, edges[1])])
        stops.floor(*[place + [0, DECK, 0] for place in quad])
        stops.ceiling(*[place + [0, DECK - 80, 0] for place in quad])
    for z in (NEAR + 260, FAR - 260):
        draw.block(((LEFT + RIGHT) / 2, DECK - 190, z), (RIGHT - LEFT, 220, 160), "wood", tint=np.array(PINE) * 0.86, chamfer=18, cut=900)
        for x in (-2900, 1900):
            draw.beam((x * 0.32, DECK - 2300, z * 0.30), (x, DECK - 280, z), 190, 190, "wood", tint=np.array(PINE) * 0.84, chamfer=20, cut=900)


def edge_of(way):
    """Where a direction from the trunk meets the sides of the floor."""
    x, z = way[0], way[2]
    share = min((RIGHT if x > 0 else LEFT) / x if abs(x) > 1e-9 else 1e9, (FAR if z > 0 else NEAR) / z if abs(z) > 1e-9 else 1e9)
    return np.array([x * share, 0, z * share])


def railing(start, end):
    """A low wall of crossed sticks."""
    start, end = np.asarray(start, dtype=float), np.asarray(end, dtype=float)
    length = np.linalg.norm(end - start)
    count = max(1, round(length / 700))
    for index in range(count + 1):
        place = start + (end - start) * index / count
        draw.block(place + [0, 380, 0], (110, 760, 110), "wood", tint=PINE, chamfer=14, cut=500, skip=("-y",))
    for y in (300, 740):
        draw.beam(start + [0, y, 0], end + [0, y, 0], 70, 90, "wood", tint=PINE, cut=900)
    aside = np.array([end[2] - start[2], 0, start[0] - end[0]]) / length * 55
    ring = [(corner[0], corner[2]) for corner in (start - aside, start + aside, end + aside, end - aside)]
    x, z = np.array(ring).T
    if sum(x * np.roll(z, -1) - np.roll(x, -1) * z) > 0:
        ring = ring[::-1]
    stops.solid(ring, start[1], start[1] + 780)


def make_hut():
    """A small house on the floor, with two ways in, a window and a roof one can climb on."""
    with moved((0, DECK, 0)):
        left, right, near, far = LEFT + 60, HUT_RIGHT, NEAR + 60, FAR - 60
        door, walls = 900.0, []
        # The back has a window, the front two ways in, the sides nothing.
        walls += [((left, far), (left, near), [(0.36, 0.64, 700, 1350)])]
        walls += [((right, near), (right, far), [(0.10, 0.10 + door / (far - near), 0, 1500), (0.90 - door / (far - near), 0.90, 0, 1500)])]
        walls += [((left, near), (right, near), []), ((right, far), (left, far), [])]
        for start, end, holes in walls:
            hut_wall(np.array([start[0], 0, start[1]]), np.array([end[0], 0, end[1]]), holes)
        middle = (left + right) / 2
        for z, way in ((near, -1), (far, 1)):
            for side in (1, -1):
                gable = np.array([(left - 34, HUT_WALL, z + 34 * way * side), (right + 34, HUT_WALL, z + 34 * way * side),
                    (middle, HUT_RIDGE, z + 34 * way * side)])
                gable = gable if way * side > 0 else gable[::-1]
                draw.add(gable, [(0, 1, 2)], gable[:, :2] / draw.scale_of("wood"), "wood", np.array(PINE) * 0.86)
        for side in (-1, 1):
            low, high = np.array([middle + side * ((right - left) / 2 + 260), HUT_WALL - 260, 0.0]), np.array([middle, HUT_RIDGE + 60, 0.0])
            count = 6
            for index in range(count):
                place = low + (high - low) * (index + 0.5) / count
                tint = np.array(((0.32, 0.58, 0.62), (0.40, 0.66, 0.66))[index % 2]) * (0.92 + 0.14 * RANDOM.random())
                draw.beam(place - [0, 0, far + 280], place + [0, 0, far + 280], np.linalg.norm(high - low) / count + 26, 56, "wood",
                    up=np.array([side * (HUT_RIDGE + 320 - HUT_WALL), (right - left) / 2 + 260, 0]), tint=tint, chamfer=10, cut=900)
            corners = [low + [0, 30, far + 280], low + [0, 30, -far - 280], high + [0, 30, -far - 280], high + [0, 30, far + 280]]
            stops.floor(*corners)
            stops.ceiling(*[corner - [0, 90, 0] for corner in corners])
        stops.box_volume((left - 250, HUT_WALL - 200, near - 280), (right + 250, HUT_RIDGE, far + 280))
        stops.box_volume((left, 0, near), (right, HUT_WALL, far))


def hut_wall(start, end, holes):
    """A wall of upright boards seen from both sides, whose holes are shares of its length and heights."""
    length = np.linalg.norm(end - start)
    ahead = (end - start) / length
    count = round(length / 260)
    for index in range(count):
        low, high = index / count, (index + 1) / count
        spans = [(0.0, HUT_WALL)]
        for first, last, bottom, top in holes:
            if first < (low + high) / 2 < last:
                spans = [(0.0, float(bottom)), (float(top), HUT_WALL)]
        tint = np.array(PINE) * (0.76 + 0.28 * RANDOM.random())
        for bottom, top in spans:
            if top - bottom > 20:
                middle = start + ahead * length * (low + high) / 2 + [0, (bottom + top) / 2, 0]
                draw.block(middle, (length / count - 12, top - bottom, 60), "wood", axes=np.stack([ahead, (0, 1, 0), np.cross(ahead, (0, 1, 0))], axis=1),
                    tint=tint, cut=900)
    edges = [0.0]
    for first, last, bottom, _ in holes:
        if bottom == 0:
            edges += [first, last]
    edges.append(1.0)
    for first, last in zip(edges[::2], edges[1::2]):
        low, high = start + ahead * length * first, start + ahead * length * last
        side = np.array([ahead[2], 0, -ahead[0]]) * 45
        ring = [(corner[0], corner[2]) for corner in (low - side, high - side, high + side, low + side)]
        x, z = np.array(ring).T
        if sum(x * np.roll(z, -1) - np.roll(x, -1) * z) > 0:
            ring = ring[::-1]
        stops.solid(ring, 0, HUT_WALL, has_floor=False)


def make_lantern(x, y, z):
    draw.turned_shape([(60, 0), (110, 20), (120, 300), (150, 310), (30, 420), (0, 430)], "gloss", middle=(x, y, z), sides=10,
        tint=[(0.2, 0.2, 0.2), (1.0, 0.88, 0.5), (1.0, 0.88, 0.5), (0.2, 0.2, 0.2), (0.2, 0.2, 0.2), (0.2, 0.2, 0.2)], sharp=(1, 2, 3))


def make_tree():
    base = (TREE[0], GROUND, TREE[1])
    with thing("trunk", base):
        make_trunk()
        stops.column_volume((0, 0), TRUNK, 0, 7000)
    with thing("way_up", base):
        make_way_up()
        stops.column_volume((0, 0), OUTER, 0, DECK - 200)
    with thing("tree_house", base):
        make_deck()
        make_hut()
        # The rails leave the way free to the bridge, on the right.
        railing((HUT_RIGHT + 260, DECK, FAR - 70), (RIGHT - 70, DECK, FAR - 70))
        railing((HUT_RIGHT + 260, DECK, NEAR + 70), (RIGHT - 70, DECK, NEAR + 70))
        railing((RIGHT - 70, DECK, NEAR + 70), (RIGHT - 70, DECK, -620))
        railing((RIGHT - 70, DECK, 620), (RIGHT - 70, DECK, FAR - 70))
        make_lantern(1500, DECK + 2700, 1500)
        draw.tube([(1500, DECK + 3120, 1500), (1450, DECK + 5200, 1450)], 14, "wood", sides=5)
        stops.box_volume((LEFT, DECK - 300, NEAR), (RIGHT, DECK, FAR))
    with thing("crown", (TREE[0], 0, TREE[1])):
        crown((0, 10500, 0), 5700, flat=0.66, lumps=22, leaves=46, above=-0.40)
        stops.column_volume((0, 0), 5700, 7600, 14500)
