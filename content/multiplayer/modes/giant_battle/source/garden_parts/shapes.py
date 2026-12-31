"""The shapes everything is made of: blocks, tubes, turned shapes, sheets and cards."""
import math

import numpy as np

from . import plants
from .making import GROUND, LIKE_GROUND, OWN, add, to_world
from .materials import GROUND_SIDE, LOOKS
from .pictures import RANDOM
from .space import UP, axes_along, unit

WHITE = (1.0, 1.0, 1.0)
# How much lighter or darker than the others a block of these materials can be.
UNEVEN = {"wood": 0.07, "planks": 0.04, "stone": 0.03}


def scale_of(material):
    return LOOKS[material].scale


def toned(tint, material):
    """A tint a little lighter or darker, for the blocks of the same material not to be all the same."""
    return np.asarray(tint, dtype=float) * (1 + (RANDOM.random() - 0.5) * 2 * UNEVEN.get(material, 0.0))


def lit(tint):
    """The tint of an edge, which is drawn lighter than the sides it joins."""
    return np.asarray(tint, dtype=float) * 0.62 + 0.38


def grid_faces(rows, columns, first=0):
    """The squares of a grid of points, row after row, that face the way the columns turn to the rows."""
    row, column = np.mgrid[0:rows - 1, 0:columns - 1]
    start = (row * columns + column).ravel() + first
    return np.stack([start, start + 1, start + columns + 1, start + columns], axis=1)


def patch(corner, across, up, material, tint=WHITE, cut=None, grain="up", shift=None, scale=None, fit=None, **options):
    """A flat rectangle whose front is where `across` turns to `up`, its picture going up along `grain`."""
    corner, across, up = (np.asarray(vector, dtype=float) for vector in (corner, across, up))
    width, height = np.linalg.norm(across), np.linalg.norm(up)
    columns, rows = (max(1, math.ceil(length / cut)) if cut else 1 for length in (width, height))
    aside, above = np.linspace(0, 1, columns + 1), np.linspace(0, 1, rows + 1)
    above_grid, aside_grid = np.meshgrid(above, aside, indexing="ij")
    points = corner + aside_grid[..., None] * across + above_grid[..., None] * up
    if fit:
        (left, bottom), (right, top) = fit
        places = np.stack([left + (right - left) * aside_grid, bottom + (top - bottom) * above_grid], axis=-1)
    else:
        size = scale or scale_of(material)
        shift = RANDOM.random(2) if shift is None else np.asarray(shift)
        places = np.stack([aside_grid * width / size, above_grid * height / size], axis=-1)
        places = (places[..., ::-1] if grain == "across" else places) + shift
    add(points, grid_faces(rows + 1, columns + 1), places, material, tint, **options)


def block(centre, size, material, axes=None, tint=WHITE, chamfer=0.0, cut=None, grain=None, skip=(), scale=None):
    """A box around a centre with cut edges, `skip` naming the sides that nobody sees, such as `-y`."""
    axes = np.eye(3) if axes is None else np.asarray(axes, dtype=float)
    centre, half = np.asarray(centre, dtype=float), np.asarray(size, dtype=float) / 2
    grain = int(np.argmax(half)) if grain is None else grain
    tint = toned(tint, material)
    options = {"tint": tint, "cut": cut, "scale": scale}
    chamfer = min(chamfer, half.min() * 0.9)
    for sign, name in skip:
        # The sides next to one that is left out go to its very edge, which is not cut.
        axis = "xyz".index(name)
        half[axis] += chamfer / 2
        centre = centre + axes[:, axis] * (chamfer / 2 if sign == "+" else -chamfer / 2)
    for axis in range(3):
        second, third = (axis + 1) % 3, (axis + 2) % 3
        for side, sign in ((1, "+"), (-1, "-")):
            if f"{sign}{'xyz'[axis]}" in skip:
                continue
            across, up = axes[:, second] * 2 * (half[second] - chamfer), axes[:, third] * 2 * (half[third] - chamfer)
            corner = centre + axes[:, axis] * half[axis] * side
            along = "up" if grain == third else "across"
            if side > 0:
                patch(corner - across / 2 - up / 2, across, up, material, grain=along, **options)
            else:
                patch(corner + across / 2 - up / 2, -across, up, material, grain=along, **options)
    if chamfer:
        cut_edges(centre, half, axes, material, tint, chamfer, skip, scale or scale_of(material))


