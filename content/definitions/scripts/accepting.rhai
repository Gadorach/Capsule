// Which player accepts something, whatever the button.

fn accepts(controls) {
    controls.pressed("confirm") || controls.pressed("start")
}

// The controller of a player who chooses, or the first one that is there once theirs is not any more.
fn choosing_port(screen, port) {
    if screen.port(port).is_there {
        return port;
    }
    for other in 0..screen.ports {
        if screen.port(other).is_there {
            return other;
        }
    }
    port
}

// The first controller whose player accepts, which goes on alone where only one player chooses.
fn accepting_port(screen) {
    for port in 0..screen.ports {
        if accepts(screen.port(port)) {
            return port;
        }
    }
    0
}

// Which of the four directions the player asks for: up, down, left or right.
fn asked_direction(screen) {
    for (direction, place) in ["up", "down", "left", "right"] {
        if screen.repeated(direction) {
            return place;
        }
    }
    ()
}
