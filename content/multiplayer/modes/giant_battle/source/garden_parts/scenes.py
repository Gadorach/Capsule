"""Where the toys lie on the lawn: four lists, each one made of small scenes that a child has left there and that take turns.

A scene is a group of toys that come and go together.
The groups that follow each other in a list are far from each other, and the first four are those of the start.
A toy is its kind, its X, its Z and its turn in degrees: it looks along Z at 0 and along X at 90.
"""
import math

import numpy as np

# How many groups are there at the same time, and the ticks after which the oldest one gives its turn to another.
GROUPS_AT_ONCE, TURN_TICKS = 4, 1500
# How far a toy of a circle or of a line is from its exact place, and how much it is turned.
CARELESS, CARELESS_TURN = 45.0, 9.0


def direction(start, end):
    """The turn of a toy that looks from a place to another one."""
    return math.degrees(math.atan2(end[0] - start[0], end[1] - start[1]))


def circle(chance, middle, toys):
    """Toys around a place they look at, each one with its kind, its angle and its distance."""
    result = []
    for kind, angle, reach in toys:
        place = np.array(middle) + reach * np.array([math.sin(math.radians(angle)), math.cos(math.radians(angle))]) + chance.normal(0, CARELESS, 2)
        result.append((kind, *place, direction(place, middle) + chance.normal(0, CARELESS_TURN)))
    return result


def convoy(chance, kind, way, distances):
    """Toys one behind the other along a way, whose first place is the one of the leader."""
    way = np.array(way, dtype=float)
    lengths = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(way, axis=0), axis=1))])

    def at(distance):
        return np.array([np.interp(distance, lengths, way[:, axis]) for axis in (0, 1)])

    result = []
    for distance in distances:
        place = at(distance) + chance.normal(0, CARELESS, 2)
        result.append((kind, *place, direction(at(distance + 300), at(max(0.0, distance - 300))) + chance.normal(0, CARELESS_TURN)))
    return result


def trucks_and_blocks(chance):
    """Trucks that carry, trucks that attack, and what is built with blocks and crates."""
    return (
        # A wall of crates in the middle.
        (
            ("big_crate", -2090, -1140, 12), ("big_crate", -1300, -1310, -7), ("big_crate", -535, -1770, 39), ("wooden_crate", -70, -2280, 52),
            ("wooden_crate", -1560, -610, 24),
        ),
        # A delivery beside the swing.
        (("toy_truck", 8300, 3500, 200), ("big_crate", 8650, 2700, 16), ("wooden_crate", 9150, 3950, 63)),
        # Balls that have come down the slide.
        (("football", 5050, 12900, 0), ("football", 3450, 11500, 70), ("football", 1500, 8900, 140), ("football", -700, 7300, 310)),
        # A truck that turns around a crate, near the flowers.
        (("big_crate", -9700, -1350, 71), ("toy_truck", -8850, -500, 318), ("football", -9150, -2350, 30)),
        # A convoy that leaves the pool.
        convoy(chance, "toy_truck", ((8300, -2300), (6900, -2500), (5700, -3300), (5100, -4600), (5200, -6000), (6100, -7100)), (0, 880, 1980, 2880, 4400)),
        # A fort of blocks that two trucks attack.
        (
            *circle(chance, (-6300, 4300), (
                ("block_tower", 138, 1430), ("toy_blocks", 176, 1520), ("block_tower", 214, 1380), ("toy_blocks", 262, 1500), ("block_tower", 312, 1440),
            )),
            ("toy_truck", -3500, 3650, 283), ("toy_truck", -3250, 4900, 262),
        ),
        # A gate below the terrace.
        (("block_tower", -600, -6300, 33), ("block_tower", 720, -6950, 12), ("toy_truck", -390, -7500, 28)),
        # A corner of crates near the shed.
        (("big_crate", 6100, 6900, 58), ("big_crate", 6830, 7520, 33), ("wooden_crate", 5380, 6420, 71)),
        # Sand carried away from the sandpit.
        (("toy_truck", -8500, -5350, 74), ("toy_truck", -7250, -4800, 58), ("sand_castle", -9500, -5000, 20)),
        # A wall of blocks that is not finished.
        (("block_tower", 3250, 350, 14), ("toy_blocks", 3890, 700, 29), ("toy_blocks", 4400, 1280, 52), ("toy_blocks", 4950, 2420, 118)),
        # A truck that sleeps under the tree.
        (("toy_truck", -9700, 8200, 118), ("wooden_crate", -8900, 8850, 40)),
        # A big crate and a small one, in the way of who comes from the pool.
        (("big_crate", 3100, -6700, 80), ("wooden_crate", 3850, -6300, 35)),
    )


