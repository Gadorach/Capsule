// The ring a player of the versus moves over the quarters to choose the forces of the machine.
// In the functions that change it, `this` is the ring, with an arrow for each of the other quarters.

fn new_versus_ring(layer, settings, arrows, ways) {
    let ring = settings.ring;
    let actor = put_plain(layer, settings.scene, ring.piece, [0.0, 0.0, ring.depth]);
    actor.visible = false;
    let others = [];
    for index in 1..ring.places.len() {
        let arrow = put_plain(layer, settings.scene, ring.arrow, [0.0, 0.0, ring.depth]);
        arrow.visible = false;
        others.push(arrow);
    }
    #{
        settings: ring,
        layer: layer,
        ways: ways,
        kinds: arrows,
        actor: actor,
        arrows: others,
        state: "away",
        is_lit: false,
        timer: 0,
        // Where it comes from, and ticks until it is over the quarter the player aims at.
        from: 0,
        left: 0,
    }
}

// Moves the ring by one tick, for what the player does or nothing. `is_open` tells which quarters can be chosen.
fn ring_draw(choice, is_open, tick) {
    if choice == () || !choice.there.computers {
        this.state = "away";
        this.actor.visible = false;
        for arrow in this.arrows {
            arrow.visible = false;
        }
        return;
    }
    let settings = this.settings;
    if this.state == "away" {
        this.state = "arriving";
        this.from = choice.aim;
        this.left = 0;
        this.actor.opacity = 1.0;
    }
    this.ring_blink(settings.accepted, choice);
    // The ring has the shape of what a quarter of the picture shows.
    let spread = this.layer.spread;
    let place = spread_place(this.ring_place(settings, choice.aim), [0.0, 0.0], spread);
    this.actor.width = spread[0];
    this.actor.height = spread[1];
    this.actor.x = place[0];
    this.actor.y = place[1];
    this.actor.visible = this.is_lit;
    let has_arrows = this.state == "choosing" && this.from == choice.aim && tick / settings.arrow_ticks % 2 == 0;
    let others = [0, 1, 2, 3].filter(|other| other != choice.aim);
    for (arrow, index) in this.arrows {
        arrow.visible = has_arrows && is_open[others[index]];
        let kind = this.kinds[this.ways[choice.aim].arrows[index]];
        arrow.x = place[0] + kind.place[0] * spread[0];
        arrow.y = place[1] + kind.place[1] * spread[1];
        arrow.turn_z = kind.turn * 360.0 / 65536.0;
        arrow.width = kind.width;
    }
}

// It blinks when it appears and when a quarter is chosen, then it is dark until the player comes back.
fn ring_blink(accepted, choice) {
    switch this.state {
        "arriving" => {
            this.is_lit = !this.is_lit;
            if choice.active.computers {
                this.state = "choosing";
                this.is_lit = true;
            }
        }
        "choosing" => {
            this.is_lit = true;
            if choice.accepted.computers {
                this.state = "chosen";
                this.timer = accepted.ticks;
            }
        }
        "chosen" => if this.timer > 0 {
            this.timer -= 1;
            this.is_lit = this.timer % 2 == 0;
            if this.timer == 0 {
                this.actor.opacity = accepted.opacity;
            }
        } else if !choice.accepted.computers {
            this.state = "choosing";
            this.actor.opacity = 1.0;
        },
    }
}

// Where the ring is, on its way to a quarter.
fn ring_place(settings, aim) {
    if this.from != aim {
        this.left = if this.left > 0 { this.left - 1 } else { settings.moving - 1 };
        if this.left == 0 {
            this.from = aim;
        }
    }
    let from = settings.places[this.from];
    let to = settings.places[aim];
    let share = 1.0 - this.left / settings.moving.to_float();
    [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share, settings.depth]
}
