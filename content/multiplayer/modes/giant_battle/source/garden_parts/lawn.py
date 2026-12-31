"""The ground of the garden: the lawn, open in its middle, and the plain areas that are cut out of its sides."""
import numpy as np

from . import shapes as draw
from . import stops
from .making import LIKE_GROUND, thing, under_things
from .pictures import DRAWN, RANDOM, mixed, softened, spread
from .space import curve_point
from .surfaces import calm

HALF = 16000.0
# Lowest and highest X, then lowest and highest Z, of what is not grass.
TERRACE = (-HALF, 4400.0, -HALF, -9600.0)
KENNEL = (8400.0, HALF, -HALF, -9800.0)
POOL = (9500.0, 15500.0, -9200.0, -800.0)
SANDPIT = (-14700.0, -10600.0, -8900.0, -2700.0)
FLOWERS = (-HALF, -12600.0, -1500.0, 7300.0)
BORDER = (-1600.0, 5200.0, 13900.0, HALF)
SWING = (10700.0, 14500.0, 1500.0, 7900.0)
SHED = (9600.0, HALF, 10200.0, HALF)
AREAS = (TERRACE, KENNEL, POOL, SANDPIT, FLOWERS, BORDER, SWING, SHED)
# The middle of the lawn, where nothing stands but what can be broken.
FIELD = (-10400.0, 9400.0, -9300.0, 8700.0)
TREE = (-11200.0, 12300.0)
# Middle, radius and height of the hills.
HILLS = ((*TREE, 3700.0, 240.0),)
STEP = 1450.0
STONE_SIDES = 11
# How far from its middle a stone reaches, and the tint of its edge.
STONE_REACH, EDGE_OF_STONE = 700.0, 0.80
# The two greens of the lawn and the one of the places where the grass is worn, and how soft the border of a patch is.
GREENS, PATCH_BORDER = ((0.36, 0.68, 0.30), (0.46, 0.77, 0.33), (0.60, 0.80, 0.40)), 0.05
# Middles of the stones of the path, from the terrace to the shed.
PATH = ((2600, -9250), (3250, -6600), (2900, -4000), (3500, -1300), (3900, 1500), (3700, 4300), (4600, 7000), (6200, 9100), (8300, 10700), (11800, 10700))


def distance_to(area, x, z):
    """How far places are from an area, seen from above."""
    left, right, near, far = area
    return np.hypot(np.maximum(np.maximum(left - x, x - right), 0), np.maximum(np.maximum(near - z, z - far), 0))


def shape_of_hills(x, z):
    """Height of the hills at places, before they become triangles."""
    height = np.zeros(np.broadcast(x, z).shape)
    for middle_x, middle_z, radius, top in HILLS:
        height = height + top * softened(1.18 - np.hypot(x - middle_x, z - middle_z) / radius)
    calm = np.min([distance_to(area, x, z) for area in (*AREAS, FIELD)], axis=0)
    edge = HALF - 700 - np.maximum(np.abs(x), np.abs(z))
    return height * softened(np.minimum(calm, np.maximum(edge, 0)) / 1500)


def grid_lines(axis):
    """Places of the lines of the grid of the lawn along an axis, those of the sides of the areas being kept."""
    sides = sorted({-HALF, HALF} | {area[axis * 2 + end] for area in AREAS for end in (0, 1)})
    kept = [sides[0]]
    for side in sides[1:]:
        if side - kept[-1] >= 100:
            kept.append(side)
    lines = []
    for low, high in zip(kept, kept[1:]):
        count = max(1, round((high - low) / STEP))
        lines += list(np.linspace(low, high, count + 1)[:-1])
    return np.array([*lines, kept[-1]])


LINES_X, LINES_Z = grid_lines(0), grid_lines(1)
HEIGHTS = shape_of_hills(*np.meshgrid(LINES_X, LINES_Z, indexing="ij"))


