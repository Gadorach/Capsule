"""What every picture of the garden is made of: flat tones, strokes and leaves with clean borders.

Pictures are arrays of numbers from 0 to 1 whose first row is the lowest one, as Blender keeps them.
"""
import math

import numpy as np

# The first one places things in the garden, the second one draws the pictures: neither changes what the other one gives.
RANDOM, DRAWN = np.random.default_rng(20), np.random.default_rng(31)
CHANNELS = 3
# Pixels drawn for each pixel of a picture along a side, which smooths its edges.
SUPERSAMPLING = 3
# Turns of the filling of the colours around what is opaque.
BLEED_TURNS = 12


def noise(size, cells, octaves=4, stretch=(1, 1), chance=RANDOM):
    """Soft noise from 0 to 1 that repeats at its edges, `stretch` multiplying its cells down and across."""
    total, weight = np.zeros((size, size)), 0.0
    for octave in range(octaves):
        counts = [max(1, cells * 2 ** octave * share) for share in stretch]
        grid = chance.random(counts)
        (low_row, high_row, down), (low_column, high_column, across) = (softened_steps(size, count) for count in counts)
        top = grid[np.ix_(low_row, low_column)] * (1 - across) + grid[np.ix_(low_row, high_column)] * across
        bottom = grid[np.ix_(high_row, low_column)] * (1 - across) + grid[np.ix_(high_row, high_column)] * across
        total += (top * (1 - down[:, None]) + bottom * down[:, None]) / 2 ** octave
        weight += 1 / 2 ** octave
    return total / weight


def softened_steps(size, count):
    """For each pixel of a side, the cells before and after it and the share of the second one."""
    steps = np.arange(size) * count / size
    low = steps.astype(int)
    share = steps - low
    return low, (low + 1) % count, share * share * (3 - 2 * share)


def spread(values, contrast=1.0):
    """The same values over the whole range from 0 to 1, `contrast` pushing them away from the middle."""
    low, high = values.min(), values.max()
    return np.clip(((values - low) / (high - low) - 0.5) * contrast + 0.5, 0, 1)


def mixed(first, second, share):
    """A colour that goes from one to the other where `share` goes from 0 to 1."""
    share = np.asarray(share)[..., None]
    return np.asarray(first, dtype=float) * (1 - share) + np.asarray(second, dtype=float) * share


def softened(share):
    """A share from 0 to 1 that starts and ends slowly."""
    share = np.clip(share, 0, 1)
    return share * share * (3 - 2 * share)


def flat(size, colour=(1.0, 1.0, 1.0)):
    """A single tone, for what the colours of the corners paint."""
    return np.tile(np.asarray(colour, dtype=float), (size, size, 1))


def places_of(size):
    """How far each pixel is across and up, from 0 to 1."""
    rows, columns = (np.mgrid[0:size, 0:size] + 0.5) / size
    return columns, rows


def around(distance):
    """A distance on a picture that repeats, whose side is 1."""
    return (distance + 0.5) % 1 - 0.5


def painted(picture, inside, colour):
    """The picture with a flat tone where `inside`, a distance in pixels, is above 0, its border being smooth."""
    return mixed(picture, colour, np.clip(inside + 0.5, 0, 1))


def spaced(count, least, chance=DRAWN, tries=4000):
    """Places in a picture that repeats, whose side is 1, none being nearer to another one than `least`."""
    places = []
    for place in chance.random((tries, 2)):
        if all(np.hypot(*around(place - other)) >= least for other in places):
            places.append(place)
            if len(places) == count:
                break
    return np.array(places)


def reduced(picture, factor=SUPERSAMPLING):
    """A smaller picture whose pixels are the averages of squares of pixels."""
    height, width = picture.shape[0] // factor, picture.shape[1] // factor
    squares = picture.reshape(height, factor, width, factor, -1)
    if picture.shape[2] == CHANNELS:
        return squares.mean(axis=(1, 3))
    # Transparent pixels do not change the colour.
    alpha = squares[..., CHANNELS:]
    weight = alpha.sum(axis=(1, 3))
    colour = (squares[..., :CHANNELS] * alpha).sum(axis=(1, 3)) / np.maximum(weight, 1e-6)
    return np.concatenate([colour, weight / factor ** 2], axis=2)


def bled(picture):
    """The same picture, whose transparent pixels have the colour of the nearest opaque ones."""
    colour, known = picture[..., :CHANNELS].copy(), picture[..., CHANNELS] > 0.02
    colour[~known] = 0
    for _ in range(BLEED_TURNS):
        total, count = np.zeros_like(colour), np.zeros(known.shape)
        for down, across in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            total += np.roll(colour * known[..., None], (down, across), axis=(0, 1))
            count += np.roll(known, (down, across), axis=(0, 1))
        new = ~known & (count > 0)
        colour[new] = total[new] / count[new][:, None]
        known |= new
    if (~known).any():
        colour[~known] = colour[known].mean(axis=0)
    return np.concatenate([colour, picture[..., CHANNELS:]], axis=2)