def cut_edges(centre, half, axes, material, tint, chamfer, skip, scale):
    """The narrow sides between those of a block, and its corners."""
    points, faces, places = [], [], []

    def corner(signs, axis):
        """The corner of the side across an axis that is the nearest to a corner of the block."""
        local = signs * (half - chamfer)
        local[axis] = signs[axis] * half[axis]
        return centre + axes @ local

    for axis in range(3):
        second, third = (axis + 1) % 3, (axis + 2) % 3
        for up in (1, -1):
            for aside in (1, -1):
                if f"{'+' if up > 0 else '-'}{'xyz'[second]}" in skip or f"{'+' if aside > 0 else '-'}{'xyz'[third]}" in skip:
                    continue
                quad, length = [], half[axis] / scale
                for end, on in ((-1, second), (1, second), (1, third), (-1, third)):
                    signs = np.zeros(3)
                    signs[axis], signs[second], signs[third] = end, up, aside
                    quad.append(corner(signs, on))
                front = np.cross(quad[1] - quad[0], quad[2] - quad[0]) @ (axes[:, second] * up + axes[:, third] * aside)
                order = range(4) if front > 0 else range(3, -1, -1)
                spots = ((0, -length), (0, length), (0.03, length), (0.03, -length))
                faces.append([len(points) + index for index in range(4)])
                points += [quad[index] for index in order]
                places += [spots[index] for index in order]
    if points:
        add(np.array(points), np.array(faces), np.array(places), material, lit(tint))
    points, faces = [], []
    for signs in np.array(np.meshgrid((-1, 1), (-1, 1), (-1, 1))).T.reshape(-1, 3).astype(float):
        if any(f"{'+' if signs[axis] > 0 else '-'}{'xyz'[axis]}" in skip for axis in range(3)):
            continue
        triangle = [corner(signs.copy(), axis) for axis in range(3)]
        front = np.cross(triangle[1] - triangle[0], triangle[2] - triangle[0]) @ (axes @ signs)
        faces.append([len(points) + index for index in range(3)])
        points += triangle if front > 0 else triangle[::-1]
    if points:
        add(np.array(points), np.array(faces), np.zeros((len(points), 2)), material, lit(tint))


def beam(start, end, width, thickness, material, up=UP, **options):
    """A block that goes from a place to another one, its thickness being as vertical as it can."""
    start, end = np.asarray(start, dtype=float), np.asarray(end, dtype=float)
    length = np.linalg.norm(end - start)
    block((start + end) / 2, (width, length, thickness), material, axes_along(end - start, up), grain=1, **options)


def tube(path, radii, material, sides=8, tint=WHITE, has_ends=True, around=None, scale=None, up=UP, flat=1.0, **options):
    """A round shape that follows a path, `flat` being its height for its width."""
    path = np.asarray(path, dtype=float)
    radii = np.broadcast_to(np.asarray(radii, dtype=float), (len(path),))
    ways = np.gradient(path, axis=0)
    axes = axes_along(ways[0], up)
    size = scale or scale_of(material)
    around = around or max(1, round(2 * math.pi * float(radii.max()) / size))
    angles = 2 * math.pi * np.arange(sides + 1) / sides
    length, points, places = 0.0, [], []
    shift = RANDOM.random(2)
    side, above = axes[:, 0], axes[:, 2]
    for index, (place, radius) in enumerate(zip(path, radii)):
        ahead = unit(ways[index])
        # The sides follow the path without turning around it.
        side = unit(side - ahead * (side @ ahead))
        above = np.cross(side, ahead)
        length += np.linalg.norm(place - path[index - 1]) if index else 0.0
        points.append(place + radius * (np.cos(angles)[:, None] * side + flat * np.sin(angles)[:, None] * above))
        places.append(np.stack([angles / (2 * math.pi) * around, np.full(sides + 1, length / size)], axis=1) + shift)
    faces = grid_faces(len(path), sides + 1)[:, ::-1]
    add(np.concatenate(points), faces, np.concatenate(places), material, tint, smooth=True, **options)
    if has_ends:
        for end, order in ((0, 1), (-1, -1)):
            ring = np.vstack([path[end], points[end][:-1]])
            fan = np.array([[0, 1 + index, 1 + (index + 1) % sides][::order] for index in range(sides)])
            local = (ring - path[end]) / size
            add(ring, fan, np.stack([local @ side, local @ above], axis=1), material, tint, **options)


