"""The terrace along the house: its slabs, the table under its parasol, two chairs and the pots."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .greenery import ball_of_ways, bush
from .lawn import HALF, TERRACE
from .making import OWN, moved, thing
from .pictures import RANDOM
from .space import circle, rolled, tilted, turned

TOP = 240.0
# Width of the slope between the terrace and the lawn.
SLOPE = 330.0
WALL = -15300.0
TEAK, TERRACOTTA, CORAL, CREAM = (0.93, 0.72, 0.52), (0.86, 0.47, 0.30), (0.93, 0.36, 0.28), (0.98, 0.94, 0.84)
TEAL, BLACK, STEEL, GLASS = (0.16, 0.52, 0.56), (0.13, 0.13, 0.14), (0.80, 0.82, 0.85), (0.72, 0.90, 0.92)
TABLE = (-9200.0, -12500.0)
TABLE_HALF, TABLE_TOP = (2400.0, 1350.0), 2250.0
SEAT, SEAT_HALF, BACK = 1350.0, 660.0, 2750.0
PARASOL_RADIUS, PARASOL_RIM, PARASOL_TOP = 2850.0, 5600.0, 6900.0


def make_slabs():
    """The ground of the terrace, and the slope that goes down to the grass on its two free sides."""
    _, right, _, far = TERRACE
    inner_right, inner_far = right - SLOPE, far - SLOPE
    with thing("terrace_ground", piece="ground"):
        flat = [(-HALF, TOP, inner_far), (inner_right, TOP, inner_far), (inner_right, TOP, -HALF), (-HALF, TOP, -HALF)]
        draw.ground(flat, [(0, 1, 2, 3)], "paving")
        stops.floor(*flat)
        for slope in (
            [(-HALF, 0, far), (right, 0, far), (inner_right, TOP, inner_far), (-HALF, TOP, inner_far)],
            [(right, 0, far), (right, 0, -HALF), (inner_right, TOP, -HALF), (inner_right, TOP, inner_far)],
        ):
            draw.ground(slope, [(0, 1, 2, 3)], "path_stone", tint=(0.90, 0.86, 0.80), smooth=False)
            stops.floor(*slope)


def leg(middle, half, low, high, tint=TEAK):
    """A square leg."""
    draw.block((middle[0], (low + high) / 2, middle[1]), (half * 2, high - low, half * 2), "wood", tint=tint, chamfer=14, cut=700, skip=("-y",))
    stops.box(middle, (half, half), low, high, has_floor=False)


def make_table():
    """The table, whose boards are a place to fight on."""
    with thing("table", (TABLE[0], TOP, TABLE[1])):
        long, wide = TABLE_HALF
        count = 7
        for index in range(count):
            z = -wide + (index + 0.5) * 2 * wide / count
            draw.block((0, TABLE_TOP - 60, z), (long * 2, 120, 2 * wide / count - 26), "wood", tint=TEAK, chamfer=16, cut=600)
        for side in (-1, 1):
            draw.block((0, TABLE_TOP - 235, side * (wide - 260)), (long * 2 - 620, 230, 70), "wood", tint=TEAK, cut=700)
            draw.block((side * (long - 300), TABLE_TOP - 235, 0), (70, 230, wide * 2 - 560), "wood", tint=TEAK, cut=700)
            for end in (-1, 1):
                leg((side * (long - 300), end * (wide - 260)), 105, 0, TABLE_TOP - 120)
        stops.box((0, 0), TABLE_HALF, TABLE_TOP - 120, TABLE_TOP, has_ceiling=True)
        stops.box_volume((-long, TABLE_TOP - 340, -wide), (long, TABLE_TOP, wide))


def make_meal():
    """What is left on the table: a jug, half a watermelon and an open book."""
    with thing("meal", (TABLE[0], TOP + TABLE_TOP, TABLE[1])):
        with moved((-1250, 0, 380)):
            # A jug of orange juice.
            draw.turned_shape([(250, 0), (330, 40), (360, 260), (330, 560), (235, 760), (225, 860), (262, 930)], "gloss", sides=18, tint=[
                (0.96, 0.60, 0.16), (0.98, 0.62, 0.14), (0.99, 0.64, 0.14), (0.99, 0.66, 0.18), GLASS, GLASS, (0.86, 0.97, 0.98)])
            draw.turned_shape([(262, 930), (245, 925), (210, 740), (0, 720)], "paint", sides=18, tint=(0.99, 0.70, 0.26))
            handle = [(math.cos(angle) * 210 + 315, 500 + math.sin(angle) * 260, 0) for angle in np.linspace(-1.35, 1.35, 9)]
            draw.tube(handle, 38, "gloss", sides=7, tint=GLASS)
            stops.solid(circle((0, 0), 350, 8), 0, 930)
        with moved((650, 0, 250), 20):
            # Half a watermelon on its plate, and two slices.
            draw.turned_shape([(520, 0), (700, 26), (980, 92), (1010, 110), (960, 108), (690, 44), (0, 40)], "gloss", sides=26, tint=(0.95, 0.96, 0.98))
            dome = [(0, 45)] + [(math.sin(angle) * 560, 600 - math.cos(angle) * 555) for angle in np.linspace(0.25, 1.52, 8)]
            greens = [(0.18, 0.44, 0.16) if index % 2 else (0.30, 0.58, 0.22) for index in range(9)]
            draw.turned_shape(dome, "gloss", sides=22, tint=greens)
            draw.turned_shape([(558, 600), (520, 606), (505, 606), (0, 612)], "paint", sides=22,
                tint=[(0.80, 0.90, 0.62), (0.94, 0.95, 0.80), (0.95, 0.30, 0.28), (0.92, 0.22, 0.24)], sharp=(2,))
            for ring, number in ((180, 7), (360, 12)):
                for angle in 2 * np.pi * np.arange(number) / number:
                    draw.ball((math.sin(angle) * ring, 611, math.cos(angle) * ring), (14, 7, 24), "gloss", tint=(0.13, 0.08, 0.06), sides=6, rings=4,
                        axes=turned(math.degrees(angle)))
            stops.solid(circle((0, 0), 560, 8), 0, 606)
        make_book()


def make_book():
    """An open book lying on its pages, which makes a low roof."""
    with moved((-1350, 0, -640), -24):
        for side in (-1, 1):
            turn = rolled(-side * 15)
            draw.block((side * 330, 118, 0), (680, 34, 960), "paint", axes=turn, tint=TEAL, chamfer=8)
            draw.block((side * 320, 82, 0), (640, 46, 920), "paint", axes=turn, tint=CREAM)
            stops.floor((0, 215, -480), (0, 215, 480), (side * 660, 38, 480), (side * 660, 38, -480))
        draw.block((330, 140, -120), (360, 6, 260), "paint", axes=rolled(-15), tint=(0.98, 0.82, 0.30))


def chair(place, turn, tint=TEAK, cushion=None):
    """A chair whose back is behind the way it looks, along Z."""
    with thing(f"chair_{place[0]:.0f}", (place[0], TOP, place[1]), turn, piece="chairs"):
        half = SEAT_HALF
        for index in range(6):
            z = -half + (index + 0.5) * 2 * half / 6
            draw.block((0, SEAT - 35, z), (half * 2, 70, 2 * half / 6 - 24), "wood", tint=tint, chamfer=10)
        for side in (-1, 1):
            draw.block((side * (half - 60), SEAT - 125, 0), (60, 110, half * 2 - 60), "wood", tint=tint)
            leg((side * (half - 60), half - 90), 55, 0, SEAT - 70, tint)
            draw.beam((side * (half - 60), 0, -half + 90), (side * (half - 60), BACK, -half - 160), 110, 110, "wood", up=(1, 0, 0), tint=tint, chamfer=12)
            stops.box((side * (half - 60), -half + 60), (60, 70), 0, SEAT, has_floor=False)
        for index in range(4):
            y = SEAT + 330 + index * 320
            draw.block((0, y, -half + 55 - (y / BACK) * 235), (half * 2 - 170, 210, 46), "wood", axes=tilted(-5), tint=tint, chamfer=10)
        stops.box((0, 0), (half, half), SEAT - 70, SEAT, has_ceiling=True)
        stops.box((0, -half - 70), (half, 70), SEAT, BACK, has_ceiling=False)
        if cushion:
            draw.ball((0, SEAT + 30, 20), (half * 0.90, 95, half * 0.88), "fabric", tint=cushion, sides=20, rings=8)
        stops.box_volume((-half, SEAT - 180, -half - 200), (half, SEAT, half))
        stops.box_volume((-half, SEAT, -half - 260), (half, BACK, -half + 40))


def plank(start, end, half, tint=(0.90, 0.78, 0.60)):
    """A board someone left as a slope, which units walk on."""
    start, end = np.asarray(start, dtype=float), np.asarray(end, dtype=float)
    drop = np.array([0.0, 32.0, 0.0])
    draw.beam(start - drop, end - drop, half * 2, 64, "wood", tint=tint, chamfer=10, cut=2500)
    count = int(np.linalg.norm(end - start) / 330)
    for index in range(1, count):
        middle = start + (end - start) * index / count
        ahead = (end - start) / np.linalg.norm(end - start)
        draw.beam(middle - np.array([ahead[2], 0, -ahead[0]]) * half * 0.86, middle + np.array([ahead[2], 0, -ahead[0]]) * half * 0.86, 46, 30, "wood",
            up=np.cross(np.cross(ahead, (0, 1, 0)), ahead), tint=tint)
    stops.ramp(start, end, half, 64)


def make_seats():
    """The two chairs, one of which leads to the table with boards."""
    x, z = TABLE
    chair((x - 3300, z + 100), 84, cushion=CORAL)
    chair((x + 3500, z - 60), -90, cushion=CREAM)
    with thing("boards", (0, TOP, 0), piece="chairs"):
        edge = x + TABLE_HALF[0]
        plank((x + 3800, SEAT + 2, z + 180), (edge - 8, TABLE_TOP + 4, z + 180), 240)
        plank((x + 3800, 0, z + 2400), (x + 3800, SEAT + 4, z + 592), 260)


def make_parasol():
    """The parasol over the table, whose cloth is a wide roof."""
    with thing("parasol", (TABLE[0], TOP, TABLE[1])):
        draw.turned_shape([(760, 0), (780, 40), (760, 170), (180, 230), (150, 420), (0, 430)], "stone", sides=20, tint=(0.80, 0.80, 0.80))
        draw.turned_shape([(72, 200), (72, 1200), (72, TABLE_TOP), (72, 4200), (72, PARASOL_TOP - 60)], "wood", sides=10, tint=(0.98, 0.86, 0.68))
        draw.ball((0, PARASOL_TOP + 40, 0), 110, "gloss", tint=(0.98, 0.86, 0.68), sides=12, rings=8)
        stops.solid(circle((0, 0), 760, 8), 0, 200)
        stops.solid(circle((0, 0), 80, 6), 200, PARASOL_RIM + 500, has_floor=False)
        ribs = 8
        angles = 2 * math.pi * (np.arange(ribs) + 0.5) / ribs
        steps = np.linspace(0, 1, 7)
        for index, angle in enumerate(angles):
            tint = CORAL if index % 2 else CREAM
            after = angle + 2 * math.pi / ribs
            for is_under in (False, True):
                rows = []
                for share in steps:
                    # The cloth hangs a little between its ribs.
                    ends = [np.array([math.sin(one) * share * PARASOL_RADIUS, PARASOL_TOP - (PARASOL_TOP - PARASOL_RIM) * share ** 1.08,
                        math.cos(one) * share * PARASOL_RADIUS]) for one in (angle, after)]
                    row = [ends[0] + (ends[1] - ends[0]) * at - [0, 260 * share * math.sin(math.pi * at) * 0.5, 0] for at in np.linspace(0, 1, 5)]
                    rows.append([place - [0, 22 if is_under else 0, 0] for place in row])
                grid = np.array(rows)
                if is_under:
                    # The sun goes through the cloth.
                    draw.sheet(grid, "paint", tint=tint, way=OWN, light=0.66)
                else:
                    draw.sheet(grid[::-1], "paint", tint=tint)
            rim = np.array(rows[-1])
            waves = 60 + 50 * np.abs(np.sin(np.linspace(0, math.pi * 4, 5)))
            for side in (1, -1):
                skirt = np.stack([rim - np.array([0, 1, 0]) * (240 + waves)[:, None], rim + [0, 22, 0]])
                draw.sheet(skirt if side > 0 else skirt[:, ::-1], "paint", tint=tint)
            top, first, second = (0, PARASOL_TOP, 0), grid[-1][0], grid[-1][-1]
            stops.floor(top, first, second)
            stops.ceiling((0, PARASOL_TOP - 90, 0), first - [0, 90, 0], second - [0, 90, 0])
            draw.beam((0, PARASOL_TOP - 60, 0), (first[0] * 0.995, first[1] - 30, first[2] * 0.995), 34, 40, "wood", tint=(0.98, 0.86, 0.68))
            inner = first * [0.46, 1, 0.46]
            draw.beam((0, PARASOL_RIM - 500, 0), (inner[0], PARASOL_TOP - (PARASOL_TOP - PARASOL_RIM) * 0.44, inner[2]), 30, 36, "wood",
                tint=(0.98, 0.86, 0.68))
        draw.turned_shape([(100, PARASOL_RIM - 620), (120, PARASOL_RIM - 600), (120, PARASOL_RIM - 440), (100, PARASOL_RIM - 420)], "wood", sides=10,
            tint=(0.98, 0.86, 0.68))
        stops.column_volume((0, 0), PARASOL_RADIUS * 0.92, PARASOL_RIM - 200, PARASOL_TOP)


def pot(name, place, radius, tall, tint=TERRACOTTA, level=TOP):
    """A flower pot full of earth."""
    with thing(name, (place[0], level, place[1]), piece="pots"):
        profile = [(radius * 0.70, 0), (radius * 0.74, 20), (radius * 0.94, tall * 0.80), (radius * 1.04, tall * 0.81), (radius * 1.06, tall * 0.98),
            (radius * 1.0, tall), (radius * 0.90, tall), (radius * 0.88, tall * 0.88)]
        draw.turned_shape(profile, "stone", sides=22, tint=tint, sharp=(2, 5))
        draw.turned_shape([(radius * 0.89, tall * 0.88), (0, tall * 0.92)], "heap", sides=22)
        stops.solid(circle((0, 0), radius * 0.95, 8), 0, tall)
        stops.column_volume((0, 0), radius * 0.9, 0, tall * 0.9)


def make_pots():
    """The plants along the house and at the corners of the terrace."""
    for number, (x, z, radius, tall) in enumerate(((-14500, -14350, 700, 1150), (-4900, -14550, 560, 950), (2700, -14550, 560, 950), (3250, -13000, 660, 1050),
        (-14600, -10700, 660, 1050))):
        pot(f"pot_{number}", (x, z), radius, tall)
        with thing(f"potted_{number}", (x, TOP + tall * 0.9, z), piece="leaves"):
            if number in (0, 3):
                # A small tree cut into a ball.
                draw.tube([(0, 0, 0), (30, 700, 10), (0, 1500, 0)], [80, 66, 60], "bark", sides=8)
                bush((0, 2150, 0), 860, lumps=14)
            elif number == 4:
                draw.cards(np.stack([RANDOM.normal(0, 220, 12), np.zeros(12), RANDOM.normal(0, 220, 12)], axis=1), 760, 1100 + 300 * RANDOM.random(12),
                    "lavender", leans=0.22 * RANDOM.random(12), way=OWN)
            else:
                bush((0, 330, 0), 640, flat=0.7, lumps=9, above=-0.2)
                ways = ball_of_ways(15, 0.05)
                tint = (1.0, 0.56, 0.74) if number == 1 else (1.0, 1.0, 1.0)
                draw.facing_cards(np.array([0, 330, 0]) + ways * [680, 500, 680], ways, 330, "daisy", tints=tint)


def make_terrace():
    make_slabs()
    make_table()
    make_meal()
    make_seats()
    make_parasol()
    make_pots()
