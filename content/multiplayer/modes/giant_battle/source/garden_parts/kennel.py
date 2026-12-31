"""The corner of the dog beside the house, and what stands between it and the terrace."""
import math

import numpy as np

from . import shapes as draw
from . import stops
from .lawn import KENNEL, flat_area
from .making import moved, thing
from .pictures import RANDOM
from .space import circle, rectangle, rolled, tilted, turned
from .greenery import BLOSSOM, bush

RED, WHITE, BONE, STEEL = (0.80, 0.24, 0.18), (0.97, 0.96, 0.92), (0.98, 0.94, 0.84), (0.80, 0.82, 0.85)
PLACE = (12200.0, -12700.0)
HALF_WIDE, HALF_LONG, OPENING, EAVE, RIDGE = 1900.0, 1650.0, 1000.0, 1900.0, 3300.0
LINTEL = 1720.0
# Middle and radius of the shrub.
SHRUB = (7000.0, -14100.0, 1150.0)


def boards(start, across, height, count, tint):
    """A wall of boards that lie on one another, whose front is where `across` turns to the height."""
    start, across = np.asarray(start, dtype=float), np.asarray(across, dtype=float)
    out = np.cross(across, (0, 1, 0)) / np.linalg.norm(across)
    tall = height / count
    for index in range(count):
        low, high = start + [0, index * tall, 0] + out * 34, start + [0, (index + 1) * tall, 0] + out * 6
        shade = np.asarray(tint) * (0.93 + 0.12 * RANDOM.random())
        draw.patch(low, across, high - low, "wood", tint=shade, cut=700, grain="across")
        draw.patch(low - out * 40, across, out * 40, "wood", tint=shade * 0.7, grain="across")


def make_kennel():
    """The kennel, open on both sides, whose roof is a place to climb on."""
    with thing("kennel", (PLACE[0], 0, PLACE[1])):
        wide, long = HALF_WIDE, HALF_LONG
        for side in (-1, 1):
            # Outside, then inside.
            boards((side * wide, 0, long * side), (0, 0, -2 * long * side), EAVE, 8, RED)
            draw.patch((side * (wide - 90), 0, -long * side), (0, 0, 2 * long * side), (0, EAVE + 60, 0), "planks", tint=(0.86, 0.70, 0.52), cut=700)
            for end in (-1, 1):
                draw.block((side * wide, EAVE / 2 - 20, end * long), (150, EAVE + 60, 150), "wood", tint=WHITE, chamfer=18, cut=650, skip=("-y",))
        for end in (-1, 1):
            for is_inside in (False, True):
                z, tint, material = end * (long - 80 * is_inside), (0.86, 0.70, 0.52) if is_inside else RED, "planks" if is_inside else "wood"
                front = end * (-1 if is_inside else 1)
                for left, right in ((-wide, -OPENING), (OPENING, wide)):
                    start, stop = (left, right) if front > 0 else (right, left)
                    draw.patch((start, 0, z), (stop - start, 0, 0), (0, EAVE, 0), material, tint=tint, cut=500)
                start, stop = (-OPENING, OPENING) if front > 0 else (OPENING, -OPENING)
                # The arch above the way in.
                angles = np.linspace(math.pi, 0, 11) if front > 0 else np.linspace(0, math.pi, 11)
                arch = np.stack([np.cos(angles) * OPENING, 1150 + np.sin(angles) * 600, np.full(11, z)], axis=1)
                draw.sheet(np.stack([arch, np.stack([arch[:, 0], np.full(11, EAVE), arch[:, 2]], axis=1)]), material, tint=tint, smooth=False)
                gable = np.array([(-wide, EAVE, z), (wide, EAVE, z), (0, RIDGE - 40, z)][::front])
                draw.add(gable, [(0, 1, 2)], gable[:, :2] / draw.scale_of(material), material, tint)
            for side in (-1, 1):
                draw.patch((side * OPENING, 0, end * long if side * end > 0 else end * (long - 80)), (0, 0, -80 * side), (0, 1150, 0), "wood", tint=WHITE)
            # The trim of the way in, and the bone with the name of the dog.
            trim = [(math.cos(angle) * (OPENING + 40), 1150 + math.sin(angle) * 640, end * (long + 20)) for angle in np.linspace(0, math.pi, 13)]
            trim = [(OPENING + 40, 0, end * (long + 20)), *trim, (-OPENING - 40, 0, end * (long + 20))]
            draw.tube(trim, 62, "paint", sides=6, tint=WHITE)
            bone_shape((0, 2330, end * (long + 60)), 620, 120, turned(0 if end > 0 else 180) @ tilted(90) @ turned(90))
        slope = math.degrees(math.atan2(RIDGE - EAVE, wide + 180))
        length = math.hypot(RIDGE - EAVE, wide + 180) + 200
        for side in (-1, 1):
            turn = rolled(-side * slope)
            middle = np.array([side * (wide + 180) / 2, (RIDGE + EAVE) / 2 + 40, 0]) + turn @ np.array([side * 100, 0, 0])
            count = 9
            for index in range(count):
                # The rows of shingles lie on one another from the ridge down.
                at = -length / 2 + (index + 0.5) * length / count
                place = middle + turn @ np.array([side * at, 46, 0])
                draw.block(place, (length / count + 60, 60, long * 2 + 560), "planks", axes=turn @ rolled(side * 3),
                    tint=np.array((0.42, 0.44, 0.50)) * (0.92 + 0.14 * RANDOM.random()), grain=2, cut=900, chamfer=12)
            low, high = (side * (wide + 330), EAVE - 60, 0), (0, RIDGE + 130, 0)
            corners = [np.array(low) + [0, 0, long + 260], np.array(low) - [0, 0, long + 260], np.array(high) - [0, 0, long + 260],
                np.array(high) + [0, 0, long + 260]]
            stops.floor(*corners)
            stops.ceiling(*[corner - [0, 160, 0] for corner in corners])
        draw.beam((0, RIDGE + 110, -long - 300), (0, RIDGE + 110, long + 300), 200, 90, "wood", tint=(0.36, 0.38, 0.44), chamfer=20)
        for side in (-1, 1):
            stops.box((side * (wide - 40), 0), (90, long), 0, EAVE + 100, has_floor=False)
            for end in (-1, 1):
                stops.box((side * (wide + OPENING) / 2, end * (long - 40)), ((wide - OPENING) / 2, 60), 0, EAVE, has_floor=False)
        stops.ceiling((-OPENING, LINTEL, -long), (-OPENING, LINTEL, long), (OPENING, LINTEL, long), (OPENING, LINTEL, -long))
        # The cushion of the dog, which units walk over.
        draw.ball((0, 40, 0), (900, 110, 1150), "fabric", tint=(0.36, 0.52, 0.72), sides=20, rings=8)
        stops.mound(circle((0, 0), 880, 8, depth=1100), 10, 140, 300)
        stops.box_volume((-wide - 300, EAVE - 100, -long - 250), (wide + 300, RIDGE, long + 250))
        stops.box_volume((-wide, 0, -long), (wide, EAVE, long))


