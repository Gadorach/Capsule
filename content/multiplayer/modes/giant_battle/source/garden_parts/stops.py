"""What stops the units: the floors they stand on, the walls, the ceilings, and what hides them from a camera."""
import numpy as np

from .making import CEILING, FLOOR, WALLS, add_surface, add_volume, change_surfaces, to_world
from .space import circle, rectangle

# Height of the walls that nothing goes over.
ENDLESS = 27000.0
# Places where a slope arrives at a floor, through which units walk: its middle, its direction and half of its width.
PASSAGES = []
# How far from a passage the walls are cut, before and after it, under it and over it.
AHEAD, UNDER, OVER = 140.0, 300.0, 40.0


def facing(points, height):
    """The same polygon, whose front is up when `height` is positive and down otherwise."""
    points = [np.asarray(point, dtype=float) for point in points]
    normal = np.zeros(3)
    for first, second in zip(points[1:], points[2:]):
        normal += np.cross(first - points[0], second - points[0])
    return points if normal[1] * height > 0 else points[::-1]


def floor(*points):
    """A polygon units stand on, in triangles when it has four corners that are not on the same plane."""
    for piece in pieces(points):
        add_surface(FLOOR, facing(piece, 1))


def ceiling(*points):
    """A polygon that stops what comes from under it."""
    for piece in pieces(points):
        add_surface(CEILING, facing(piece, -1))


def pieces(points):
    if len(points) != 4:
        return [points]
    first, second, third, fourth = (np.asarray(point, dtype=float) for point in points)
    across = np.cross(second - first, third - first)
    is_flat = abs(np.dot(across, fourth - first)) < 1e-3 * np.linalg.norm(across) * max(1.0, np.linalg.norm(fourth - first))
    return [points] if is_flat else [(first, second, third), (first, third, fourth)]


def wall(*points):
    """A polygon that stops what is on the side from which its corners turn like the ones of a floor seen from above."""
    add_surface(WALLS, points)


def solid(corners, low, high, has_ceiling=False, has_floor=True):
    """What stops the units around a column, and what they stand on.

    The corners turn from Z to X seen from above.
    """
    ring = list(corners)
    if has_floor:
        floor(*[(x, high, z) for x, z in ring])
    for (x, z), (next_x, next_z) in zip(ring, ring[1:] + ring[:1]):
        wall((x, low, z), (next_x, low, next_z), (next_x, high, next_z), (x, high, z))
    if has_ceiling:
        ceiling(*[(x, low, z) for x, z in ring])


def box(middle, half, low, high, turn=0.0, has_ceiling=False, has_floor=True):
    """The same for a rectangle seen from above."""
    solid(rectangle(middle, half, turn), low, high, has_ceiling, has_floor)


def passage(start, end, half):
    """Lets units go through the edge of a floor, `end` being where they arrive on it from `start`."""
    start, end = to_world([start, end])
    ahead = (end - start) * [1.0, 0.0, 1.0]
    PASSAGES.append((end, ahead / np.linalg.norm(ahead), half))


def open_passages():
    """Cuts the walls that rise just before the end of a slope, which would stop the units that climb it."""
    def cut(corners):
        pieces = [corners]
        for each in PASSAGES:
            pieces = [part for piece in pieces for part in without(piece, *each)]
        return pieces

    change_surfaces(WALLS, cut)


def without(corners, middle, ahead, half):
    """What is left of an upright rectangle once a passage goes through it, its first two corners being the lowest."""
    corners = np.asarray(corners)
    if len(corners) != 4:
        return [corners]
    (low, high), along = (corners[0][1], corners[2][1]), (corners[1] - corners[0]) * [1.0, 0.0, 1.0]
    length = np.linalg.norm(along)
    is_upright = np.allclose(corners[[0, 1]] + [0.0, high - low, 0.0], corners[[3, 2]], atol=1.0) and abs(corners[1][1] - low) < 1.0
    if not is_upright or length < 1.0 or low > middle[1] or not middle[1] - UNDER < high < middle[1] + OVER:
        return [corners]
    along /= length
    if abs(along @ ahead) > 0.7:
        return [corners]
    first, last = 0.0, length
    aside = np.array([ahead[2], 0.0, -ahead[0]])
    for way, reach in ((ahead, AHEAD), (aside, half)):
        start, speed = (corners[0] - middle) @ way, along @ way
        if abs(speed) < 1e-6:
            if abs(start) > reach:
                return [corners]
            continue
        ends = sorted(((-reach - start) / speed, (reach - start) / speed))
        first, last = max(first, ends[0]), min(last, ends[1])
    if last - first < 1.0:
        return [corners]
    lowest = max(low, middle[1] - UNDER)
    kept = [(0.0, first, low, high), (last, length, low, high), (first, last, low, lowest)]
    return [
        np.array([corners[0] + along * at + [0.0, y - low, 0.0] for at, y in ((start, bottom), (end, bottom), (end, top), (start, top))])
        for start, end, bottom, top in kept if end - start > 1.0 and top - bottom > 1.0
    ]


