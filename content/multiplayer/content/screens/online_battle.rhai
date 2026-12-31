// Leads a battle of a party, then prepares the next one, or sends everybody back to their room after the last one.

fn start(screen) {
    let values = screen.values;
    this.setup = screen.arguments.setup;
    this.lead = new_battle_lead(screen, #{ names: this.setup.players.map(|player| player.name) });
    this.is_counted = false;
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.sound(values.sounds.start);
    screen.music(versus_music(screen));
}

fn update(screen) {
    this.lead.lead_update(screen);
    if !this.is_counted && screen.battle != () && screen.battle.is_over {
        this.is_counted = true;
        let winner = screen.battle.winner;
        if winner != () && winner < this.setup.wins.len() {
            this.setup.wins[winner] += 1;
        }
    }
    if this.lead.state == "done" {
        if this.setup.battles >= this.setup.rounds {
            screen.quit();
        } else {
            screen.open(screen.values.next, #{ setup: this.setup });
        }
    }
}
