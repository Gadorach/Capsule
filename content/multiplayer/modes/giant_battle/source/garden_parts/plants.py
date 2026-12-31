"""The picture of everything that has the outline of a plant, in square cells, the one of the horizon and the one of the sky.

A plant is made of a few large shapes in two or three plain tones.
"""
import math

import numpy as np

from .pictures import CHANNELS, DRAWN, SUPERSAMPLING, Canvas, bled, mixed, reduced, softened

# Cells along a side of the picture of the plants.
CELLS = 4
# Share of a cell left empty around a plant, so that its neighbours are never seen.
MARGIN = 0.03
# Column and row of the cell of each plant, from the lower left corner.
PLACES = {
    "tuft": (0, 0), "tall_tuft": (1, 0), "fan": (2, 0), "clover": (3, 0),
    "daisy": (0, 1), "tulip": (2, 1), "poppy": (3, 1),
    "branch": (0, 2), "stem": (1, 2), "fern": (3, 2), "lavender": (3, 3),
}
LIGHT, GREEN, DARK = np.array([0.60, 0.85, 0.40]), np.array([0.43, 0.74, 0.33]), np.array([0.28, 0.57, 0.32])
# The leaves that take the greens of what shows them.
PALE, PALE_SHADE, PALE_BORDER = (1.0, 1.0, 1.0), (0.90, 0.93, 0.87), (0.62, 0.74, 0.62)
UP = math.pi / 2


def area(plant):
    """The corners of the cell of a plant in the picture, from 0 to 1."""
    column, row = PLACES[plant]
    low = np.array([column + MARGIN, row + MARGIN]) / CELLS
    high = np.array([column + 1 - MARGIN, row + 1 - MARGIN]) / CELLS
    return low, high


def plants(size):
    """All the plants, each one in its cell."""
    cell = size // CELLS
    whole = np.zeros((size, size, CHANNELS + 1))
    drawings = {
        "tuft": tuft, "tall_tuft": tall_tuft, "fan": fan, "clover": clover, "daisy": daisy, "tulip": tulip,
        "poppy": poppy, "branch": branch, "stem": stem, "fern": fern, "lavender": lavender,
    }
    for name, draw in drawings.items():
        canvas = Canvas(cell, repeats_across=False, repeats_up=False)
        draw(canvas, cell)
        column, row = PLACES[name]
        whole[row * cell:(row + 1) * cell, column * cell:(column + 1) * cell] = canvas.finished(has_holes=True)
    return whole


def standing_blades(canvas, size, blades, tones=(GREEN, LIGHT), base=DARK):
    """Thick blades that stand on the bottom of a cell, given by where they start, their lean, length and width."""
    for number, (across, lean, length, width) in enumerate(blades):
        canvas.blade((size * across, size * 0.01), UP - lean, size * length, size * width, tones[number % len(tones)], bend=-0.22 * np.sign(lean), base=base)


def tuft(canvas, size):
    standing_blades(canvas, size, (
        (0.44, -0.20, 0.82, 0.17), (0.56, 0.17, 0.92, 0.17), (0.41, -0.50, 0.62, 0.16), (0.59, 0.48, 0.66, 0.16), (0.50, 0.02, 0.70, 0.18),
        (0.46, -0.36, 0.42, 0.15), (0.55, 0.34, 0.44, 0.15),
    ))


def tall_tuft(canvas, size):
    standing_blades(canvas, size, (
        (0.47, -0.10, 0.96, 0.125), (0.54, 0.14, 0.88, 0.125), (0.44, -0.32, 0.74, 0.12), (0.57, 0.34, 0.70, 0.12), (0.51, 0.03, 0.66, 0.13),
        (0.45, -0.52, 0.48, 0.12), (0.56, 0.54, 0.46, 0.12),
    ))


def pale_leaf(canvas, size, place, angle, length, width):
    canvas.leaf((size * place[0], size * place[1]), angle, size * length, size * width, PALE, dark=PALE_SHADE, border=PALE_BORDER, thick=size * 0.013)


def fan(canvas, size):
    """Five leaves that leave the same place."""
    for lean, length in ((1.15, 0.46), (-1.15, 0.46), (0.60, 0.60), (-0.60, 0.60), (0.0, 0.70)):
        pale_leaf(canvas, size, (0.5, 0.16), UP - lean, length, 0.27)


def branch(canvas, size):
    """Large leaves around a middle."""
    for count, away, length, turn in ((8, 0.10, 0.36, 0.0), (5, 0.02, 0.32, 0.5)):
        for angle in turn + 2 * math.pi * np.arange(count) / count + UP:
            pale_leaf(canvas, size, (0.5 + away * math.cos(angle), 0.5 + away * math.sin(angle)), angle, length, 0.23)


