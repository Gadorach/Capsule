// How the players are called.

// The name that is shown of the player who has a controller, from the one of the save or of the game.
fn told_name(screen, name, port) {
    name
}

// Whether the players write their names before a versus.
fn writes_names(screen) {
    true
}

// The name of a player who writes none.
fn player_name(screen, names, player) {
    told_name(screen, numbered_name(screen, names, player), player)
}

// Where there is one name for all, its last letter is the number of the player.
fn numbered_name(screen, names, player) {
    if names.len() > 1 {
        return screen.translate(names[player].text);
    }
    let name = screen.translate(names[0].text);
    let last = name.len() - 1;
    name.sub_string(0, last) + (parse_int(name.sub_string(last, 1)) + player)
}
