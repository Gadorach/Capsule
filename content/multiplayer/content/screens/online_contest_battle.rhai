// Leads a battle that counts for the server, which is told who wins as soon as it is over.

fn start(screen) {
    let values = screen.values;
    this.setup = screen.arguments.setup;
    this.lead = new_battle_lead(screen, #{ names: this.setup.players.map(|player| player.name) });
    this.is_told = false;
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.sound(values.sounds.start);
    screen.music(versus_music(screen));
}

fn update(screen) {
    this.lead.lead_update(screen);
    if !this.is_told && screen.battle.is_over {
        this.is_told = true;
        screen.tell_winner(this.winning_port(screen.battle.winner));
    }
    if this.lead.state == "done" {
        screen.quit();
    }
}

// The controller of the player whose side wins, or nothing when nobody does.
fn winning_port(side) {
    for (joined, port) in this.setup.joined {
        if joined && this.setup.places[port] % 2 == side {
            return port;
        }
    }
}

// The battle goes on for the other player, so nobody can stop it.
fn lead_stop(screen) {
    false
}