def gnomes_and_flowers(chance):
    """Gnomes who walk, look and fish, and what a gardener leaves behind."""
    return (
        # Gnomes and pots along the flowers.
        (
            ("flower_pot", -11750, 1350, 40), ("garden_gnome", -11450, 1960, 78), ("flower_pot", -11850, 2480, 170), ("garden_gnome", -11300, 3300, 112),
            ("watering_can", -11700, 3950, 64),
        ),
        # Pots that wait for water beside the pool.
        (("flower_pot", 7300, -6700, 0), ("flower_pot", 6650, -6300, 80), ("flower_pot", 7050, -7450, 200), ("watering_can", 5900, -7100, 25)),
        # Two gnomes in front of a crate that is their stage.
        (("big_crate", 700, 7500, 28), ("garden_gnome", 150, 6500, 30), ("garden_gnome", -500, 7050, 74)),
        # A gnome behind two buckets.
        (("sand_bucket", -8300, -3250, 120), ("sand_bucket", -7480, -3620, 20), ("garden_gnome", -8150, -4150, 27)),
        # Gnomes in a circle around a flower.
        circle(chance, (6100, 3300), (
            ("garden_gnome", 22, 950), ("garden_gnome", 71, 880), ("garden_gnome", 142, 1000), ("garden_gnome", 186, 900), ("garden_gnome", 243, 980),
            ("garden_gnome", 312, 930), ("flower_pot", 0, 60),
        )),
        # A corner of crates below the terrace.
        (
            ("big_crate", -1870, -7400, -6), ("big_crate", -1060, -7570, 13), ("big_crate", -350, -7000, 49), ("big_crate", 180, -6270, 66),
            ("wooden_crate", -2520, -7180, 31),
        ),
        # The end of the flowers.
        (("garden_gnome", -11250, 4700, 85), ("flower_pot", -11800, 5150, 250), ("garden_gnome", -11450, 5720, 60), ("flower_pot", -11780, 6900, 10)),
        # A gnome who fishes, his bucket beside him.
        (("garden_gnome", 9000, -3250, 88), ("sand_bucket", 8500, -2500, 205)),
        # Pots beside the path.
        (
            ("flower_pot", 2900, 550, 0), ("flower_pot", 2780, 1290, 95), ("watering_can", 2150, 1750, 25), ("flower_pot", 2960, 2450, 200),
            ("flower_pot", 2850, 3050, 310),
        ),
        # A gnome who hides near the shed.
        (("sand_bucket", 8500, 7300, 285), ("big_crate", 7600, 7650, 18), ("garden_gnome", 8150, 8250, 208)),
        # A gnome who waters under the tree.
        (("garden_gnome", -8600, 9300, 150), ("watering_can", -8300, 8450, 96)),
        # Work that is not finished in the middle of the lawn.
        (("watering_can", -3750, -1550, 222), ("wooden_crate", -2950, -1100, 14), ("flower_pot", -3500, -650, 0)),
    )