def clover(canvas, size):
    """Three clovers with three round leaves each."""
    for across, up, wide, tone in ((0.30, 0.42, 0.115, GREEN), (0.72, 0.50, 0.115, GREEN), (0.50, 0.74, 0.13, LIGHT)):
        middle = np.array([across, up]) * size
        way = middle - (size * 0.5, 0)
        canvas.blade((size * 0.5, 0), math.atan2(way[1], way[0]), np.hypot(*way) * 1.25, size * 0.040, DARK)
        for angle in UP + 2 * math.pi * np.arange(3) / 3:
            canvas.disc(middle + size * wide * 0.95 * np.array([math.cos(angle), math.sin(angle)]), size * wide, DARK)
        for angle in UP + 2 * math.pi * np.arange(3) / 3:
            canvas.disc(middle + size * wide * 0.95 * np.array([math.cos(angle), math.sin(angle)]), size * (wide - 0.018), tone)


def head(canvas, size, petals, length, width, colour, dark, heart, heart_colour, roundness=0.6):
    """A flower seen from its front: one row of petals and a plain heart."""
    middle = np.array([size / 2, size / 2])
    for angle in UP + 2 * math.pi * np.arange(petals) / petals:
        canvas.leaf(middle, angle, size * length, size * width, colour, border=dark, thick=size * 0.012, roundness=roundness)
    canvas.disc(middle, size * (heart + 0.016), np.asarray(heart_colour) * 0.80)
    canvas.disc(middle, size * heart, heart_colour)


def daisy(canvas, size):
    head(canvas, size, 6, 0.465, 0.30, (1.0, 1.0, 1.0), (0.80, 0.84, 0.96), 0.13, (1.0, 0.80, 0.12), 0.45)


def stalk(canvas, size, top, width=0.040, colour=DARK):
    """A straight stalk from the bottom of a cell."""
    across, up, _, _ = canvas.shape((size * 0.5, 0.0), UP, size * top, size * width, np.ones_like)
    canvas.dots(across, up, colour)


def stem(canvas, size):
    """A plain green, for a card as narrow as a stalk."""
    canvas.pixels[:] = (*GREEN, 1.0)


def tulip(canvas, size):
    stalk(canvas, size, 0.62)
    for lean, length in ((-0.42, 0.56), (0.42, 0.62)):
        canvas.blade((size * 0.5, 1.0), UP - lean, size * length, size * 0.15, GREEN, bend=-0.3 * np.sign(lean), base=DARK)
    for lean in (-0.34, 0.34):
        canvas.leaf((size * 0.5, size * 0.55), UP - lean, size * 0.42, size * 0.27, (0.98, 0.66, 0.08))
    canvas.leaf((size * 0.5, size * 0.54), UP, size * 0.40, size * 0.28, (1.0, 0.82, 0.16))


def poppy(canvas, size):
    stalk(canvas, size, 0.70, 0.030)
    standing_blades(canvas, size, ((0.47, -0.55, 0.40, 0.11), (0.53, 0.55, 0.44, 0.11)), (GREEN,))
    for lean, colour in ((-0.80, (0.86, 0.12, 0.10)), (0.80, (0.86, 0.12, 0.10)), (-0.28, (0.98, 0.24, 0.16)), (0.30, (0.98, 0.24, 0.16))):
        canvas.leaf((size * 0.5, size * 0.58), UP - lean, size * 0.38, size * 0.32, colour, roundness=0.45)
    canvas.disc((size * 0.5, size * 0.66), size * 0.055, (0.24, 0.12, 0.20))


def fern(canvas, size):
    """Broad blades that fall on each side."""
    for lean, length, tone in ((0.86, 0.50, GREEN), (-0.86, 0.50, GREEN), (0.48, 0.68, LIGHT), (-0.48, 0.68, LIGHT), (0.18, 0.88, GREEN), (-0.14, 0.92, LIGHT)):
        canvas.blade((size * 0.5, size * 0.01), UP - lean, size * length, size * 0.15, tone, bend=-0.30 * np.sign(lean), base=DARK)


def lavender(canvas, size):
    """Stalks with pairs of round flowers, the leaves being at their feet."""
    standing_blades(canvas, size, ((0.45, -0.42, 0.44, 0.09), (0.55, 0.42, 0.46, 0.09), (0.50, 0.02, 0.40, 0.09)))
    for lean, length in ((-0.36, 0.80), (0.36, 0.82), (-0.13, 0.94), (0.15, 0.92)):
        way = np.array([math.sin(lean), math.cos(lean)])
        canvas.blade((size * 0.5, 0.0), UP - lean, size * length, size * 0.030, DARK, base_share=1.0)
        for number, share in enumerate((0.56, 0.68, 0.80, 0.91, 1.0)):
            place, reach = size * (np.array([0.5, 0.0]) + way * length * share), size * (0.050 - 0.005 * number)
            for side in (-1, 1) if number < 4 else (0,):
                canvas.disc(place + side * reach * 0.85 * np.array([way[1], -way[0]]), reach, (0.72, 0.52, 0.98) if side < 0 else (0.56, 0.38, 0.88))


HAZE = np.array([0.78, 0.90, 0.98])


