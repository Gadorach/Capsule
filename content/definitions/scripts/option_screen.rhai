// The options on the whole window: `this` is the main menu, whose phase is `options` while the player is there, and `credits` in front of the names.

fn usual_settings(panel) {
    #{
        mono: 0,
        music: panel.usual_volume,
        effects: panel.usual_volume,
        voices: panel.usual_volume,
        still: [0, 0, 0, 0],
    }
}

// Follows the player there.
fn change_options(screen, values) {
    let asked = this.board.board_update(screen, values);
    if asked == "credits" {
        this.open_credits(screen, values.panel);
    } else if asked == "back" {
        screen.sound(values.sounds.cancel);
        screen.save();
        this.phase = "from_options";
        if this.board.mods.content_has_changed() {
            // The game is loaded again with what has been turned on or off.
            screen.fade_out(values.leaving_colour, values.fade);
            screen.silence(values.fade);
            this.phase = "reloading";
        }
    }
}

// Shows the names of those who made the game.
fn open_credits(screen, panel) {
    this.phase = "credits";
    this.board.is_kept = true;
    this.credits = new_staff_roll(screen, this.room, "staff");
    this.change_music(screen, panel.credits_music, panel.music_fade);
}

fn show_options(screen, values) {
    screen.watches_computer = this.phase in ["to_options", "options", "credits"];
    this.board.board_show(screen, this.phase in ["options", "reloading", "loading"]);
}
