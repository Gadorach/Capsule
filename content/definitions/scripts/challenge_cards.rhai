// The cards of a choice of the challenge, and the ring that goes from one to another.
// In the functions that change them, `this` is a card or a ring.

// A card stays at a place. It comes from one side and leaves to another one.
fn new_challenge_card(layer, scene, places, along) {
    let ways = #{};
    for way in ["start", "stay", "leave"] {
        ways[way] = sum_places(places[way], [along, 0.0, 0.0]);
    }
    let card = new_parts(layer, scene, ways.start);
    card.ways = ways;
    card.opacity = 1.0;
    card
}

// Moves a card by one tick. The chosen card stays until the page goes, then it fades.
// Every card is gone once the choice `is_over`.
fn card_move(page, is_chosen, is_over, settings) {
    if is_over {
        this.opacity = 0.0;
        this.parts_move(this.place_outside(this.ways.leave, this.ways.stay));
    } else if page.is_accepted && is_chosen && !page.is_there {
        if this.opacity <= 0.0 {
            this.parts_move(this.place_outside(this.ways.start, this.ways.stay));
        } else {
            this.opacity = max(this.opacity - settings.fading, 0.0);
            this.parts_slide(this.ways.stay, settings.share);
        }
    } else {
        this.opacity = 1.0;
        let way = if page.is_accepted && !is_chosen {
            "leave"
        } else if page.is_accepted || page.is_there {
            "stay"
        } else {
            "start"
        };
        this.parts_slide(this.place_outside(this.ways[way], this.ways.stay), settings.share);
    }
    this.parts_show(this.opacity > 0.0);
    this.parts_fade(this.opacity);
}

// How far what is on the line of the cards goes with the sides of a wide picture, the ring first being on the card of
// the left end.
fn card_hold(settings, along) {
    [along / settings.stay.abs(), 0.0]
}

// The ring turns around the chosen card, between the arrows that show where the player can go.
fn new_challenge_ring(layer, scene, rows, settings) {
    let actors = [];
    for row in rows {
        let actor = put_plain(layer.held(card_hold(settings, row.place[0])), scene, row.piece, row.place);
        if "size" in row {
            actor.size = row.size;
        }
        actors.push(actor);
    }
    #{ actors: actors, settings: settings, x: settings.start, opacity: 0.0, chosen: (), tick: 0 }
}

// `ways` has a bit for each part that is there, the first one being the ring.
fn ring_draw(page, chosen, ways) {
    let settings = this.settings;
    this.tick += 1;
    let blink = 0;
    let target = settings.stay;
    if page.is_active || page.is_there && page.is_accepted {
        this.opacity = 1.0;
        blink = if page.is_active { settings.blink } else { settings.accepted_blink };
        if chosen != this.chosen {
            this.chosen = chosen;
            this.tick = settings.blink;
        }
    } else if this.opacity <= 0.0 {
        this.chosen = ();
        target = settings.start;
        this.x = target;
    } else {
        this.opacity = max(this.opacity - settings.fading, 0.0);
    }
    this.x += (target - this.x) * settings.share;
    let is_lit = (this.tick & blink) != 0;
    for (actor, part) in this.actors {
        actor.visible = this.opacity > 0.0 && (ways & (1 << part)) != 0 && (part == 0 || is_lit);
        actor.opacity = this.opacity;
    }
    let ring = this.actors[0];
    ring.turn_z -= settings.turn;
    ring.x = settings.step * chosen + this.x;
    ring.hold = card_hold(settings, settings.stay + settings.step * chosen);
}