def horizon(width, height):
    """The trees and the houses of the neighbours in three plain layers, with nothing above them."""
    canvas = Canvas(width, height, repeats_up=False)
    for depth, share in enumerate((0.66, 0.46, 0.24)):
        dark, light = (mixed(np.array(tone), HAZE, share) for tone in ((0.26, 0.58, 0.30), (0.44, 0.76, 0.32)))
        for start in np.arange(0, width, width / 10) + DRAWN.random(10) * width / 14:
            if DRAWN.random() < 0.40 and depth < 2:
                house(canvas, start, height, share)
            else:
                crown(canvas, start, height * (0.42 + 0.34 * DRAWN.random()) * (1 - 0.12 * depth), height, dark, light)
        # The hedge that joins them.
        for start in np.arange(0, width, height * 0.16):
            canvas.disc((start, height * 0.08), height * (0.12 + 0.04 * DRAWN.random()), dark)
        canvas.pixels[: int(canvas.height * (0.12 - 0.02 * depth)), :] = (*dark, 1.0)
    return bled(reduced(canvas.pixels))


def crown(canvas, across, top, height, dark, light):
    """A tree of the horizon: round masses with their light side."""
    wide, lumps = height * (0.24 + 0.16 * DRAWN.random()), []
    for number in range(7):
        angle = 2 * math.pi * number / 7
        lumps.append((across + math.cos(angle) * wide * 0.62, top * 0.62 + math.sin(angle) * top * 0.20, wide * (0.42 + 0.16 * DRAWN.random())))
    lumps.append((across, top * 0.62, wide * 0.66))
    for x, y, radius in lumps:
        canvas.disc((x, y), radius, dark)
    canvas.disc((across, top * 0.24), wide * 0.30, dark, top * 0.30)
    for x, y, radius in lumps:
        canvas.disc((x - radius * 0.20, y + radius * 0.24), radius * 0.66, light)


def house(canvas, across, height, share):
    """A house of the horizon: a wall, a roof, windows and a chimney."""
    scale = height * (0.9 + 0.3 * DRAWN.random())
    half, wall, ridge = scale * 0.42, height * 0.44, height * 0.74
    wall_colour = [(1.0, 0.93, 0.80), (1.0, 0.84, 0.68), (0.92, 0.95, 1.0)][DRAWN.integers(0, 3)]
    roof_colour = [(0.88, 0.40, 0.28), (0.44, 0.52, 0.72), (0.80, 0.46, 0.30)][DRAWN.integers(0, 3)]

    def fill(left, right, low, high, colour, slope=0.0):
        for row in np.arange(low, high, 0.3):
            inset = slope * (row - low)
            columns = np.arange(left + inset, right - inset, 0.3)
            canvas.dots(columns, np.full(len(columns), row), mixed(np.asarray(colour), HAZE, share))

    fill(across + half * 0.45, across + half * 0.62, wall, ridge * 1.08, (0.86, 0.50, 0.40))
    fill(across - half, across + half, 0, wall, wall_colour)
    fill(across - half * 1.12, across + half * 1.12, wall, ridge, roof_colour, 0.55 * half / (ridge - wall))
    for window in (-0.55, 0.0, 0.55):
        fill(across + half * (window - 0.13), across + half * (window + 0.13), wall * 0.50, wall * 0.84, (0.40, 0.66, 0.90))


def sky(width, height):
    """The sky all around, from the horizon to its top, with clouds made of round masses that are flat below."""
    rows = np.linspace(0, 1, height)[:, None]
    colour = mixed((0.76, 0.93, 1.0), (0.22, 0.58, 0.96), np.repeat(softened(rows ** 0.7), width, axis=1))
    clouds = Canvas(width, height, repeats_up=False)
    white, shade = (1.0, 1.0, 1.0), (0.84, 0.92, 1.0)
    for across, up, scale in ((0.07, 0.25, 0.52), (0.30, 0.20, 0.34), (0.45, 0.33, 0.56), (0.66, 0.22, 0.36), (0.80, 0.36, 0.44)):
        cloud(clouds, across * width, up * height, height * 0.075 * scale, white, shade)
    picture = reduced(clouds.pixels)
    return mixed(colour, picture[..., :CHANNELS], picture[..., CHANNELS])


def cloud(canvas, across, up, scale, white, shade):
    """Round masses above a flat line, white above and shaded below."""
    lumps = ((-2.4, 0.35, 0.75), (-1.35, 0.80, 1.05), (0.0, 1.10, 1.40), (1.30, 0.75, 1.10), (2.45, 0.30, 0.75))
    drawn = Canvas(canvas.width // SUPERSAMPLING, canvas.height // SUPERSAMPLING, repeats_up=False)
    for lift, colour in ((0.0, shade), (0.42, white)):
        for aside, above, radius in lumps:
            drawn.disc((across + aside * scale * 1.25, up + (above + lift) * scale), radius * scale * (1.0 if not lift else 0.90), colour)
    # Nothing is left below the flat line.
    drawn.pixels[: int(up * SUPERSAMPLING)] = 0
    inside = drawn.pixels[..., CHANNELS] > 0
    canvas.pixels[inside] = drawn.pixels[inside]