class Canvas:
    """A picture flat shapes are drawn on, the last ones hiding the first ones."""

    def __init__(self, width, height=None, colour=None, repeats_across=True, repeats_up=True):
        self.width, self.height = width * SUPERSAMPLING, (height or width) * SUPERSAMPLING
        self.repeats_across, self.repeats_up = repeats_across, repeats_up
        self.pixels = np.zeros((self.height, self.width, CHANNELS + 1))
        if colour is not None:
            self.pixels[..., :CHANNELS] = colour
            self.pixels[..., CHANNELS] = 1

    def dots(self, across, up, colours):
        """Draws points, whose places are in pixels of the finished picture."""
        columns = np.floor(np.asarray(across) * SUPERSAMPLING).astype(int).ravel()
        rows = np.floor(np.asarray(up) * SUPERSAMPLING).astype(int).ravel()
        colours = np.broadcast_to(np.asarray(colours, dtype=float), (*np.shape(across), CHANNELS)).reshape(-1, CHANNELS)
        columns = columns % self.width if self.repeats_across else columns
        rows = rows % self.height if self.repeats_up else rows
        inside = (columns >= 0) & (columns < self.width) & (rows >= 0) & (rows < self.height)
        columns, rows, colours = columns[inside], rows[inside], colours[inside]
        self.pixels[rows, columns, :CHANNELS] = colours
        self.pixels[rows, columns, CHANNELS] = 1

    def shape(self, place, angle, length, width, outline, bend=0.0):
        """The points of a long shape that starts at a place, how far along each one is, and on which side.

        `outline` gives the share of the width at each share of the length.
        """
        steps, sides = (int(math.ceil(size * SUPERSAMPLING * 1.5)) + 2 for size in (length, width))
        along, aside = np.linspace(0, 1, steps)[:, None], np.linspace(-0.5, 0.5, sides)[None, :]
        ahead = length * along * np.ones_like(aside)
        beside = length * bend * along ** 2 + width * aside * outline(along)
        cosine, sine = math.cos(angle), math.sin(angle)
        return place[0] + ahead * cosine - beside * sine, place[1] + ahead * sine + beside * cosine, along * np.ones_like(aside), aside * np.ones_like(along)

    def blade(self, place, angle, length, width, colour, bend=0.0, base=None, base_share=0.24):
        """A thick pointed blade, `angle` going from the right to the top, whose foot can have another tone."""
        across, up, along, _ = self.shape(place, angle, length, width,
            lambda share: (1 - share ** 2.4) * (0.72 + 0.28 * np.sin(math.pi * np.clip(share * 1.6, 0, 1))), bend)
        colours = np.where((along < base_share)[..., None], np.asarray(colour if base is None else base, dtype=float), np.asarray(colour, dtype=float))
        self.dots(across, up, colours)

    def leaf(self, place, angle, length, width, colour, dark=None, vein=None, border=None, thick=2.0, roundness=0.75):
        """A leaf with one half in the shade, a vein in its middle and a line around it, each one where it has a colour."""
        way = np.array([math.cos(angle), math.sin(angle)])

        def outline(share):
            return np.sin(math.pi * share ** 0.85) ** roundness

        if border is not None:
            across, up, _, _ = self.shape(np.asarray(place) - way * thick, angle, length + 2 * thick, width + 2 * thick, outline)
            self.dots(across, up, border)
        across, up, _, aside = self.shape(place, angle, length, width, outline)
        colours = np.where((aside < 0)[..., None], np.asarray(colour if dark is None else dark, dtype=float), np.asarray(colour, dtype=float))
        self.dots(across, up, colours)
        if vein is not None:
            across, up, _, _ = self.shape(np.asarray(place) + way * length * 0.06, angle, length * 0.72, thick * 1.3, lambda share: 1 - share ** 3)
            self.dots(across, up, vein)

    def disc(self, place, radius, colour, height=None, turn=0.0):
        """A flat round shape, which can be wider than it is high."""
        count = int(math.ceil(radius * SUPERSAMPLING * 3)) + 2
        across, up = np.meshgrid(np.linspace(-1, 1, count), np.linspace(-1, 1, count))
        inside = across ** 2 + up ** 2 <= 1
        across, up = across[inside] * radius, up[inside] * (height or radius)
        self.dots(place[0] + across * math.cos(turn) - up * math.sin(turn), place[1] + across * math.sin(turn) + up * math.cos(turn), colour)

    def finished(self, has_holes=False):
        """The picture, with its opacity when it has holes."""
        picture = reduced(self.pixels)
        return bled(picture) if has_holes else np.clip(picture[..., :CHANNELS], 0, 1)
