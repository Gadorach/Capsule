"""The pictures of the materials that repeat: grass, stones, wood, walls and water.

Each one is a plain colour with a few drawn marks. Those that the corners of the shapes tint are almost white.
"""
import math

import numpy as np

from .pictures import DRAWN, SUPERSAMPLING, Canvas, around, flat, mixed, noise, painted, places_of, reduced, softened, spaced

TURN = 2 * math.pi


def slab(across, up, half_across, half_up, corner):
    """How far places are inside a rectangle with round corners, in the unit of its sizes."""
    aside, above = np.abs(across) - half_across + corner, np.abs(up) - half_up + corner
    return corner - np.hypot(np.maximum(aside, 0), np.maximum(above, 0)) - np.minimum(np.maximum(aside, above), 0)


def laid(picture, across, up, halves, corner, tone, light, edge):
    """Draws slabs whose upper left edge is in the light, `edge` being its width in pixels."""
    picture = painted(picture, slab(across, up, *halves, corner), light)
    return painted(picture, slab(across - edge / 2, up + edge / 2, halves[0] - edge / 2, halves[1] - edge / 2, corner * 0.8), tone)


def strokes(size, picture, at, rows, count, widths, lengths, colour):
    """Draws long lines that follow `at`, the share of the width each pixel is at, and are thin at their ends."""
    for number in range(count):
        middle, start = (number + 0.5 + 0.6 * (DRAWN.random() - 0.5)) / count, DRAWN.random()
        width, length = (low + (high - low) * DRAWN.random() for low, high in (widths, lengths))
        share = (rows - start) % 1 / length
        half = np.where(share < 1, width / 2 * np.sqrt(np.sin(math.pi * np.clip(share, 0, 1))), -0.01)
        picture = painted(picture, (half - np.abs(around(at - middle))) * size, colour)
    return picture


def grass(size):
    """A few strokes on a plain green. What is above it gives its green."""
    canvas = Canvas(size, colour=(0.95, 0.96, 0.92))
    for number, place in enumerate(spaced(60, 0.095)):
        dark = number % 4 != 3
        colour, angle = (0.70, 0.84, 0.66) if dark else (1.0, 1.0, 1.0), DRAWN.random() * TURN
        length = size * (0.030 + 0.012 * DRAWN.random())
        for lean, share in ((-0.42, 1.0), (0.42, 0.85)) if number % 3 else ((0.0, 1.1),):
            canvas.blade(place * size, angle + lean, length * share, size * 0.0105, colour, bend=0.35 * (lean or 1.0))
    return canvas.finished()


