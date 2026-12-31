// What the trade shows under both sides: the buttons, and the question to both players.
// In the function that changes it, `this` is that picture.

fn new_trade_middle(screen) {
    let values = screen.values;
    let layer = new_trade_layer(screen, [0.0, 0.0, 1.0, 1.0]);
    let bottom = layer.held([0.0, -1.0]);
    let sides = values.parts.map(|part| layer.held(part_hold(part)));
    let middle = #{ buttons: [], offers: [], answers: [] };
    for row in screen.definitions("tables").trade_middle.rows {
        let kind = values.kinds.names[row.kind];
        let around = switch kind {
            "still" => if row.piece == values.board.bar { layer.opened_upwards(values.board.bar_seam) } else { bottom },
            "button" => bottom,
            "answer" => sides[row.number / 2],
            _ => sides[row.number],
        };
        let actor = put(around, "trade", row.piece, row.place);
        switch kind {
            "button" => middle.buttons.push(#{ actor: actor, piece: row.piece }),
            "offer" => middle.offers.push(actor),
            // Both answers of a side come one after the other.
            "answer" => middle.answers.push(#{ actor: actor, side: row.number / 2, answer: row.number % 2 + 1 }),
            "answer_gear" => {
                actor.look = row.number;
                middle.answers.push(#{ actor: actor, side: row.number, x: row.place[0], turns: true });
            }
            "answer_bar" => middle.answers.push(#{ actor: actor, side: row.number, x: row.place[0], turns: false }),
        }
    }
    middle
}

// `sides` tell for each player the ticks the offer has been there for, the answer and the ticks it blinks for.
fn middle_draw(values, sides, asking, tick) {
    let settings = values.board;
    let is_second = tick % (settings.button * 2) >= settings.button;
    for button in this.buttons {
        button.actor.piece = button.piece + if is_second { 1 } else { 0 };
    }
    for (box, side) in this.offers {
        let ticks = sides[side].offer;
        box.visible = ticks != ();
        if box.visible {
            box.shape = min(ticks, settings.box.frames);
        }
    }
    let is_asked = asking >= settings.answer.delay;
    for part in this.answers {
        part.actor.visible = is_asked;
        if !is_asked {
            continue;
        }
        let view = sides[part.side];
        if "answer" in part {
            let is_lit = part.answer == view.answer && view.blink / settings.answer.blink % 2 == 1;
            part.actor.look = if is_lit { 1 } else { 0 };
        } else {
            part.actor.x = part.x + settings.answer.step * (view.answer - 1);
            if part.turns {
                part.actor.turn_z = settings.answer_turn * (asking - settings.answer.delay);
            }
        }
    }
}