def turned_shape(profile, material, middle=(0, 0, 0), sides=20, axes=None, tint=WHITE, around=None, scale=None, sharp=(), **options):
    """A shape turned around its height, given by its radii and heights from the bottom to the top.

    `tint` can be a list with a colour for each step of the profile, and `sharp` names the steps that have an edge.
    """
    profile = [tuple(map(float, step)) for step in profile]
    tints = [tint] * len(profile) if np.ndim(tint) == 1 else list(tint)
    axes = np.eye(3) if axes is None else np.asarray(axes)
    size = scale or scale_of(material)
    around = around or max(1, round(2 * math.pi * max(radius for radius, _ in profile) / size))
    angles = 2 * math.pi * np.arange(sides + 1) / sides
    ring = np.stack([np.sin(angles), np.zeros(sides + 1), np.cos(angles)], axis=1)
    pieces, piece, length = [], [], 0.0
    for index, (radius, height) in enumerate(profile):
        if index:
            length += math.hypot(radius - profile[index - 1][0], height - profile[index - 1][1])
        piece.append((radius, height, length, tints[index]))
        if index in sharp:
            pieces.append(piece)
            piece = [piece[-1]]
    pieces.append(piece)
    for piece in pieces:
        points = np.concatenate([ring * radius + UP * height for radius, height, _, _ in piece])
        places = np.concatenate([np.stack([angles / (2 * math.pi) * around, np.full(sides + 1, at / size)], axis=1) for _, _, at, _ in piece])
        colours = np.concatenate([np.tile(np.asarray(colour, dtype=float), (sides + 1, 1)) for _, _, _, colour in piece])
        add(points @ axes.T + np.asarray(middle, dtype=float), grid_faces(len(piece), sides + 1), places, material, colours, smooth=True, **options)


def ball(middle, sizes, material, tint=WHITE, sides=16, rings=10, axes=None, **options):
    """A round shape, `sizes` being its half sizes."""
    axes = np.eye(3) if axes is None else np.asarray(axes)
    sizes = np.broadcast_to(np.asarray(sizes, dtype=float), (3,))
    up = np.linspace(-math.pi / 2, math.pi / 2, rings + 1)
    turn = 2 * math.pi * np.arange(sides + 1) / sides
    grid_up, grid_turn = np.meshgrid(up, turn, indexing="ij")
    points = np.stack([np.cos(grid_up) * np.sin(grid_turn), np.sin(grid_up), np.cos(grid_up) * np.cos(grid_turn)], axis=-1) * sizes
    size = scale_of(material)
    around = max(1, round(2 * math.pi * sizes.max() / size))
    places = np.stack([grid_turn / (2 * math.pi) * around, grid_up / math.pi * max(1, round(math.pi * sizes.max() / size))], axis=-1)
    add(points.reshape(-1, 3) @ axes.T + np.asarray(middle, dtype=float), grid_faces(rings + 1, sides + 1), places, material, tint, smooth=True, **options)


def sheet(points, material, tint=WHITE, smooth=True, fit=None, scale=None, **options):
    """A sheet through a grid of points, row after row, that faces the way the columns turn to the rows."""
    points = np.asarray(points, dtype=float)
    rows, columns = points.shape[:2]
    if fit:
        (left, bottom), (right, top) = fit
        above, aside = np.meshgrid(np.linspace(bottom, top, rows), np.linspace(left, right, columns), indexing="ij")
        places = np.stack([aside, above], axis=-1)
    else:
        size = scale or scale_of(material)
        middle_row, middle_column = points[rows // 2], points[:, columns // 2]
        aside = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(middle_row, axis=0), axis=1))]) / size
        above = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(middle_column, axis=0), axis=1))]) / size
        above, aside = np.meshgrid(above, aside, indexing="ij")
        places = np.stack([aside, above], axis=-1)
    colours = np.asarray(tint, dtype=float)
    colours = colours.reshape(-1, 3) if colours.ndim > 1 else colours
    add(points.reshape(-1, 3), grid_faces(rows, columns), places, material, colours, smooth=smooth, **options)


def ground_places(points):
    """Where places of the garden are in the picture of the light of the ground."""
    points = np.asarray(points, dtype=float).reshape(-1, 3)
    return np.stack([points[:, 0] / GROUND_SIDE + 0.5, 0.5 - points[:, 2] / GROUND_SIDE], axis=1)


def ground(points, faces, material, tint=WHITE, smooth=True):
    """A part of the ground, whose light is a picture that covers the whole garden."""
    points = np.asarray(points, dtype=float).reshape(-1, 3)
    add(points, faces, ground_places(to_world(points)), material, tint, smooth=smooth, way=GROUND)


