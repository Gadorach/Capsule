/// A borg that has nothing and does nothing, to which a test adds the tables it needs.
pub(crate) const STILL_BORG: &str = r#"
family = "test"
affinity = "test"
default_colour = "normal"
appearances = {}
actions = {}
camera = { height = 0, minimum_distance = 0, maximum_distance = 0, lowest_target = 0, highest_target = 0 }
[body]
scale = 1
height = 0
centre_height = 0
foot_radius = 0
step_height = 0
weight = 0
maximum_slope = 0
edge_slope = 0
[movement]
is_on_jets = false
walk = { speeds = [0, 0, 0, 0, 0], turn_ticks = [0, 0, 0, 0, 0] }
run = { speed = 0, turn_rate = 0, slides = false, restarts_at_once = false }
jump = { speed = 0, forward_speed = 0, short_ticks = 0, held_ticks = 0, rest_ticks = 0, air_control = 0 }
air_jump = { maximum = 0, speed = 0, ticks = 0, rest_ticks = 0 }
jetpack = { thrust = 0, angle = 0, turn_rate = 0 }
gravity = { rising = 0, falling = 0, terminal_speed = 0 }
[movement.dash]
forward = { speed = 0, acceleration = 0, minimum_speed = 0, hold_ticks = 0 }
side = { speed = 0, acceleration = 0, minimum_speed = 0, hold_ticks = 0 }
back = { speed = 0, acceleration = 0, minimum_speed = 0, hold_ticks = 0 }
[movement.boost]
speed = 0
acceleration = 0
vertical_speed = 0
gravity = 0
ticks = 0
turn_rate = 0
until_empty = false
[movement.gauge]
maximum = 0
refill_delay = 0
refill = 0
jetpack_start_cost = 0
jetpack_tick_cost = 0
boost_start_cost = 0
boost_tick_cost = 0
"#;
