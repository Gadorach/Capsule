"""The shed in its corner, with the ladder to its roof and the tools around it."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .kennel import boards
from .lawn import SHED, flat_area, on_lawn
from .making import moved, thing
from .pictures import RANDOM
from .space import rolled

LEFT, RIGHT, NEAR, FAR = 10500.0, 15560.0, 11700.0, 15560.0
WALL, RIDGE, OVER = 4500.0, 6500.0, 330.0
SAGE, WHITE, PINE, STEEL = (0.56, 0.70, 0.58), (0.97, 0.96, 0.92), (0.94, 0.78, 0.56), (0.76, 0.78, 0.80)
RUST, HANDLE = (0.80, 0.30, 0.20), (1.0, 0.86, 0.62)


def make_shed():
    """Its walls, its door, its window and its roof."""
    middle = (LEFT + RIGHT) / 2
    with thing("shed"):
        boards((RIGHT, 0, NEAR), (LEFT - RIGHT, 0, 0), WALL, 13, SAGE)
        boards((LEFT, 0, NEAR), (0, 0, FAR - NEAR), WALL, 13, SAGE)
        gable = np.array([(RIGHT, WALL, NEAR - 6), (LEFT, WALL, NEAR - 6), (middle, RIDGE, NEAR - 6)])
        draw.add(gable, [(0, 1, 2)], gable[:, :2] / draw.scale_of("wood"), "wood", np.array(SAGE) * 0.95)
        for x, z in ((LEFT, NEAR), (RIGHT - 60, NEAR), (LEFT, FAR - 60)):
            draw.block((x, WALL / 2, z), (190, WALL, 190), "wood", tint=WHITE, chamfer=20, cut=900, skip=("-y",))
        # The door, made of upright boards.
        door, tall, front = middle + 700, 3900.0, NEAR - 60
        for index in range(6):
            draw.block((door - 800 + (index + 0.5) * 267, tall / 2 + 60, front), (255, tall, 60), "wood",
                tint=np.array((0.36, 0.52, 0.48)) * (0.94 + 0.1 * RANDOM.random()), chamfer=12, cut=900)
        for y in (700, 3300):
            draw.block((door, y, front - 45), (1500, 260, 40), "wood", tint=(0.32, 0.47, 0.43), chamfer=12)
        draw.beam((door - 660, 830, front - 45), (door + 660, 3170, front - 45), 240, 40, "wood", up=(0, 0, -1), tint=(0.32, 0.47, 0.43))
        for side in (-1, 1):
            draw.block((door + side * 890, tall / 2 + 60, front), (150, tall + 60, 110), "wood", tint=WHITE, chamfer=16, cut=900)
        draw.block((door, tall + 150, front), (1950, 170, 120), "wood", tint=WHITE, chamfer=16)
        draw.block((door - 560, 1950, front - 80), (90, 300, 50), "metal", tint=(0.24, 0.24, 0.26), chamfer=10)
        draw.ball((door - 560, 1700, front - 90), (90, 110, 40), "metal", tint=(0.86, 0.68, 0.32), sides=10, rings=7)
        # A heart cut in the door.
        turn = np.linspace(0, 2 * math.pi, 21)[:-1]
        heart = np.stack([16 * np.sin(turn) ** 3, 13 * np.cos(turn) - 5 * np.cos(2 * turn) - 2 * np.cos(3 * turn) - np.cos(4 * turn)], axis=1) * 11
        points = np.array([(door - x, 2650 + y, front - 34) for x, y in heart])
        draw.add(np.vstack([[door, 2650, front - 34], points]), [(0, 1 + (index + 1) % 20, 1 + index) for index in range(20)], np.zeros((21, 2)), "paint",
            (0.12, 0.12, 0.12))
        window(LEFT + 1150, 2650)
        make_shed_roof(middle)
        stops.solid([(LEFT, FAR), (RIGHT, FAR), (RIGHT, NEAR), (LEFT, NEAR)], 0, WALL - 100, has_floor=False)
        stops.wall((RIGHT, WALL, NEAR), (LEFT, WALL, NEAR), (middle, RIDGE, NEAR))
        stops.box_volume((LEFT, WALL, NEAR - OVER), (RIGHT, RIDGE, FAR))
        stops.box_volume((LEFT, 0, NEAR), (RIGHT, WALL, FAR))


def window(x, y):
    """The window beside the door, with a box of flowers."""
    z = NEAR - 50
    draw.patch((x + 600, y - 650, z), (-1200, 0, 0), (0, 1300, 0), "panes", fit=((0.52, 0.02), (0.98, 0.98)))
    for side in (-1, 1):
        draw.block((x + side * 650, y, z), (120, 1500, 90), "wood", tint=WHITE, chamfer=14)
        draw.block((x, y + side * 700, z), (1400, 120, 90), "wood", tint=WHITE, chamfer=14)
    draw.block((x, y, z), (70, 1300, 60), "wood", tint=WHITE)
    draw.block((x, y, z), (1200, 70, 60), "wood", tint=WHITE)
    draw.block((x, y - 900, z - 200), (1500, 330, 380), "wood", tint=(0.80, 0.52, 0.34), chamfer=20, cut=600)
    count = 16
    places = np.stack([x + np.linspace(-640, 640, count), np.full(count, y - 760.0), z - 200 + RANDOM.normal(0, 60, count)], axis=1)
    draw.cards(places, 420, 520 + 160 * RANDOM.random(count), "poppy", way="own", lights=0.9)


def make_shed_roof(middle):
    """The roof, whose slopes go down to the ladder on one side and to the fence on the other."""
    half = (RIGHT - LEFT) / 2 + OVER
    rise = (RIDGE - WALL) / ((RIGHT - LEFT) / 2)
    length = math.hypot(half, half * rise)
    near, far = NEAR - OVER, FAR + 60
    slope = math.degrees(math.atan(rise))
    count = 11
    for side in (-1, 1):
        axes = rolled(-side * slope)
        for index in range(count):
            at = (index + 0.5) * length / count
            place = np.array([middle, RIDGE + 60, (near + far) / 2]) + axes @ np.array([side * at, 0, 0])
            tint = np.array((0.50, 0.38, 0.34)) * (0.90 + 0.16 * RANDOM.random())
            draw.block(place, (length / count + 70, 66, far - near), "planks", axes=axes @ rolled(side * 3), tint=tint, grain=2, cut=900, chamfer=12)
        low, high = (middle + side * half, RIDGE + 100 - half * rise), (middle, RIDGE + 100)
        corners = [(low[0], low[1], far), (low[0], low[1], near), (high[0], high[1], near), (high[0], high[1], far)]
        stops.floor(*corners)
        stops.ceiling(*[(x, y - 150, z) for x, y, z in corners])
        # The boards under the edge of the gable.
        draw.beam((low[0], low[1] - 170, near + 30), (high[0], high[1] - 170, near + 30), 60, 220, "wood", tint=WHITE, cut=900)
    draw.beam((middle, RIDGE + 130, near - 20), (middle, RIDGE + 130, far), 260, 90, "wood", tint=(0.40, 0.31, 0.28), chamfer=20, cut=900)


def make_ladder():
    """A ladder leaning on the edge of the roof, on whose steps units walk."""
    start, end = np.array([5900.0, float(on_lawn(5900, 14250)[1]), 14250.0]), np.array([LEFT - OVER + 40, WALL - 60, 14250.0])
    with thing("ladder"):
        along = end - start
        length = np.linalg.norm(along)
        up = np.cross((0, 0, 1), along / length)
        up = up if up[1] > 0 else -up
        tip = along / length * 240
        for side in (-1, 1):
            aside = np.array([0, 0, side * 430])
            draw.beam(start + aside - up * 60, end + tip + aside - up * 60, 90, 150, "wood", up=up, tint=HANDLE, chamfer=18, cut=900)
        count = int(length / 270)
        for index in range(1, count + 1):
            place = start + along * index / count - up * 45
            draw.beam(place - [0, 0, 420], place + [0, 0, 420], 150, 46, "wood", up=up, tint=np.array(HANDLE) * (0.88 + 0.14 * RANDOM.random()), chamfer=10)
        stops.ramp(start, end, 470, 130)
        stops.box_volume((start[0], start[1], 13800), (end[0], end[1], 14700))


def tool(x, z, lean, tall, head):
    """A tool leaning against the shed, its handle going up."""
    foot, top = np.array([x, 120, z]), np.array([x + lean[0], tall, z + lean[1]])
    draw.tube([foot, (foot + top) / 2, top], 52, "wood", sides=8, tint=HANDLE)
    head(foot, (top - foot) / np.linalg.norm(top - foot))


def spade_head(foot, up):
    side = np.cross(up, (0, 0, 1))
    axes = np.stack([side, up, np.cross(side, up)], axis=1)
    outline = np.array([(-300, 900), (300, 900), (300, 150), (0, -60), (-300, 150)], dtype=float)
    with moved(foot, axes=axes):
        points = np.array([(x, y, 0) for x, y in outline])
        for front in (1, -1):
            order = (0, 4, 3, 2, 1) if front > 0 else (0, 1, 2, 3, 4)
            draw.add(points + [0, 0, 14 * front], [order], outline / 1000, "metal", STEEL)
        draw.block((0, 900, 0), (600, 50, 60), "metal", tint=STEEL, chamfer=8)
        draw.tube([(0, 850, 0), (0, 1200, 0)], [80, 62], "metal", sides=8, tint=STEEL)


def rake_head(foot, up):
    with moved(foot + [0, 40, 0]):
        draw.block((0, 0, 0), (1300, 90, 90), "metal", tint=RUST, chamfer=14)
        for index in range(11):
            draw.beam(((index - 5) * 125, 0, 0), ((index - 5) * 125, -60, -300), 40, 30, "metal", tint=RUST)


def broom_head(foot, up):
    with moved(foot + [0, 40, 0]):
        draw.block((0, 160, 0), (900, 170, 210), "wood", tint=(0.80, 0.28, 0.24), chamfer=24)
        draw.block((0, -20, 0), (860, 220, 170), "fabric", tint=(0.94, 0.80, 0.46), chamfer=6)


def make_tools():
    with thing("tools"):
        tool(LEFT - 420, 12250, (330, 0), 4000, spade_head)
        tool(LEFT + 340, NEAR - 760, (-60, 610), 4300, rake_head)
        tool(LEFT + 2350, NEAR - 520, (60, 380), 3900, broom_head)
        stops.box((LEFT - 380, 12250), (90, 300), 0, 900, has_floor=False)


def make_shed_corner():
    flat_area("shed_ground", SHED, 0.0, "paving", border={"tint": (0.92, 0.88, 0.82)}, inset=140)
    make_shed()
    make_ladder()
    make_tools()
