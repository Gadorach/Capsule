"""The sun of the afternoon and the light of the sky."""
import math

import bpy
from mathutils import Vector

from .making import LIGHTS, PAINTED_LIGHTS, collection
from .space import unit

# Direction the sun is seen in, which leaves the shadows on the side of the house and of the pool.
TOWARDS_SUN = unit((-0.32, 0.88, 0.46))
WARM, BLUE, GREEN = (1.0, 0.95, 0.84), (0.74, 0.86, 1.0), (0.80, 0.95, 0.72)
SUN_ENERGY, SKY_STRENGTH = 2.45, 0.98
# Angle of the sun, which softens the edges of the shadows.
SUN_ANGLE = 3.0


def add_sun(name, role, energy, colour, towards):
    sun = bpy.data.objects.new(name, bpy.data.lights.new(name, "SUN"))
    sun.data.energy, sun.data.color, sun.data.angle = energy, colour, math.radians(SUN_ANGLE)
    x, y, z = towards
    # A sun shines along the opposite of its own height.
    sun.rotation_euler = Vector((x, -z, y)).to_track_quat("Z", "Y").to_euler()
    sun.location = (0, 0, 20000)
    collection(role).objects.link(sun)


def make_lights():
    """The light that is painted on the garden, and the one the units receive."""
    world = bpy.data.worlds.new("day")
    world.use_nodes = True
    background = world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (*BLUE, 1.0)
    background.inputs["Strength"].default_value = SKY_STRENGTH
    bpy.context.scene.world = world
    add_sun("day", PAINTED_LIGHTS, SUN_ENERGY, WARM, TOWARDS_SUN)
    add_sun("units", LIGHTS, 1.0, WARM, TOWARDS_SUN)
    # The sky and the grass send light back on every side of the units.
    add_sun("units_sky", LIGHTS, 0.42, BLUE, (0.6, 0.7, -0.6))
    add_sun("units_left", LIGHTS, 0.36, BLUE, (-0.8, 0.3, -0.5))
    add_sun("units_right", LIGHTS, 0.36, GREEN, (0.9, 0.15, 0.4))