def ramp(start, end, half, thickness=0.0, sides=True):
    """A slope between two places, `half` being half of its width, with what is under it when it is thick."""
    start, end = (np.asarray(place, dtype=float) for place in (start, end))
    ahead = (end - start) * np.array([1.0, 0.0, 1.0])
    aside = np.array([ahead[2], 0.0, -ahead[0]]) / np.linalg.norm(ahead) * half
    corners = [start - aside, start + aside, end + aside, end - aside]
    floor(*corners)
    passage(start, end, half)
    if thickness:
        under = [corner - [0.0, thickness, 0.0] for corner in corners]
        ceiling(*under)
        if sides:
            for first, second in ((0, 3), (2, 1)):
                wall(under[first], under[second], corners[second], corners[first])
    return corners


def moved_inwards(corners, inset):
    """An outline without hollows whose sides are nearer to its middle."""
    ways = np.roll(corners, -1, axis=0) - corners
    ways /= np.linalg.norm(ways, axis=1, keepdims=True)
    before = np.roll(ways, 1, axis=0)
    # The inside is on the left of each side for corners that turn from Z to X.
    fronts, last_fronts = (np.stack([way[:, 1], -way[:, 0]], axis=1) for way in (ways, before))
    share = inset / np.maximum(1 + np.sum(fronts * last_fronts, axis=1, keepdims=True), 0.2)
    return corners + (fronts + last_fronts) * share


def mound(corners, low, high, inset):
    """A thing with sloped sides that units walk over, its corners turning from Z to X seen from above."""
    corners = np.asarray(corners, dtype=float)
    inner = moved_inwards(corners, inset)
    floor(*[(x, high, z) for x, z in inner])
    for index in range(len(corners)):
        after = (index + 1) % len(corners)
        floor((corners[index][0], low, corners[index][1]), (corners[after][0], low, corners[after][1]), (inner[after][0], high, inner[after][1]),
            (inner[index][0], high, inner[index][1]))


def ball(middle, radius, sides=10):
    """A big ball that lies on the ground, whose top units can stand on."""
    x, y, z = middle
    ring = circle((x, z), radius * 0.9, sides)
    solid(ring, y - radius, y + radius * 0.45, has_floor=False)
    for (first_x, first_z), (next_x, next_z) in zip(ring, ring[1:] + ring[:1]):
        floor((first_x, y + radius * 0.45, first_z), (next_x, y + radius * 0.45, next_z), (x, y + radius, z))


def box_volume(low, high):
    """A box through which the cameras see the thing, from its lowest corner to its highest one, before any turn."""
    corners = to_world([[x, y, z] for x in (low[0], high[0]) for y in (low[1], high[1]) for z in (low[2], high[2])])
    lowest, highest = corners.min(axis=0), corners.max(axis=0)
    add_volume({
        "centre": [round(float(value), 1) for value in (lowest + highest) / 2], "shape": "box",
        "half_size": [round(float(value), 1) for value in (highest - lowest) / 2],
    })


def column_volume(middle, radius, low, high):
    """A column through which the cameras see the thing."""
    centre = to_world([middle[0], (low + high) / 2, middle[1]])[0]
    add_volume({
        "centre": [round(float(value), 1) for value in centre], "shape": "cylinder",
        "half_height": round(float(high - low) / 2, 1), "radius": round(float(radius), 1),
    })
