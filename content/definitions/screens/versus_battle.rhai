// Leads a battle of the versus, then goes back to its preparation with what the players have chosen.

fn start(screen) {
    let values = screen.values;
    this.lead = new_battle_lead(screen, #{
        names: screen.arguments.setup.players.map(|player| player.name),
    });
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.sound(values.sounds.start);
    screen.music(versus_music(screen));
}

fn update(screen) {
    this.lead.lead_update(screen);
    if this.lead.state == "done" {
        screen.open(screen.values.next, #{ setup: screen.arguments.setup });
    }
}