def height(x, z):
    """Height of the triangles of the lawn at places."""
    x, z = np.asarray(x, dtype=float), np.asarray(z, dtype=float)
    column = np.clip(np.searchsorted(LINES_X, x, side="right") - 1, 0, len(LINES_X) - 2)
    row = np.clip(np.searchsorted(LINES_Z, z, side="right") - 1, 0, len(LINES_Z) - 2)
    across = (x - LINES_X[column]) / (LINES_X[column + 1] - LINES_X[column])
    along = (z - LINES_Z[row]) / (LINES_Z[row + 1] - LINES_Z[row])
    near, right = HEIGHTS[column, row], HEIGHTS[column + 1, row]
    far, corner = HEIGHTS[column, row + 1], HEIGHTS[column + 1, row + 1]
    # The diagonal goes from the first corner of a square to the last one.
    upper = near + (right - near) * across + (corner - right) * along
    lower = near + (corner - far) * across + (far - near) * along
    return np.where(across >= along, upper, lower)


def on_lawn(x, z):
    """A place on the grass."""
    return np.array([x, float(height(x, z)), z])


def is_grass(x, z, margin=0.0):
    """Whether places are on the grass, `margin` away from anything else."""
    free = np.min([distance_to(area, x, z) for area in AREAS], axis=0)
    return (free > margin) & (np.maximum(np.abs(x), np.abs(z)) < HALF - 500)


def make_lawn():
    """The grass, whose triangles are the ones units stand on."""
    points, faces, known = [], [], {}

    def corner(column, row):
        if (column, row) not in known:
            known[column, row] = len(points)
            points.append((LINES_X[column], HEIGHTS[column, row], LINES_Z[row]))
        return known[column, row]

    for column in range(len(LINES_X) - 1):
        for row in range(len(LINES_Z) - 1):
            middle = (LINES_X[column] + LINES_X[column + 1]) / 2, (LINES_Z[row] + LINES_Z[row + 1]) / 2
            if any(distance_to(area, *middle) == 0 for area in AREAS):
                continue
            first, right = corner(column, row), corner(column + 1, row)
            far, last = corner(column, row + 1), corner(column + 1, row + 1)
            faces += [(first, last, right), (first, far, last)]
    points = np.array(points)
    with thing("lawn", piece="ground"):
        draw.ground(points, faces, "grass")
        for face in faces:
            stops.floor(*points[list(face)])


def path_points(step=60.0):
    """The way of the path, as a smooth curve."""
    corners = np.array([PATH[0], *PATH, PATH[-1]], dtype=float)
    curve = []
    for before, start, end, after in zip(corners, corners[1:], corners[2:], corners[3:]):
        count = max(2, int(np.linalg.norm(end - start) / step))
        for share in np.arange(count) / count:
            curve.append(curve_point(before, start, end, after, share))
    return np.array(curve)


def path_stones():
    """Middle, outline and tint of each stone of the path."""
    curve, stones = path_points(), []
    lengths = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(curve, axis=0), axis=1))])
    chance = np.random.default_rng(7)
    for at in np.arange(300, lengths[-1], 980):
        middle = np.array([np.interp(at, lengths, curve[:, axis]) for axis in (0, 1)]) + chance.normal(0, 60, 2)
        angles = 2 * np.pi * np.arange(STONE_SIDES) / STONE_SIDES
        radii = (400 + 90 * chance.random()) * (0.90 + 0.2 * chance.random(STONE_SIDES))
        stretch = 1.0 + 0.25 * chance.random()
        outline = middle + np.stack([np.sin(angles) * radii * stretch, np.cos(angles) * radii], axis=1)
        stones.append((middle, outline, np.array([0.88, 0.85, 0.80]) + 0.07 * chance.random()))
    return stones


def is_on_path(x, z):
    """Whether places can be on a stone of the path."""
    return np.min([np.hypot(x - middle[0], z - middle[1]) for middle, _, _ in path_stones()], axis=0) < STONE_REACH


def make_path():
    """Flat stones across the lawn."""
    sides = STONE_SIDES
    with thing("path", piece="path"):
        for (x, z), outline, warm in path_stones():
            rings = [(np.array([x, z]) + (outline - (x, z)) * share, rise) for share, rise in ((0.5, 17.0), (0.92, 16.0), (1.0, 0.0))]
            points = np.concatenate([[[x, height(x, z) + 17, z]]] + [
                np.stack([ring[:, 0], height(ring[:, 0], ring[:, 1]) + rise, ring[:, 1]], axis=1) for ring, rise in rings
            ])
            after = np.roll(np.arange(sides), -1)
            faces = [(0, 1 + index, 1 + after[index]) for index in range(sides)]
            for inner in (1, 1 + sides):
                for index in range(sides):
                    faces += [(inner + index, inner + sides + index, inner + sides + after[index]),
                        (inner + index, inner + sides + after[index], inner + after[index])]
            # Its light comes with its corners, for its outline to stay sharp on the grass.
            tints = np.repeat([warm, warm, warm * EDGE_OF_STONE], (1 + sides, sides, sides), axis=0)
            draw.add(points, faces, points[:, [0, 2]] / draw.scale_of("stone"), "stone", tints, way=LIKE_GROUND)