def paving(size):
    """Slabs of four plain tones, each row being moved by half a slab."""
    count = 4
    columns, rows = (values * count for values in places_of(size))
    row = rows.astype(int)
    columns = columns + 0.5 * (row % 2)
    tones = np.array([(0.98, 0.88, 0.69), (0.96, 0.79, 0.57), (0.91, 0.86, 0.76), (0.94, 0.84, 0.62)])
    # Neighbours never have the same tone.
    chosen = tones[(columns.astype(int) % count + 2 * (row % 2) + row // 2) % 4]
    side = size / count
    half = side / 2 - 0.013 * side
    return laid(flat(size, (0.70, 0.58, 0.45)), (columns % 1 - 0.5) * side, (rows % 1 - 0.5) * side, (half, half), 0.05 * side, chosen,
        np.clip(chosen * 1.05 + 0.06, 0, 1), 0.024 * side)


def stone(size):
    """Plain stone with some short strokes, tinted by what shows it."""
    canvas = Canvas(size, colour=(0.96, 0.96, 0.96))
    for number, place in enumerate(spaced(7, 0.28)):
        colour = (0.84, 0.84, 0.87) if number % 2 else (1.0, 1.0, 1.0)
        canvas.leaf(place * size, 0.5 + 0.5 * DRAWN.random(), size * (0.05 + 0.05 * DRAWN.random()), size * 0.013, colour)
    return canvas.finished()


def sand(size):
    """Plain sand with some ripples."""
    canvas = Canvas(size, colour=(1.0, 0.88, 0.60))
    for place in spaced(12, 0.21):
        length = size * (0.10 + 0.06 * DRAWN.random())
        for step in range(2):
            along = np.linspace(-0.5, 0.5, int(length * SUPERSAMPLING * 2))
            for across, wide in zip(place[0] * size + along * length * (1 - 0.35 * step), 0.0065 * size * np.sqrt(np.clip(1 - (2 * along) ** 2, 0, 1))):
                level = (across - place[0] * size) / length * math.pi
                up = place[1] * size + math.cos(level) * size * 0.012 - step * size * 0.020
                thick = np.linspace(-wide / 2, wide / 2, 9)
                canvas.dots(np.full(9, across), up + thick, (0.93, 0.76, 0.46))
    return canvas.finished()


def soil(size):
    """Plain earth with round clods."""
    canvas = Canvas(size, colour=(0.58, 0.37, 0.23))
    for place in spaced(24, 0.155):
        radius, turn = size * (0.026 + 0.026 * DRAWN.random()), DRAWN.random() - 0.5
        middle = place * size
        canvas.disc(middle - (0, radius * 0.22), radius * 1.10, (0.44, 0.27, 0.17), radius * 0.92, turn)
        canvas.disc(middle, radius, (0.68, 0.45, 0.28), radius * 0.80, turn)
        canvas.disc(middle + (-radius * 0.25, radius * 0.28), radius * 0.45, (0.78, 0.55, 0.36), radius * 0.26, turn)
    return canvas.finished()


def gravel(size):
    """Big flat pebbles of four tones."""
    canvas = Canvas(size, colour=(0.66, 0.62, 0.62))
    tones = np.array([(0.95, 0.93, 0.89), (0.80, 0.79, 0.83), (0.93, 0.83, 0.70), (0.86, 0.88, 0.92)])
    for number, place in enumerate(spaced(110, 0.080, tries=20000)):
        radius, turn = size * (0.038 + 0.009 * DRAWN.random()), DRAWN.random() * math.pi
        middle, tone = place * size, tones[number % 4]
        canvas.disc(middle, radius, tone * 0.86, radius * 0.82, turn)
        canvas.disc(middle + (-radius * 0.08, radius * 0.12), radius * 0.86, tone, radius * 0.68, turn)
    return canvas.finished()


WOOD, WOOD_LIGHT, WOOD_LINE = (1.0, 0.92, 0.78), (1.0, 0.97, 0.87), (0.82, 0.67, 0.49)


def wood(size):
    """A plain board that goes up, with a few long lines that go around a knot."""
    columns, rows = places_of(size)
    knot_aside, knot_above = around(columns - 0.62), around(rows - 0.35)
    push = 0.020 * np.sign(knot_aside) * np.exp(-(knot_above / 0.05) ** 2 - np.abs(knot_aside) / 0.04)
    at = columns - push - 0.012 * np.sin(TURN * (rows + 0.2)) - 0.005 * np.sin(TURN * (2 * rows + 0.6))
    picture = flat(size, WOOD)
    for middle, wide in ((0.14, 0.070), (0.86, 0.085)):
        picture = painted(picture, (wide / 2 - np.abs(around(at - middle))) * size, WOOD_LIGHT)
    picture = strokes(size, picture, at, rows, 9, (0.0055, 0.0085), (0.45, 0.90), WOOD_LINE)
    knot = np.hypot(knot_aside / 0.013, knot_above / 0.030)
    picture = painted(picture, (1.0 - knot) * 0.013 * size, WOOD_LINE)
    return painted(picture, (0.60 - knot) * 0.013 * size, (0.92, 0.80, 0.63))


def planks(size):
    """Boards that lie one over the other, each one with its own tone and an edge in the light."""
    count = 4
    columns, rows = places_of(size)
    tones = np.array([1.0, 0.92, 0.97, 0.88])
    picture = np.asarray(WOOD) * 0.94 * tones[(rows * count).astype(int)][..., None]
    for board in range(count):
        for line in (0.27, 0.50, 0.74):
            line += 0.05 * (DRAWN.random() - 0.5)
            start, length, bend = DRAWN.random(), 0.45 + 0.4 * DRAWN.random(), DRAWN.random()
            share = (columns - start) % 1 / length
            half = np.where(share < 1, 0.0038 * np.sqrt(np.sin(math.pi * np.clip(share, 0, 1))), -0.01)
            level = (board + line + 0.025 * np.sin(TURN * (columns + bend))) / count
            picture = painted(picture, (half - np.abs(rows - level)) * size, np.asarray(WOOD_LINE) * tones[board])
        up = rows * count - board
        inside = (up >= 0) & (up < 1)
        picture = np.where((inside & (up < 0.055))[..., None], (1.0, 0.97, 0.87), picture)
        picture = np.where((inside & (up > 0.955))[..., None], (0.50, 0.36, 0.27), picture)
    return picture


def bark(size):
    """Broad strokes that go up, in three browns."""
    columns, rows = places_of(size)
    at = columns - 0.030 * np.sin(TURN * (rows + 0.3)) - 0.012 * np.sin(TURN * (2 * rows + 0.1))
    picture = flat(size, (0.86, 0.80, 0.76))
    picture = strokes(size, picture, at, rows, 6, (0.045, 0.080), (0.45, 0.80), (1.0, 0.95, 0.90))
    return strokes(size, picture, at, rows, 11, (0.018, 0.040), (0.30, 0.70), (0.62, 0.54, 0.54))


def brick(size):
    """Plain bricks four times as wide as they are high, each row moved by half a brick."""
    across_count, up_count = 4, 12
    columns, rows = places_of(size)
    rows, row = rows * up_count, (rows * up_count).astype(int)
    columns = columns * across_count + 0.5 * (row % 2)
    tones = np.array([(0.88, 0.43, 0.30), (0.81, 0.36, 0.26), (0.93, 0.52, 0.36)])
    chosen = tones[DRAWN.integers(0, 3, (up_count, across_count))[row % up_count, columns.astype(int) % across_count]]
    wide, high = size / across_count, size / up_count
    return laid(flat(size, (0.97, 0.88, 0.76)), (columns % 1 - 0.5) * wide, (rows % 1 - 0.5) * high, (wide / 2 - 2.2, high / 2 - 2.2), 3.0, chosen,
        np.clip(chosen * 1.06 + 0.07, 0, 1), 3.0)


def roof_tiles(size):
    """Rounded tiles whose rows overlap, tinted by what shows them."""
    across_count, up_count, fine = 5, 5, 2
    columns, rows = places_of(size * fine)
    colour = np.zeros((size * fine, size * fine, 3))
    tones = np.array([0.95, 0.86, 0.90])
    # From the lowest row to the highest one, each one covering the top of the one below.
    for row in range(-1, up_count + 1):
        moved = columns * across_count + 0.5 * (row % 2)
        across, up = moved % 1 - 0.5, rows * up_count - row
        lip = 0.36 - 0.90 * across ** 2
        tone = tones[(moved.astype(int) % across_count + 2 * (row % up_count)) % 3]
        inside = (up > -lip) & (up < 1.1)
        value = np.where(up + lip < 0.075, 1.0, np.where(np.abs(across) > 0.475, 0.66, tone))
        colour[(up <= -lip) & (up > -lip - 0.085)] = 0.60
        colour[inside] = value[inside][:, None]
    return reduced(colour, fine)


def pool_tiles(size):
    """Small squares of three blues."""
    count = 6
    columns, rows = (values * count for values in places_of(size))
    tones = np.array([(0.42, 0.80, 0.94), (0.52, 0.86, 0.97), (0.36, 0.74, 0.92)])
    chosen = tones[(columns.astype(int) + 2 * rows.astype(int) + (rows.astype(int) // 3)) % 3]
    side = size / count
    return painted(flat(size, (0.93, 0.98, 1.0)), slab((columns % 1 - 0.5) * side, (rows % 1 - 0.5) * side, side * 0.465, side * 0.465, side * 0.06), chosen)


def water(size):
    """Light that dances on the water of a pool: thick white lines around large cells."""
    columns, rows = places_of(size)
    wave_across, wave_up = 0.012 * np.sin(TURN * 3 * rows), 0.012 * np.sin(TURN * 3 * columns)
    away = np.stack([np.hypot(around(columns + wave_across - across), around(rows + wave_up - up)) for across, up in spaced(20, 0.16)])
    nearest = np.partition(away, 1, axis=0)[:2]
    thick = 0.008 + 0.008 * noise(size, 4, 1, chance=DRAWN)
    lines = calm((nearest[1] - nearest[0] < thick).astype(float), size * 0.004)
    share = np.clip((lines - 0.5) * size * 0.012 + 0.5, 0, 1)
    colour = mixed((0.24, 0.72, 0.95), (1.0, 1.0, 1.0), share)
    return np.concatenate([colour, (0.58 + 0.37 * share)[..., None]], axis=2)


def calm(values, reach):
    """Values of a picture that repeats, each one mixed with those around it."""
    steps = np.fft.fftfreq(len(values)) * TURN
    softer = np.exp(-(steps[:, None] ** 2 + steps[None, :] ** 2) * reach ** 2 / 2)
    return np.fft.ifft2(np.fft.fft2(values) * softer).real


def hedge(size):
    """Large leaves drawn on a plain tone, tinted by what shows them."""
    canvas = Canvas(size, colour=(0.86, 0.89, 0.86))
    for place in spaced(17, 0.19):
        angle, length = -math.pi / 2 + (DRAWN.random() - 0.5) * 1.9, size * (0.15 + 0.04 * DRAWN.random())
        canvas.leaf(place * size, angle, length, length * 0.56, (1.0, 1.0, 1.0), dark=(0.93, 0.95, 0.90), border=(0.66, 0.75, 0.68), thick=size * 0.0065)
    return canvas.finished()


def panes(size):
    """What windows show: plain glass with two gleams, between curtains on the left half."""
    columns, rows = places_of(size)
    side = columns * 2 % 1
    picture = mixed((0.36, 0.66, 0.90), (0.55, 0.82, 0.97), softened(rows * 1.2 - 0.1))
    slanted = side + rows * 0.55
    for middle, wide in ((0.66, 0.085), (0.80, 0.030)):
        picture = painted(picture, (wide / 2 - np.abs(slanted - middle)) * size / 2, (0.93, 0.98, 1.0))
    edge = 0.24 + 0.05 * np.cos(rows * math.pi) + 0.012 * np.sin(rows * TURN * 1.5)
    away = np.minimum(side, 1 - side)
    curtain = np.where((columns < 0.5), (edge - away) * size / 2, -9.0)
    picture = painted(picture, curtain + 3.0, (0.86, 0.72, 0.56))
    picture = painted(picture, curtain, (1.0, 0.95, 0.84))
    for fold in (0.34, 0.70):
        picture = painted(picture, np.minimum((0.007 - np.abs(away - edge * fold)) * size / 2, curtain), (0.90, 0.79, 0.64))
    return picture


def shade(size):
    """The soft round shade under a thing."""
    columns, rows = (values * 2 - 1 for values in places_of(size))
    share = softened((1.0 - np.hypot(columns, rows)) / 0.45)
    return np.concatenate([flat(size, (0.15, 0.20, 0.30)), (0.42 * share)[..., None]], axis=2)


def highlight(size):
    """The gleam painted on balls and toys, on a sphere that faces the camera: nothing but two white spots."""
    columns, rows = (values * 2 - 1 for values in places_of(size))
    picture = flat(size, (0.0, 0.0, 0.0))
    for across, up, wide, high in ((-0.44, 0.54, 0.17, 0.10), (-0.66, 0.30, 0.055, 0.045)):
        aside, above = columns - across, rows - up
        turned = (aside * 0.77 + above * 0.64) / wide, (above * 0.77 - aside * 0.64) / high
        picture = painted(picture, (1 - np.hypot(*turned)) * high * size / 2, (1.0, 1.0, 1.0))
    return picture