def bone_shape(middle, half, radius, axes=None):
    """A bone lying along X."""
    axes = np.eye(3) if axes is None else axes
    middle = np.asarray(middle, dtype=float)

    def at(x, y, z):
        return middle + axes @ np.array([x, y, z], dtype=float)

    draw.tube([at(-half + radius * 0.6, 0, 0), at(0, 0, 0), at(half - radius * 0.6, 0, 0)], [radius * 0.72, radius * 0.58, radius * 0.72], "paint", sides=10,
        tint=BONE, flat=0.8)
    for end in (-1, 1):
        for side in (-1, 1):
            draw.ball(at(end * (half - radius * 0.3), 0, side * radius * 0.72), (radius * 0.95, radius * 0.72, radius * 0.9), "paint", tint=BONE, sides=12,
                rings=8, axes=axes)


def make_dog_things():
    """The bowl and the bone of the dog."""
    with thing("dog_things"):
        with moved((9420, 0, -11050)):
            draw.turned_shape([(560, 0), (640, 40), (560, 300), (500, 320), (440, 290), (400, 120), (0, 110)], "gloss", sides=24,
                tint=[(0.24, 0.52, 0.80)] * 3 + [STEEL] * 4)
            for _ in range(34):
                angle, away = RANDOM.random() * 2 * math.pi, 330 * math.sqrt(RANDOM.random())
                draw.ball((math.sin(angle) * away, 250 - away * 0.12, math.cos(angle) * away), (70, 50, 70), "paint",
                    tint=np.array((0.62, 0.38, 0.20)) * (0.8 + 0.4 * RANDOM.random()), sides=7, rings=4)
            stops.solid(circle((0, 0), 590, 10), 0, 300)
        with moved((10300, 130, -10500), 34):
            bone_shape((0, 0, 0), 700, 170)
            stops.mound(rectangle((0, 0), (780, 360)), -130, 150, 300)


def log(start, end, radius):
    """A log with its bark and its rings."""
    start, end = np.asarray(start, dtype=float), np.asarray(end, dtype=float)
    draw.tube([start, (start + end) / 2 + RANDOM.normal(0, 14, 3), end], radius, "bark", sides=10, has_ends=False,
        tint=0.9 + 0.2 * RANDOM.random(3) * (1, 0.8, 0.6))
    ahead = (end - start) / np.linalg.norm(end - start)
    for place, way in ((start, -ahead), (end, ahead)):
        side = np.cross((0, 1, 0), way)
        axes = np.stack([side, way, np.cross(side, way)], axis=1)
        if np.linalg.det(axes) < 0:
            axes[:, 0] *= -1
        tint = np.array((0.98, 0.84, 0.62)) * (0.92 + 0.1 * RANDOM.random())
        draw.turned_shape([(radius * 1.02, -4), (radius * 0.88, 4), (radius * 0.60, 6), (radius * 0.55, 6), (radius * 0.25, 7), (0, 8)], "wood", middle=place,
            axes=axes, sides=10, tint=[(0.45, 0.32, 0.22), tint, tint, tint * 0.86, tint, tint * 0.8])