def flat_area(name, area, level, material, tint=(1, 1, 1), border=None, inset=0.0):
    """A level part of the ground, with a low border that units walk over."""
    left, right, near, far = area
    with thing(name, piece="ground"):
        corners = [(left, level, far), (right, level, far), (right, level, near), (left, level, near)]
        draw.ground(corners, [(0, 1, 2, 3)], material, tint=tint)
        stops.floor(*corners)
        if border:
            ring = [(left + inset, far - inset), (right - inset, far - inset), (right - inset, near + inset), (left + inset, near + inset)]
            kerb([*ring, ring[0]], **border)


KERB = ((-150.0, 0.0), (-55.0, 60.0), (55.0, 60.0), (150.0, 0.0))


def kerb(path, profile=KERB, length=950.0, material="path_stone", tint=(1, 1, 1), has_stops=True):
    """A low border along a path seen from above, made of stones.

    `profile` gives how far on the left each edge is and its height.
    """
    path = divided(path, length)
    is_closed = np.allclose(path[0], path[-1])
    offsets, rises = np.array(profile, dtype=float).T
    rings = []
    for index, place in enumerate(path):
        before = path[index - 1] if index else (path[-2] if is_closed else None)
        after = path[index + 1] if index < len(path) - 1 else (path[1] if is_closed else None)
        ways = [way / np.linalg.norm(way) for way in ((place - before) if before is not None else None,
            (after - place) if after is not None else None) if way is not None]
        way = np.mean(ways, axis=0)
        way = way / np.linalg.norm(way)
        aside = np.array([way[1], -way[0]]) / max(0.35, float(way @ ways[0]))
        rings.append(np.stack([place[0] + aside[0] * offsets, rises, place[1] + aside[1] * offsets], axis=1))
    for start, end in zip(rings, rings[1:]):
        shade = np.asarray(tint) * (0.90 + 0.12 * RANDOM.random(3) * (1.0, 0.85, 0.7))
        for side in range(len(offsets) - 1):
            corners = np.array([start[side + 1], start[side], end[side], end[side + 1]])
            draw.ground(corners, [(0, 1, 2, 3)], material, tint=shade, smooth=False)
            if has_stops:
                stops.floor(*corners)
            # A dark joint between two stones.
            way = (corners[2] - corners[1]) / np.linalg.norm(corners[2] - corners[1]) * 16
            joint = np.array([corners[0], corners[1], corners[1] + way, corners[0] + way]) + [0, 1.5, 0]
            draw.ground(joint, [(0, 1, 2, 3)], material, tint=np.asarray(tint) * 0.42, smooth=False)


def divided(path, length):
    """The same path, in pieces that are not longer than `length`."""
    path = np.asarray(path, dtype=float)
    points = []
    for start, end in zip(path, path[1:]):
        count = max(1, round(np.linalg.norm(end - start) / length))
        points += [start + (end - start) * index / count for index in range(count)]
    return np.array([*points, path[-1]])


def tint_of_ground(size):
    """The colours of the lawn in large patches, and white where the ground is something else."""
    row, column = np.mgrid[0:size, 0:size] + 0.5
    x, z = (column / size - 0.5) * 2 * HALF, (0.5 - row / size) * 2 * HALF
    patches, wave = (spread(calm(DRAWN.random((size, size)), size * reach)) for reach in (0.022, 0.012))
    colour = mixed(GREENS[0], GREENS[1], softened((patches - np.median(patches)) / PATCH_BORDER + 0.5))
    # The grass is paler where one arrives from the slide, the tree and the terrace, and in some other places.
    worn = np.max([1.0 - np.hypot(x - place_x, z - place_z) / radius for place_x, place_z, radius in WORN_PLACES], axis=0) + 1.1 * (wave - 0.5)
    share = softened((worn - 0.05) / PATCH_BORDER + 0.5)[..., None]
    colour = colour * (1 - share) + np.array(GREENS[2]) * share
    not_grass = np.min([distance_to(area, x, z) for area in AREAS], axis=0) <= 0
    return np.where(not_grass[..., None], 1.0, colour)


