// The courses of the challenge, each with its energy.
// In the functions that change them, `this` is the whole of them.

fn new_challenge_courses(layer, scene, tables, settings) {
    let cards = [];
    let parts = tables.challenge_course_parts.rows;
    let digits = tables.challenge_energy_digits.rows;
    for (course, number) in tables.challenge_energies.rows {
        let along = settings.step * number;
        let card = new_challenge_card(layer.held(card_hold(settings.ring, settings.ring.stay + along)), scene, settings.places, along);
        for index in 0..settings.parts {
            let part = parts[number * settings.parts + index];
            let actor = card.parts_put(part.piece, part.place);
            actor.turn_x = part.turns[0] * settings.turn_unit;
            actor.turn_z = part.turns[1] * settings.turn_unit;
        }
        let place = tables.challenge_energy_places.rows[number].place;
        let plate = card.parts_put(digits[0].piece, sum_places(place, digits[0].place));
        plate.size = digits[0].size;
        let looks = figures(course.energy, settings.most);
        for (look, index) in looks {
            let along = settings.digit_step * (2 * index + 1 - looks.len()) / 2.0;
            let offset = sum_places(sum_places(place, digits[1].place), [along, 0.0, 0.0]);
            let digit = card.parts_put(digits[1].piece, offset);
            digit.look = look;
        }
        cards.push(card);
    }
    let arrows = tables.challenge_course_arrows.rows;
    let ring = new_challenge_ring(layer, scene, arrows, settings.ring);
    for (arrow, index) in arrows {
        let actor = ring.actors[index];
        actor.turn_z = arrow.turn * settings.turn_unit;
    }
    #{ cards: cards, ring: ring, ways: tables.challenge_ways.rows, settings: settings }
}

// The figure of the chosen course turns faster, and its label is lit.
fn courses_draw(page, course, is_over) {
    let settings = this.settings;
    for number in 0..this.cards.len() {
        let is_chosen = number == course;
        this.cards[number].card_move(page, is_chosen, is_over, settings);
        let figure = this.cards[number].parts[settings.turning].actor;
        figure.spin_y += if is_chosen { settings.chosen_turn } else { settings.turn };
        let label = this.cards[number].parts[settings.lit].actor;
        label.look = if is_chosen { 1 } else { 0 };
    }
    this.ring.ring_draw(page, course, this.ways[course].parts);
}
