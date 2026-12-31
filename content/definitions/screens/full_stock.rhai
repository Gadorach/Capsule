// Asks the player what to do with a reward there is no place for, then closes.
// The arguments give the `kind` of the reward, and the `limit` of energy the garage needs.

fn start(screen) {
    screen.background(0.0, 0.0, 0.0);
    this.ask(screen, screen.values.first);
}

// Asks the question, with a choice chosen first.
fn ask(screen, choice) {
    let values = screen.values;
    this.menu = new_choice_menu(screen, values.kinds[screen.arguments.kind].choices, choice);
    this.menu.gear.x = values.gear;
    menu_piece(this.menu.layer, this.menu.settings.scene, values.title);
    // Ticks since the player has chosen.
    this.beat = 0;
    this.state = "choosing";
    screen.veil([0.0, 0.0, 0.0], 0.0);
}

fn update(screen) {
    let settings = this.menu.settings;
    switch this.state {
        "choosing" => if this.menu.choices_are_ready() {
            if screen.pressed("confirm") {
                screen.sound(settings.sounds.accept);
                this.state = "chosen";
            } else {
                this.menu.choices_move(screen);
            }
        },
        "chosen" => {
            this.beat += 1;
            if this.beat == settings.wait {
                screen.fade_out([0.0, 0.0, 0.0], screen.values.fade);
            } else if this.beat > settings.wait && !screen.is_fading {
                this.follow_choice(screen);
                return;
            }
        }
        "tidied" => {
            this.menu.layer.visible = false;
            if this.has_place(screen) {
                screen.close();
            } else {
                this.ask(screen, screen.values.after_garage);
            }
            return;
        }
    }
    this.menu.choices_show(choice_is_lit(this.beat, settings.blink));
}

fn follow_choice(screen) {
    if this.menu.choices[this.menu.choice].act == "leave" {
        screen.close();
        return;
    }
    let arguments = screen.arguments;
    screen.visit(screen.values.garage, #{
        limit: arguments.limit,
        page: screen.values.kinds[arguments.kind].page,
        is_visit: true,
    });
    this.state = "tidied";
}

fn has_place(screen) {
    let campaign = screen.saved("campaign");
    if screen.arguments.kind == "parts" { campaign.stock_takes_parts(screen) } else { campaign.stock_takes_borgs(screen) }
}
