// How a player goes through a list that shows some of its lines at once.

// The way a controller, or the screen for all of them, asks to go, or nothing.
fn list_way(controller) {
    for way in ["down", "up", "right", "left"] {
        if controller.repeated(way) {
            return way;
        }
    }
}

// The `first` line that is shown and the `chosen` one after a move.
// Left and right go by as many lines as are shown, and every way goes round the list.
fn list_moved(way, first, chosen, count, lines) {
    let last = max(count - 1, 0);
    switch way {
        "up" => chosen = if chosen > 0 { chosen - 1 } else { last },
        "down" => chosen = if chosen + 1 < count { chosen + 1 } else { 0 },
        "left" => if chosen < 1 && first < 1 {
            chosen = last;
            first = max(chosen - lines + 1, 0);
        } else {
            chosen = max(chosen - lines, 0);
            first = max(first - lines, 0);
        },
        "right" => if chosen < count - 1 || first < count - lines {
            chosen = max(min(chosen + lines, count - 1), 0);
            first = max(min(first + lines, count - lines), 0);
        } else {
            chosen = 0;
            first = 0;
        },
    }
    if chosen < first {
        first = chosen;
    } else if first + lines - 1 < chosen {
        first = chosen - lines + 1;
    }
    #{ first: first, chosen: chosen }
}