def wood_stairs(name, place, turn, steps, radius=215, half=520, reach=0.0):
    """A pile of logs in steps, which units climb like a slope, towards -Z.

    What they walk on goes `reach` further than the logs on the side of X.
    """
    with thing(name, (place[0], 0, place[1]), turn):
        for step in range(steps):
            z = -step * radius * 2.05
            for level in range(step + 1):
                x = RANDOM.normal(0, 26)
                log((x - half, radius + level * radius * 1.72, z), (x + half, radius + level * radius * 1.72, z), radius * (0.97 + 0.05 * RANDOM.random()))
        rise, run = radius * 1.72, radius * 2.05
        top = radius * 1.9 + (steps - 1) * rise
        start, end = (0, 0, run * 1.15), (0, top, -(steps - 1) * run)
        back = -(steps - 1) * run - radius
        with moved((reach / 2, 0, 0)):
            half += reach / 2
            stops.ramp(start, end, half)
            stops.floor((-half, top, end[2]), (half, top, end[2]), (half, top, back), (-half, top, back))
            stops.passage(end, (0, top, back), half)
            for side in (-1, 1):
                # The sides of the pile are as high as its steps.
                ring = [(side * half, 0, run * 1.15), (side * half, top, end[2]), (side * half, top, back), (side * half, 0, back)]
                stops.wall(*(ring[::-1] if side > 0 else ring))
            stops.box((0, back + 30), (half, 30), 0, top, has_floor=False)
            stops.box_volume((-half, 0, back), (half, top * 0.8, run))


def make_beams(low_x, high_x, back, front, top):
    """Beams piled up from the logs to the wall of the house, behind which nobody can go."""
    with thing("kennel_beams", ((low_x + high_x) / 2, 0, (back + front) / 2)):
        half, long, levels, count = (high_x - low_x) / 2, front - back, 8, 5
        wide, tall = 2 * half / count, top / levels
        for level in range(levels):
            is_last = level == levels - 1
            for index in range(count if is_last else 1):
                tint = np.array((0.84, 0.70, 0.52)) * (0.88 + 0.18 * RANDOM.random())
                place = (-half + (index + 0.5) * wide + (0 if is_last else RANDOM.normal(0, 12)), (level + 0.5) * tall, RANDOM.normal(0, 16))
                draw.block(place, (wide - 10, tall - 10, long), "wood", tint=tint, chamfer=12, cut=700, grain=2, skip=("-y",))
        stops.box((0, 0), (half, long / 2), 0, top)
        stops.box_volume((-half, 0, -long / 2), (half, top, long / 2))


def make_barrel():
    """The barrel that keeps the rain, under the pipe of the gutter."""
    with thing("barrel", (5150, 0, -14350)):
        green = (0.24, 0.42, 0.30)
        profile = [(690, 0), (730, 60), (790, 900), (800, 1400), (760, 2300), (740, 2500), (800, 2520), (800, 2620), (720, 2630), (700, 2560), (0, 2560)]
        draw.turned_shape(profile, "paint", sides=22, tint=[green] * 9 + [(0.10, 0.16, 0.14), (0.16, 0.26, 0.26)], sharp=(5, 7))
        for y in (500, 1400, 2150):
            draw.turned_shape([(802, y - 40), (822, y - 30), (822, y + 30), (802, y + 40)], "metal", sides=22, tint=(0.62, 0.66, 0.66), sharp=(1, 2))
        draw.tube([(0, 420, 760), (0, 420, 920), (0, 330, 960)], 40, "metal", sides=8, tint=(0.86, 0.70, 0.36))
        draw.block((0, 500, 900), (150, 30, 40), "metal", tint=(0.86, 0.70, 0.36), chamfer=8)
        stops.solid(circle((0, 0), 790, 10), 0, 2600)
        # Nobody goes into the gap between the barrel and the house.
        stops.box((0, -820), (420, 130), 0, 2600)
        stops.column_volume((0, 0), 780, 0, 2500)


def make_shrub():
    """A round shrub in flower against the wall."""
    x, z, radius = SHRUB
    with thing("shrub", (x, 0, z), piece="leaves"):
        bush((0, radius * 0.72, 0), radius, flat=0.85, lumps=13, greens=BLOSSOM, above=-0.2)
        stops.solid(circle((0, 0), radius * 0.85, 10), 0, radius * 1.1)
        stops.column_volume((0, 0), radius * 0.9, 0, radius * 1.6)


def make_kennel_corner():
    flat_area("kennel_ground", KENNEL, 0.0, "gravel", border={"tint": (0.95, 0.90, 0.84)}, inset=140)
    make_kennel()
    make_dog_things()
    wood_stairs("kennel_logs", (14900, -11300), 0, 5, reach=140.0)
    make_beams(14390, 15540, -15280, -13210, 1888)
    make_barrel()
    make_shrub()