def beach_and_match(chance):
    """Castles, buckets, a football match and trucks that come to look."""
    return (
        # A town of sand beside the sandpit.
        (
            ("sand_castle", -9600, -5300, 12), ("sand_castle", -8950, -5800, 100), ("sand_castle", -8240, -5420, 200), ("sand_castle", -9780, -4500, 60),
            ("sand_castle", -8820, -4800, 20), ("sand_castle", -7980, -4600, 310),
        ),
        # A tower and two buckets near the shed.
        (("block_tower", 7000, 7900, 52), ("sand_bucket", 6250, 7300, 130), ("sand_bucket", 7900, 7250, 300)),
        # Balls for the training.
        (("football", 1250, -5750, 0), ("football", 1750, -5050, 80), ("football", 2500, -4700, 160), ("football", 1150, -4300, 250)),
        # A bucket and a ball under the tree.
        (("sand_bucket", -9650, 5800, 0), ("football", -9000, 6250, 45)),
        # A castle between two buckets, in the middle.
        (("sand_bucket", -1500, 500, 75), ("sand_castle", -900, 1050, 20), ("sand_bucket", -350, 450, 190)),
        # The match, a gnome keeping the goal.
        (
            ("block_tower", 8400, 2450, 96), ("block_tower", 8350, 4320, 84), ("garden_gnome", 7950, 3420, 268), ("football", 6950, 3950, 0),
            ("football", 6150, 2700, 80), ("football", 6100, 4700, 160), ("football", 7150, 2650, 290),
        ),
        # A forgotten bucket at the foot of the terrace.
        (("watering_can", 500, -8650, 300), ("sand_bucket", -250, -8150, 40), ("sand_castle", 800, -7750, 0)),
        # Two trucks that go for sand.
        (("toy_truck", -7050, -3650, 244), ("toy_truck", -6050, -2950, 228), ("sand_bucket", -6350, -3950, 215)),
        # Trucks side by side.
        (
            ("toy_truck", -1750, 7250, 204), ("toy_truck", -1180, 7360, 196), ("toy_truck", -590, 7230, 207), ("toy_truck", 480, 7420, 192),
            ("watering_can", -2500, 6950, 80),
        ),
        # A crate that stops two balls.
        (("big_crate", 5500, -1050, 156), ("football", 4950, -1700, 220), ("football", 6250, -850, 20)),
        # A gate of blocks near the flowers.
        (("block_tower", -8250, 3300, 60), ("block_tower", -7350, 4350, 38), ("toy_blocks", -8850, 2750, 75), ("toy_blocks", -6780, 4820, 20)),
        # Castles that look at the pool.
        (("sand_bucket", 8350, -7250, 170), ("sand_castle", 7600, -6900, 110), ("sand_castle", 8150, -6450, 30)),
    )


def every_toy(chance):
    """A little of everything, all the kinds being there."""
    return (
        # Gnomes who march, one behind the other.
        (
            ("garden_gnome", 5480, 2350, 183), ("garden_gnome", 5180, 3420, 172), ("garden_gnome", 5900, 3560, 190), ("garden_gnome", 5230, 4700, 178),
            ("garden_gnome", 5860, 4600, 201),
        ),
        # Pots at the foot of the terrace.
        (("flower_pot", 250, -8850, 30), ("flower_pot", 990, -9020, 110), ("flower_pot", 2170, -8800, 260), ("watering_can", -600, -8700, 75)),
        # A tower that a ball has just missed.
        (("block_tower", -10200, 2700, 71), ("toy_blocks", -9550, 3350, 33), ("football", -9250, 2450, 45)),
        # A castle of sand in the middle, its bucket beside it.
        (("sand_castle", 900, -600, 0), ("sand_bucket", 1550, -150, 60), ("sand_castle", 250, -50, 130)),
        # Crates in a corner of the lawn.
        (("big_crate", 8000, 7700, 22), ("wooden_crate", 7250, 7950, 50), ("wooden_crate", 7900, 6950, 8)),
        # A small town that a truck attacks.
        (
            ("block_tower", 6150, -6350, 14), ("sand_castle", 6720, -6900, 50), ("sand_bucket", 6600, -5450, 260), ("block_tower", 7050, -6150, 63),
            ("toy_truck", 4850, -5650, 108),
        ),
        # Water and blocks under the tree.
        (("watering_can", -8800, 9200, 330), ("toy_blocks", -9500, 8500, 20), ("toy_blocks", -9300, 7850, 71)),
        # A spiral of crates that hides a gnome.
        circle(chance, (-6900, -3500), (
            ("wooden_crate", 4, 880), ("wooden_crate", 50, 960), ("big_crate", 97, 1120), ("big_crate", 141, 1250), ("wooden_crate", 177, 1360),
            ("big_crate", 212, 1460), ("garden_gnome", 0, 50),
        )),
        # A tower beside the end of the path.
        (("block_tower", 1300, 7700, 55), ("sand_bucket", 2350, 7450, 130), ("football", 1850, 8450, 0)),
        # A bucket that watches the pool.
        (("sand_bucket", 8700, -2100, 0), ("garden_gnome", 8200, -2850, 62)),
        # Two trucks that have met.
        (("toy_truck", -2650, 3150, 48), ("toy_truck", -2180, 3580, 224), ("football", -1750, 2750, 0)),
        # A guard near the sandpit.
        (("block_tower", -5900, -7500, 26), ("toy_blocks", -5150, -7150, 60), ("garden_gnome", -6050, -6650, 12)),
    )


LISTS = (trucks_and_blocks, gnomes_and_flowers, beach_and_match, every_toy)


def groups(number):
    """The groups of a list, in the order in which they take turns."""
    return LISTS[number](np.random.default_rng(100 + number))
