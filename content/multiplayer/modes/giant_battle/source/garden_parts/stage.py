"""What the game reads beside the model: how its materials are drawn, and the stage with its starting places."""
import numpy as np

from . import lawn, scenes
from .materials import GROUND_SIDE, LOOKS

# The game keeps the middle of a unit 350 inside these limits, which is in front of the hedges and of the house even after a leap through them.
BOUNDS = ((-15250.0, -300.0, -15500.0), (15250.0, 9000.0, 15250.0))
TERRACE_TOP = 240.0
# Camps of the two teams, eight places each, that face the lawn: the terrace, and the grass between the slide and the shed.
CAMPS = (
    ((-4300, -11300), (-3400, -12100), (-2500, -11300), (-1600, -12100), (-700, -11300), (200, -12100), (1100, -11300), (2000, -12100)),
    ((4600, 11500), (5200, 10600), (5800, 11500), (6400, 10600), (7000, 11500), (7600, 10600), (8200, 11500), (8800, 10600)),
)
# One place in each part of the garden.
SPREAD = (
    (-12600, -10500), (-2400, -10800), (6400, -10600), (12200, -10400), (8500, -5400), (-9400, -7400), (-3800, -5400), (2000, -2600),
    (7600, 600), (-10900, 200), (-4600, 1600), (600, 4600), (9000, 5800), (-7400, 7600), (2600, 10600), (13200, 9100),
)
# Places where the units of each team come back, near its camp and on the sides.
RETURNS = (
    ((-3300, -11200), (0, -11200), (-7600, -8900), (3400, -8900), (-9600, -8900), (7400, -9000)),
    ((5600, 11200), (8000, 11200), (-600, 10200), (9000, 8900), (2600, 9400), (-6600, 8900)),
)
NAMES = {"de": "Riesengarten", "en": "Giant garden", "fr": "Jardin géant", "ja": "ジャイアントガーデン"}


def on_ground(x, z):
    """A place on the ground, whose height is the one units stand at."""
    is_on_terrace = lawn.distance_to(lawn.TERRACE, x, z) == 0
    height = TERRACE_TOP if is_on_terrace else float(lawn.height(x, z))
    return [float(x), round(height, 1), float(z)]


def obstacle_rows():
    """What can be broken: the lists a battle chooses from, and how the groups of a list take turns."""
    lines = ["# What can be broken: the lists a battle chooses from, each toy with the scene it belongs to.", "obstacles = ["]
    for number in range(len(scenes.LISTS)):
        lines += ["    ["]
        for group, toys in enumerate(scenes.groups(number)):
            for kind, x, z, turn in toys:
                place = on_ground(round(x), round(z))
                row = {"obstacle": kind, "group": group, "position": place, "base_position": np.add(place, [0.0, 1.0, 0.0]), "turn": round(float(turn) % 360, 1)}
                lines += [f"        {written(row)},"]
        lines += ["    ],"]
    turns = [f"groups = {scenes.GROUPS_AT_ONCE}", f"ticks = {scenes.TURN_TICKS}"]
    return [*lines, "]", "", "# Only some of the scenes are there at the same time.", "[obstacle_turns]", *turns]


def written(value):
    """A value as TOML keeps it."""
    if isinstance(value, str):
        return f'"{value}"'
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, dict):
        return "{ " + ", ".join(f"{name} = {written(one)}" for name, one in value.items()) + " }"
    if isinstance(value, (list, tuple, np.ndarray)):
        return "[" + ", ".join(written(one) for one in value) + "]"
    return repr(round(float(value), 4)) if isinstance(value, (float, np.floating)) else str(value)


def rows(name, values):
    """A list with an item per line."""
    return [f"{name} = [", *(f"    {written(value)}," for value in values), "]"]


def write_edit(file, document, ground_light, highlight):
    """Tells the engine to show the painted light alone, and which picture joins the one of each material."""
    pictures = {picture["name"]: number for number, picture in enumerate(document["images"])}
    lines = []
    for number, material in enumerate(document["materials"]):
        look = LOOKS[material["name"]]
        lines += [f"[materials.{number}]", 'colour_source = "vertex"', "is_lit = false"]
        if look.is_ground:
            size = GROUND_SIDE / look.scale
            lines += ["added_layers = [" + written(layer(pictures[ground_light], colour="multiply")) + "]"]
            lines += [f"[materials.{number}.layers.0]", f"placement = {written([size, 0.0, 0.0, size, 0.0, 0.0])}"]
        elif look.shine:
            lines += ["added_layers = [" + written(layer(pictures[highlight], "reflection", colour="add", amount=look.shine)) + "]"]
        lines += [""]
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text("\n".join(lines[:-1]) + "\n", encoding="utf-8", newline="\n")


def layer(texture, coordinates="surface", colour="multiply", amount=1.0):
    """A picture that joins the one of a material."""
    return {
        "texture": texture, "coordinates": coordinates, "placement": [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], "wrap": ["clamp", "clamp"],
        "target": "diffuse", "colour": colour, "alpha": "keep", "amount": amount,
    }


def write_stage(file, pieces, volumes):
    """The definition of the stage, `pieces` being the names of those of the model in their order."""
    lines = [
        'model = { file = "garden.glb" }', f"sky = {len(pieces)}", f"ground = {pieces.index('ground')}",
        'floor = { file = "garden_floor.glb" }', 'walls = { file = "garden_walls.glb" }', 'ceiling = { file = "garden_ceiling.glb" }',
    ]
    lines += ["", *obstacle_rows()]
    for number, name in enumerate(pieces):
        if name in volumes:
            lines += ["", f"# {name.replace('_', ' ').capitalize()}.", "[[decor]]", f"piece = {number}", *rows("volumes", volumes[name])]
    lines += ["", "[name]", *(f"{language} = {written(name)}" for language, name in NAMES.items())]
    lines += ["", "[bounds]", f"minimum = {written(BOUNDS[0])}", f"maximum = {written(BOUNDS[1])}"]
    lines += ["", "[returns]", "places = ["]
    for team in RETURNS:
        lines += ["    [", *(f"        {written(on_ground(*place))}," for place in team), "    ],"]
    lines += ["]", "", "[extra]", "# Two camps of eight places, then sixteen places all over the garden.", "bases = ["]
    for camp in CAMPS:
        lines += ["    [", *(f"        {written(on_ground(*place))}," for place in camp), "    ],"]
    lines += ["]", *rows("spread", [on_ground(*place) for place in SPREAD])]
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
