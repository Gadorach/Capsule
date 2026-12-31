"""Places and turns in the space of the game, whose height is Y and whose Z goes from the house to the shed.

Thirty units are a centimetre: a borg is about two hundred units high.
"""
import math

import numpy as np

UP = np.array([0.0, 1.0, 0.0])


def turned(degrees):
    """A turn around the height."""
    cosine, sine = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return np.array([[cosine, 0, sine], [0, 1, 0], [-sine, 0, cosine]])


def tilted(degrees):
    """A turn around X, which lowers what is ahead along Z."""
    cosine, sine = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return np.array([[1, 0, 0], [0, cosine, -sine], [0, sine, cosine]])


def rolled(degrees):
    """A turn around Z, which raises what is along X."""
    cosine, sine = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return np.array([[cosine, -sine, 0], [sine, cosine, 0], [0, 0, 1]])


def unit(vector):
    """The same direction, of length 1."""
    vector = np.asarray(vector, dtype=float)
    return vector / max(np.linalg.norm(vector), 1e-9)


def axes_along(direction, up=UP):
    """Axes whose second one goes along a direction, the third one being as high as it can."""
    ahead = unit(direction)
    side = np.cross(ahead, up)
    if np.linalg.norm(side) < 1e-6:
        side = np.array([1.0, 0.0, 0.0])
    side = unit(side)
    return np.stack([side, ahead, np.cross(side, ahead)], axis=1)


def circle(middle, radius, sides, turn=0.0, depth=None):
    """Corners around a middle seen from above, in the order in which they turn from Z to X."""
    angles = math.radians(turn) + 2 * math.pi * np.arange(sides) / sides
    return [(middle[0] + radius * math.sin(angle), middle[1] + (depth or radius) * math.cos(angle)) for angle in angles]


def rectangle(middle, half, turn=0.0):
    """Corners of a rectangle seen from above, in the same order."""
    way = turned(turn)
    corners = ((-half[0], half[1]), (half[0], half[1]), (half[0], -half[1]), (-half[0], -half[1]))
    places = [way @ np.array([x, 0.0, z]) for x, z in corners]
    return [(middle[0] + place[0], middle[1] + place[2]) for place in places]


def curve_point(before, start, end, after, share):
    """A point of the smooth curve through four places, at a share of the way from the second to the third."""
    square = (2 * before - 5 * start + 4 * end - after) * share ** 2
    cube = (3 * start - before - 3 * end + after) * share ** 3
    return 0.5 * (2 * start + (end - before) * share + square + cube)


def to_blender(points):
    """The game has its height along Y, Blender along Z."""
    points = np.asarray(points, dtype=float).reshape(-1, 3)
    return np.stack([points[:, 0], -points[:, 2], points[:, 1]], axis=1)