WORN_PLACES = ((4300.0, 12700.0, 1100.0), (-11900.0, 9300.0, 1000.0), (-1000.0, -8900.0, 900.0), (9700.0, 4700.0, 900.0), (-4200.0, -2600.0, 800.0),
    (1000.0, 3600.0, 700.0))
# How far from the middle of the lawn grass can grow high.
LOW_GRASS = 300.0


def scattered(count, margin=90.0, power=0.0):
    """Places on the grass, drawn more often near its edges when `power` is high."""
    places = []
    while sum(map(len, places)) < count:
        x, z = (RANDOM.random((2, count * 2)) - 0.5) * 2 * (HALF - 750)
        near = np.min([distance_to(area, x, z) for area in AREAS], axis=0)
        near = np.minimum(near, HALF - 400 - np.maximum(np.abs(x), np.abs(z)))
        keep = is_grass(x, z, margin) & (RANDOM.random(count * 2) < np.exp(-near / 900 * power))
        places.append(np.stack([x[keep], z[keep]], axis=1))
    return np.concatenate(places)[:count]


def standing(places):
    """The same places with their height, a little under the ground for no root to be seen."""
    return np.stack([places[:, 0], height(places[:, 0], places[:, 1]) - 8, places[:, 1]], axis=1)


def make_tufts():
    """What grows on the lawn: high tufts along its edges, low ones, daisies and dandelions in its middle."""
    curve = path_points(200)

    def free(places, margin):
        """Those that are not on the path nor under anything."""
        away = np.min([np.hypot(places[:, 0] - place[0], places[:, 1] - place[1]) for place in curve], axis=0)
        places = places[away > margin]
        return places[~under_things(standing(places), 420, 90)]

    def beside(places):
        """Those that are out of the middle of the lawn."""
        return places[distance_to(FIELD, places[:, 0], places[:, 1]) > LOW_GRASS]

    with thing("tufts", piece="tufts"):
        clumps = np.repeat(scattered(60), 3, axis=0) + RANDOM.normal(0, 260, (60 * 3, 2))
        for places, plant, low, high in (
            (clumps[is_grass(clumps[:, 0], clumps[:, 1], 70)], "tuft", 85, 130), (beside(scattered(900, 40, 2.0)), "tuft", 190, 340),
            (beside(scattered(200, 60, 1.2)), "tall_tuft", 320, 480),
        ):
            places = free(places, 420)
            heights = low + (high - low) * RANDOM.random(len(places))
            draw.cards(standing(places), heights * 1.25, heights, plant, leans=0.12 * RANDOM.random(len(places)),
                tints=(0.94 + 0.06 * RANDOM.integers(0, 2, len(places)))[:, None])
        clover = beside(scattered(150, 90, 1.0))
        clover = free(np.repeat(clover, 3, axis=0) + RANDOM.normal(0, 240, (len(clover) * 3, 2)), 420)
        clover = clover[is_grass(clover[:, 0], clover[:, 1], 70)]
        draw.cards(standing(clover), 270, 240 + 60 * RANDOM.random(len(clover)), "clover")
        make_daisies(free)


DAISY, DANDELION = (1.0, 1.0, 1.0), (1.0, 0.88, 0.20)


def make_daisies(free):
    """Flowers in groups that lie almost on the grass, each one facing the sky."""
    for tint, groups, each, size, tall in ((DAISY, 46, 5, 170, 85), (DANDELION, 22, 3, 150, 75)):
        middles = np.repeat(scattered(groups, 90, 0.05), each, axis=0) + RANDOM.normal(0, 340, (groups * each, 2))
        places = free(middles[is_grass(middles[:, 0], middles[:, 1], 80)], 420)
        roots = standing(places)
        count = len(roots)
        heights = tall * (0.7 + 0.6 * RANDOM.random(count))
        ways = np.stack([RANDOM.normal(-0.08, 0.14, count), np.ones(count), RANDOM.normal(0.12, 0.14, count)], axis=1)
        tops = roots + np.array([0.0, 1.0, 0.0]) * heights[:, None]
        draw.facing_cards(tops, ways, size * (0.8 + 0.4 * RANDOM.random(count)), "daisy", tints=tint, way=LIKE_GROUND)
        draw.cards(roots, 18, heights, "stem", crossed=2)
