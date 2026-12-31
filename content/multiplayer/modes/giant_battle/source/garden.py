"""Makes the giant garden in Blender: the garden of a house, seen from the height of the toys that fight in it.

blender --background --python garden.py -- garden.blend
Shapes are made here in the space of the game, whose height is Y, and turned towards the one of Blender when they are kept.
"""
import sys
from pathlib import Path

import bpy

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

from garden_parts import (  # noqa: E402
    daylight, flowers, house, kennel, lawn, play, pool, sandpit, shed, stops, surroundings, terrace, tree,
)

OUTPUT = Path(sys.argv[sys.argv.index("--") + 1]).resolve()


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    lawn.make_lawn()
    lawn.make_path()
    house.make_house()
    terrace.make_terrace()
    kennel.make_kennel_corner()
    pool.make_pool_corner()
    play.make_play()
    tree.make_tree()
    play.make_bridge((tree.TREE[0] + tree.RIGHT - play.AT_EDGE, tree.GROUND + tree.DECK - 4, tree.TREE[1]),
        (play.TOWER[0] - play.HALF - 40, play.DECK - 4, play.TOWER[1] - play.BRIDGE_ASIDE))
    sandpit.make_sandpit()
    flowers.make_flowers()
    shed.make_shed_corner()
    surroundings.make_surroundings()
    stops.open_passages()
    # Nothing grows under what has been made before.
    lawn.make_tufts()
    daylight.make_lights()
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(OUTPUT), compress=True)


main()
