"""What children play on: the tower with its slide along the hedge, the swing and the bridge that comes from the tree."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .lawn import SWING, flat_area
from .making import moved, thing
from .pictures import RANDOM
from .pool import STEEL
from .space import rectangle, tilted, turned
from .terrace import plank

PINE, BLUE, YELLOW, GREEN, RED = (0.98, 0.82, 0.58), (0.20, 0.48, 0.82), (0.99, 0.80, 0.18), (0.36, 0.72, 0.30), (0.93, 0.28, 0.22)
# The tower turns its back to the hedge: its slope goes towards the lawn, and its slide along the hedge.
TOWER, HALF, DECK, POSTS = (-3400.0, 13300.0), 1150.0, 3200.0, 5400.0
# How far the bridge arrives from the middle of the tower, towards the lawn.
BRIDGE_ASIDE = 400.0
ROPE = (0.90, 0.78, 0.56)
# How far the boards of the bridge go over the floor of the tree house.
AT_EDGE = 60.0


def post(x, z, low, high, half=95, tint=PINE):
    """A post that stops the units."""
    draw.block((x, (low + high) / 2, z), (half * 2, high - low, half * 2), "wood", tint=tint, chamfer=20, cut=700, skip=("-y",))
    stops.box((x, z), (half, half), low, high, has_floor=False)


def slope_run(rise, degrees):
    return rise / math.tan(math.radians(degrees))


def make_tower():
    """The tower, whose floor is reached by a slope of planks and left by the slide."""
    with thing("tower", (TOWER[0], 0, TOWER[1]), 180):
        for x in (-1, 1):
            for z in (-1, 1):
                post(x * (HALF - 95), z * (HALF - 95), 0, POSTS)
        count = 8
        for index in range(count):
            draw.block((0, DECK - 40, -HALF + (index + 0.5) * 2 * HALF / count), (2 * HALF + 60, 80, 2 * HALF / count - 18), "wood", tint=PINE, chamfer=12,
                cut=800)
        for side in (-1, 1):
            draw.block((side * (HALF - 95), DECK - 190, 0), (110, 220, 2 * HALF - 380), "wood", tint=PINE, cut=800)
            draw.block((0, DECK - 190, side * (HALF - 95)), (2 * HALF - 380, 220, 110), "wood", tint=PINE, cut=800)
        stops.box((0, 0), (HALF + 30, HALF + 30), DECK - 80, DECK, has_ceiling=True)
        # Low walls close the side that leads nowhere, and what the bridge leaves of its own one.
        low_wall((0, DECK, -HALF + 60), 0, HALF - 100, 6)
        low_wall((HALF - 60, DECK, -HALF + 540), 90, 440, 3)
        make_roof()
        with moved((0, 0, 560)):
            make_slide()
        run = slope_run(DECK, 44)
        plank_slope((0, 0, HALF + run + 40), (0, DECK, HALF + 20), 620)
        # Two bars cross under the floor, on the sides nobody walks through.
        for side in (-1, 1):
            draw.beam((HALF - 60, 500, side * (HALF - 200)), (HALF - 60, DECK - 300, -side * (HALF - 200)), 150, 60, "wood", up=(1, 0, 0), tint=PINE)
        stops.box_volume((-HALF, DECK - 300, -HALF), (HALF, DECK, HALF))
        stops.box_volume((-HALF - 300, POSTS - 200, -HALF - 300), (HALF + 300, POSTS + 1200, HALF + 300))


def low_wall(middle, turn, half, count):
    """A wall of coloured boards, `half` being half of its length."""
    with moved(middle, turn):
        wide = (2 * half - 180) / count
        for index in range(count):
            draw.block(((index + 0.5 - count / 2) * wide, 430, 0), (wide - 14, 860, 60), "paint", tint=(BLUE, YELLOW)[index % 2], chamfer=12, cut=500)
        draw.block((0, 890, 0), (2 * half, 80, 130), "wood", tint=PINE, chamfer=14, cut=700)
        stops.box((0, 0), (half, 60), 0, 930)


def plank_slope(start, end, half):
    """A slope of planks with bars to hold on to, thick enough to hide what is behind it."""
    plank(start, end, half, tint=PINE)
    start, end = np.asarray(start, dtype=float), np.asarray(end, dtype=float)
    for side in (-1, 1):
        lift = np.array([side * (half - 40), 0, 0])
        draw.beam(start + lift + [0, 40, 0], end + lift + [0, 40, 0], 70, 170, "wood", tint=np.array(PINE) * 0.92, chamfer=12, cut=700)


def make_roof():
    """A roof in two colours, on which one can stand."""
    low, top, edge = POSTS - 150, POSTS + 1400, HALF + 380
    corners = [(edge, -edge), (edge, edge), (-edge, edge), (-edge, -edge)]
    for index, (corner, after) in enumerate(zip(corners, corners[1:] + corners[:1])):
        first, second, peak = np.array([corner[0], low, corner[1]]), np.array([after[0], low, after[1]]), np.array([0, top, 0])
        steps = 5
        for step in range(steps):
            one, two = step / steps, (step + 1) / steps
            tint = np.array((GREEN, (0.98, 0.95, 0.86))[step % 2])
            quad = np.array([first + (peak - first) * one, second + (peak - second) * one, second + (peak - second) * two, first + (peak - first) * two])
            for is_under in (False, True):
                part = quad - [0, 40, 0] if is_under else quad
                part = part if (np.cross(part[1] - part[0], part[3] - part[0])[1] > 0) != is_under else part[::-1]
                draw.add(part, [(0, 1, 2, 3)], np.zeros((4, 2)), "paint", tint)
        draw.beam(first, second, 60, 70, "wood", tint=PINE)
        stops.floor(first, second, peak)
        stops.ceiling(first - [0, 90, 0], second - [0, 90, 0], peak - [0, 90, 0])
    draw.ball((0, top + 90, 0), 150, "gloss", tint=RED, sides=14, rings=8)


def make_slide():
    """The slide, which goes down towards the lawn."""
    run = slope_run(DECK - 260, 31)
    start = -HALF - 20
    path = [(start + 60, DECK + 4), (start - 260, DECK - 60)]
    path += [(start - 260 - run * share, DECK - 60 - (DECK - 360) * share) for share in np.linspace(0.08, 0.95, 25)]
    path += [(start - 260 - run - 60, 230), (start - 260 - run - 700, 200)]
    path = np.array(path)
    profile = [(-560, 330), (-500, 340), (-470, 60), (-380, 0), (-190, 0), (0, 0), (190, 0), (380, 0), (470, 60), (500, 340), (560, 330)]
    grid = np.array([[(x, y + lift, z) for x, y in path] for z, lift in profile])
    draw.sheet(grid, "gloss", tint=RED)
    outside = [(-560, 330), (-540, -60), (540, -60), (560, 330)]
    grid = np.array([[(x, y + lift, z) for x, y in path] for z, lift in outside])
    draw.sheet(grid[:, ::-1], "gloss", tint=np.array(RED) * 0.9, smooth=False)
    end = path[-1]
    draw.block((end[0] + 4, end[1] - 30, 0), (20, 60, 1080), "gloss", tint=RED)
    draw.block((end[0] + 500, 70, 0), (300, 160, 900), "gloss", tint=YELLOW, chamfer=20)
    middle = path[12]
    for side in (-1, 1):
        draw.beam((middle[0], 0, side * 420), (middle[0], middle[1] - 60, side * 420), 110, 110, "metal", up=(1, 0, 0), tint=STEEL)
        stops.box((middle[0], side * 420), (60, 60), 0, middle[1] - 60, has_floor=False)
    keys = [path[0], path[1], path[-2], path[-1]]
    for (x, y), (next_x, next_y) in zip(keys, keys[1:]):
        stops.floor((x, y, -480), (x, y, 480), (next_x, next_y, 480), (next_x, next_y, -480))
        stops.ceiling((x, y - 70, -540), (x, y - 70, 540), (next_x, next_y - 70, 540), (next_x, next_y - 70, -540))
        for side in (-1, 1):
            ring = [(x, y - 70, side * 540), (next_x, next_y - 70, side * 540), (next_x, next_y + 180, side * 540), (x, y + 180, side * 540)]
            stops.wall(*(ring if side < 0 else ring[::-1]))
    stops.passage((*path[1], 0), (*path[0], 0), 480)
    # The last step goes down to the ground.
    x, y = path[-1]
    stops.floor((x, y, -480), (x, y, 480), (x - 330, 0, 480), (x - 330, 0, -480))


def make_swing():
    """The swing, whose two seats hang above the ground."""
    with thing("swing", ((SWING[0] + SWING[1]) / 2, 0, (SWING[2] + SWING[3]) / 2), 90):
        top, half = 6100, 2300
        draw.beam((-half - 350, top, 0), (half + 350, top, 0), 230, 230, "wood", tint=PINE, chamfer=30, cut=900)
        for side in (-1, 1):
            for end in (-1, 1):
                foot = np.array([side * (half + 260), 0, end * 1000.0])
                draw.beam(foot, (side * half, top - 40, end * 70), 190, 190, "wood", up=(1, 0, 0), tint=PINE, chamfer=24, cut=900)
                stops.solid(rectangle((foot[0], foot[2] * 0.92), (110, 130)), 0, 1500, has_floor=False)
            draw.beam((side * (half + 180), 2300, -620), (side * (half + 180), 2300, 620), 150, 110, "wood", tint=PINE, chamfer=16)
        for x, angle, tint in ((-1150, 9, BLUE), (1150, -5, YELLOW)):
            with moved((x, top, 0), axes=tilted(angle)):
                for side in (-1, 1):
                    draw.tube([(side * 560, -100, 0), (side * 560, -2400, 0), (side * 560, -4760, 0)], 30, "wood", sides=6, tint=ROPE)
                    draw.ball((side * 560, -4800, 0), 62, "wood", tint=ROPE, sides=8, rings=6)
                draw.block((0, -4840, 0), (1350, 70, 520), "paint", tint=tint, chamfer=20, cut=500)
                corners = [(-675, -4800, 260), (675, -4800, 260), (675, -4800, -260), (-675, -4800, -260)]
                stops.floor(*corners)
                stops.ceiling(*[(x_of, -4900, z) for x_of, _, z in corners])
                for first, second in zip(corners, corners[1:] + corners[:1]):
                    stops.wall((first[0], -4900, first[2]), (second[0], -4900, second[2]), second, first)
        stops.box_volume((-half - 300, top - 120, -120), (half + 300, top + 120, 120))


def make_bridge(start, end, sag=220.0, half=430.0):
    """A bridge of ropes and boards that hangs between two places."""
    start, end = np.asarray(start, dtype=float), np.asarray(end, dtype=float)
    ahead = (end - start) * [1, 0, 1]
    length = np.linalg.norm(ahead)
    ahead /= length
    aside = np.array([ahead[2], 0, -ahead[0]])

    def at(share):
        return start + (end - start) * share - np.array([0, sag * 4 * share * (1 - share), 0])

    with thing("bridge"):
        count = int(length / 300)
        for index in range(count):
            middle = at((index + 0.5) / count)
            way = at((index + 1) / count) - at(index / count)
            tint = np.array(PINE) * (0.82 + 0.22 * RANDOM.random())
            turn = turned(RANDOM.normal(0, 1.6))
            draw.beam(middle - turn @ aside * half, middle + turn @ aside * half, 235, 46, "wood",
                up=np.cross(aside, way) * (1 if np.cross(aside, way)[1] > 0 else -1), tint=tint)
        shares = np.linspace(0, 1, 23)
        for side in (-1, 1):
            low = np.array([at(share) + aside * side * (half - 40) - [0, 40, 0] for share in shares])
            high = np.array([at(share) + aside * side * (half + 60) + [0, 700, 0] for share in shares])
            for path, radius in ((low, 34), (high, 38)):
                draw.tube(path, radius, "wood", sides=6, tint=ROPE)
            for index in range(1, 22):
                draw.tube([low[index], high[index]], 20, "wood", sides=5, tint=ROPE, has_ends=False)
        steps = 12
        for index in range(steps):
            low, high = at(index / steps), at((index + 1) / steps)
            if index == 0:
                low = start + ahead * AT_EDGE + [0, 2, 0]
            quad = [low - aside * half, low + aside * half, high + aside * half, high - aside * half]
            stops.floor(*quad)
            stops.ceiling(*[corner - [0, 80, 0] for corner in quad])
        for before, last in ((1 / steps, 0), (1 - 1 / steps, 1)):
            stops.passage(at(before), at(last), half)
        for index in range(steps // 2):
            low, high = at(index * 2 / steps), at((index * 2 + 2) / steps)
            corners = np.array([low - aside * half, low + aside * half, high - aside * half, high + aside * half])
            stops.box_volume((corners[:, 0].min(), corners[:, 1].min() - 80, corners[:, 2].min()),
                (corners[:, 0].max(), corners[:, 1].max(), corners[:, 2].max()))


def make_play():
    flat_area("swing_ground", SWING, 0.0, "sand", tint=(1.0, 0.96, 0.90), border={"material": "path_stone", "tint": (0.86, 0.66, 0.46), "length": 1500.0},
        inset=140)
    make_tower()
    make_swing()