def prism(outline, low, high, material, axes=None, middle=(0, 0, 0), tint=WHITE, bevel=0.0):
    """A shape cut out of a board, its outline turning like the corners of a floor seen from above."""
    outline = np.asarray(outline, dtype=float)
    axes = np.eye(3) if axes is None else np.asarray(axes)
    middle, size, count = np.asarray(middle, dtype=float), scale_of(material), len(outline)
    centre = outline.mean(axis=0)
    small = centre + (outline - centre) * (1 - bevel)

    def placed(corners, height):
        return np.stack([corners[:, 0], np.full(len(corners), height), corners[:, 1]], axis=1) @ axes.T + middle

    drop = bevel * np.linalg.norm(outline - centre, axis=1).mean()
    for corners, height, order in ((small, high, 1), (small, low, -1)):
        points = placed(np.vstack([centre, corners]), height)
        fan = np.array([[0, 1 + index, 1 + (index + 1) % count][::order] for index in range(count)])
        add(points, fan, np.vstack([centre, corners]) / size, material, tint)
    rings = [(outline, low + drop), (outline, high - drop)]
    if bevel:
        rings = [(small, low), *rings, (small, high)]
    for (lower, bottom), (upper, top) in zip(rings, rings[1:]):
        for index in range(count):
            after = (index + 1) % count
            quad = np.vstack([placed(lower[[index, after]], bottom), placed(upper[[after, index]], top)])
            width = np.linalg.norm(outline[after] - outline[index]) / size
            add(quad, [[0, 1, 2, 3]], [(0, bottom / size), (width, bottom / size), (width, top / size), (0, top / size)], material, tint)


def star(points, outer, inner):
    """The outline of a star."""
    angles = np.pi * np.arange(points * 2) / points
    radii = np.where(np.arange(points * 2) % 2, inner, outer)
    return np.stack([np.sin(angles) * radii, np.cos(angles) * radii], axis=1)


def cards(places, widths, heights, plant, turns=None, leans=0.0, tints=WHITE, lights=1.0, way=LIKE_GROUND, crossed=2):
    """Plants that stand up, each one on `crossed` cards that go through one another."""
    places = np.asarray(places, dtype=float).reshape(-1, 3)
    count = len(places)
    if not count:
        return
    widths, heights, leans, lights = (np.broadcast_to(np.asarray(values, dtype=float), (count,)) for values in (widths, heights, leans, lights))
    turns = RANDOM.random(count) * 2 * math.pi if turns is None else np.broadcast_to(np.radians(turns), (count,))
    tints = np.broadcast_to(np.asarray(tints, dtype=float), (count, 3))
    lean_turn = RANDOM.random(count) * 2 * math.pi
    top = np.stack([np.sin(leans) * np.cos(lean_turn), np.cos(leans), np.sin(leans) * np.sin(lean_turn)], axis=1) * heights[:, None]
    low, high = plants.area(plant)
    for number in range(crossed):
        angle = turns + math.pi * number / crossed
        aside = np.stack([np.cos(angle), np.zeros(count), np.sin(angle)], axis=1) * widths[:, None] / 2
        points = np.stack([places - aside, places + aside, places + aside + top, places - aside + top], axis=1)
        add_cards(points, low, high, tints, lights, way)


def facing_cards(places, ways, sizes, plant, tints=WHITE, lights=1.0, way=OWN, bend=0.0, rolls=None):
    """Leaves or flowers around places, each one facing a direction, `rolls` being how far they lean on a side."""
    places, ways = (np.asarray(values, dtype=float).reshape(-1, 3) for values in (places, ways))
    count = len(places)
    ways = np.broadcast_to(ways, (count, 3))
    ways = ways / np.maximum(np.linalg.norm(ways, axis=1, keepdims=True), 1e-6)
    sizes, lights = (np.broadcast_to(np.asarray(values, dtype=float), (count,)) for values in (sizes, lights))
    tints = np.broadcast_to(np.asarray(tints, dtype=float), (count, 3))
    other = np.where(np.abs(ways[:, 1:2]) > 0.9, np.array([[1.0, 0.0, 0.0]]), UP[None, :])
    aside = np.cross(other, ways)
    aside /= np.linalg.norm(aside, axis=1, keepdims=True)
    above = np.cross(ways, aside)
    roll = RANDOM.random(count) * 2 * math.pi if rolls is None else np.broadcast_to(np.asarray(rolls, dtype=float), (count,))
    first = (np.cos(roll)[:, None] * aside + np.sin(roll)[:, None] * above) * sizes[:, None] / 2
    second = (np.cos(roll)[:, None] * above - np.sin(roll)[:, None] * aside) * sizes[:, None] / 2
    back = ways * (bend * sizes)[:, None]
    points = np.stack([places - first - second - back, places + first - second + back, places + first + second - back, places - first + second + back], axis=1)
    low, high = plants.area(plant)
    add_cards(points, low, high, tints, lights, way)


def add_cards(points, low, high, tints, lights, way):
    count = len(points)
    faces = np.arange(count * 4).reshape(-1, 4)
    places = np.tile([(low[0], low[1]), (high[0], low[1]), (high[0], high[1]), (low[0], high[1])], (count, 1))
    add(points.reshape(-1, 3), faces, places, "plants", np.repeat(tints, 4, axis=0), way=way, light=np.repeat(lights, 4))
