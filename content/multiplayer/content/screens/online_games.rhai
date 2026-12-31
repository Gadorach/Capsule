// A party plays what the first of it has chosen in the room.

fn start(screen) {
    screen.background(0.0, 0.0, 0.0);
}

fn update(screen) {
    let players = screen.arguments.get("players");
    if players == () || players.is_empty() {
        // The game is over, which would lead one player to the main menu.
        screen.quit();
        return;
    }
    let games = screen.definitions("tables").online.games;
    let game = games[read_note(screen, players[0].get("note")).rules.game];
    let given = game.arguments;
    given.port = players[0].port;
    if game.has_rules {
        given.players = players;
    }
    // The modes come before a game here as they do in the main menu.
    let instead = screen.definitions("screens")[screen.values.title].values.instead;
    screen.open(instead.get(game.screen) ?? game.screen, given);
}
