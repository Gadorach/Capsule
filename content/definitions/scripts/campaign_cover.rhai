// What hides the whole campaign for a while: a picture, the name the player writes, a gift, or the end.
// In the functions that change it, `this` is the screen of the campaign.

fn new_campaign_cover(screen, values) {
    let layer = screen.layer();
    layer.visible = false;
    #{ layer: layer, state: (), tick: 0, actor: (), names: new_name_entry(screen, "player") }
}

// Starts what a step asks for.
fn steps_ask(screen) {
    let black = [0.0, 0.0, 0.0];
    let pictures = screen.values.pictures;
    this.cover.tick = 0;
    switch this.asks.act {
        "picture" => {
            this.cover.state = "darkening";
            screen.fade_out(black, pictures.darken);
        }
        "ask_name" => {
            this.cover.state = "naming";
            this.cover.names.entry_open(screen, "");
        }
        "give_borg" | "give_part" | "power_up" => {
            this.cover.state = "giving";
            screen.fade_out(black, screen.values.gift_fade);
        }
        "ending" => {
            this.cover.state = "ending";
            screen.fade_out(black, pictures.ending);
            screen.silence(pictures.ending);
        }
        _ => throw `the step ${this.asks.act} has no screen`,
    }
}

// Goes on with what a step asked for, and tells whether it is over.
fn steps_answer(screen) {
    let black = [0.0, 0.0, 0.0];
    let pictures = screen.values.pictures;
    this.cover.tick += 1;
    switch this.cover.state {
        "darkening" => if !screen.is_fading {
            this.cover.actor = this.cover.layer.fitted("covering").actor(`picture_${this.asks.picture}`, 0);
            this.cover.layer.visible = true;
            this.cover_go("shown");
            screen.fade_in(black, 1);
        },
        "shown" => if this.cover.tick >= pictures.stay || this.cover.tick > pictures.wait && screen.pressed("confirm") {
            this.cover_go("leaving");
            screen.fade_out(black, pictures.leave);
            screen.end_voices(pictures.leave);
        },
        "leaving" => if !screen.is_fading {
            this.cover.layer.visible = false;
            this.cover.layer.remove(this.cover.actor);
            this.cover_go("lighting");
            screen.fade_in(black, pictures.darken);
        },
        "lighting" => return !screen.is_fading,
        "naming" => {
            let name = this.cover.names.entry_update(screen, screen.values.sounds);
            if name == () {
                return false;
            }
            this.campaign.name = name;
            this.tell_name(screen);
            return true;
        }
        "giving" => if !screen.is_fading {
            let rewards = this.campaign.campaign_gain(screen, this.steps_gift(screen));
            this.scene.scene_clear_view();
            screen.visit(screen.values.rewards, #{ rewards: rewards });
            this.cover_go("given");
        },
        "given" => {
            // What shows the gift has its own music.
            this.heard = 0;
            screen.fade_in(black, screen.values.gift_fade);
            this.cover_go("lighting");
        }
        "ending" => if !screen.is_fading {
            // The campaign ends with its records, once the player has seen them.
            this.keep_campaign(screen);
            screen.open(screen.values.ending);
        },
    }
    false
}

// The reward a step gives. A part whose number is not told is drawn, and a borg that has no parts comes whole.
// A leader who powers up is always shown in the first colour, and keeps its own.
fn steps_gift(screen) {
    let step = this.asks;
    let rules = screen.values.rules;
    if step.act == "power_up" {
        return #{ kind: "power_up", borg: rules.power_up.to, previous: rules.power_up.from, colour: rules.first_colour };
    }
    let colour = screen.values.colours[step.colour];
    let recipes = screen.definitions("tables").borg_recipes;
    let parts = if step.act == "give_part" && step.borg in recipes { recipes[step.borg].parts } else { 1 };
    if parts == 1 {
        return #{ kind: "whole", borg: step.borg, colour: colour };
    }
    let part = if step.part == 0 { 1 + screen.random(parts) } else { step.part };
    #{ kind: "part", borg: step.borg, colour: colour, part: part }
}

fn cover_go(state) {
    this.cover.state = state;
    this.cover.tick = 0;
}
