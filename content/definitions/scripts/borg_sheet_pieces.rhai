// The pieces of the scene of a sheet: what is behind the borg, the panels and the numbers.
// In the functions that change them, `this` is the pieces.

// Puts the pieces the table of the disc gives, on the layer behind the borg and on the one before it. `hold` tells the
// sides of the picture the pages go with.
fn new_sheet_pieces(screen, back, front, facts, hold) {
    let settings = screen.values.pieces;
    let pieces = #{ clouds: [], clouds_beside: [], wheels: [], arrows: [], hints: [], paged: [], turn: 0.0, tick: 0, hint_tick: 0 };
    let sight = settings.sight * (screen.spread[0] - 1.0);
    let more_clouds = (sight / settings.apart).ceiling().to_int();
    pieces.first_cloud = settings.clouds.first + settings.apart * more_clouds;
    pieces.last_cloud = settings.clouds.last - settings.apart * more_clouds;
    for side in 0..more_clouds {
        pieces.clouds_beside.push(settings.clouds.first + settings.apart * (side + 1));
        pieces.clouds_beside.push(settings.clouds.last - settings.apart * side);
    }
    for row in screen.definitions("tables")[settings.table].rows {
        let kind = settings.kinds[row.kind];
        let rule = sheet_rule(settings, kind, row.rank, facts);
        if rule == () {
            continue;
        }
        let is_behind = kind in settings.behind;
        let around = if is_behind {
            back
        } else if row.piece == settings.bar.piece {
            front.opened(settings.bar.seam).held(settings.bar.hold)
        } else {
            front.held(sheet_hold(settings, kind, hold))
        };
        let actor = put_straight(around, "sheet", row.piece + rule.piece, row.place);
        if is_behind {
            actor.turn_x = settings.behind_turn;
        }
        actor.x = if rule.place != () { rule.place } else { actor.x + rule.x };
        actor.y += rule.y;
        actor.turn_z = rule.turn;
        if rule.look != () {
            actor.look = rule.look;
        }
        if rule.page != () {
            pieces.paged.push(#{ actor: actor, page: rule.page, place: [actor.x, actor.y], row: row.rank });
        }
        switch kind {
            "clouds" => {
                if pieces.clouds.is_empty() {
                    for x in pieces.clouds_beside {
                        pieces.clouds.push(new_piece_beside(back, row, x, settings.behind_turn));
                    }
                }
                pieces.clouds.push(actor);
            }
            "ground" => {
                let width = settings.grounds[row.piece.to_string()];
                for side in 0..(sight / width).ceiling().to_int() {
                    let far = width * (side + 1);
                    new_piece_beside(back, row, row.place[0] + far, settings.behind_turn);
                    new_piece_beside(back, row, row.place[0] - far, settings.behind_turn);
                }
            }
            "wheel" | "corner" => pieces.wheels.push(#{ actor: actor, turn: rule.turn }),
            "arrow" => pieces.arrows.push(#{ actor: actor, x: actor.x }),
            "hint" => if row.rank >= settings.hints.first_blinking {
                pieces.hints.push(#{ actor: actor, piece: row.piece });
            },
            _ => (),
        }
    }
    pieces
}

// The sides of the picture a kind of piece goes with.
fn sheet_hold(settings, kind, hold) {
    let across = if kind in settings.left { -1.0 } else { hold[0] };
    let upwards = if kind in settings.top { 1.0 } else if kind in settings.bottom { -1.0 } else { hold[1] };
    [across, upwards]
}

// The piece of a row once more, further along the ground.
fn new_piece_beside(layer, row, x, turn) {
    let actor = put_straight(layer, "sheet", row.piece, [x, row.place[1], row.place[2]]);
    actor.turn_x = turn;
    actor
}

// How a piece is changed for what the sheet tells, or nothing when the sheet does not have it.
fn sheet_rule(settings, kind, rank, facts) {
    let rule = #{ piece: 0, x: 0.0, y: 0.0, place: (), turn: 0.0, look: (), page: () };
    switch kind {
        "number" => {
            if facts.is_crystal || (rank >= settings.number.count && facts.colour == 0) {
                return;
            }
            rule.look = if rank < settings.number.count { sheet_figure(facts.number, rank) } else { facts.colour - 1 };
            rule.x = if rank < settings.number.count { settings.number.step * rank } else { 0.0 };
        }
        "energy" | "level" => {
            if facts.is_crystal {
                return;
            }
            if rank >= 0 {
                let digits = settings[kind];
                if rank >= sheet_length(facts[kind], digits) {
                    return;
                }
                rule.look = sheet_figure(facts[kind], rank);
                rule.x = digits.step * rank;
            }
        }
        "arrow" => {
            if facts.is_crystal {
                return;
            }
            rule.turn = 180.0 * rank;
        }
        "hint" => if !facts.turns_pages {
            if rank in settings.hints.of_pages {
                return;
            }
            rule.x = settings.hints.shift;
        },
        "mark" => {
            rule.look = facts.rarity;
            if rank == settings.colour_mark.rank {
                if facts.colour == 0 {
                    return;
                }
                rule.look = facts.colour - 1;
                rule.place = if facts.is_crystal { settings.colour_mark.crystal_x };
            }
        }
        "text" | "corner" => {
            rule.page = if facts.is_crystal { "crystal" } else { "story" };
            rule.turn = if kind == "corner" { settings.corner_turn * rank } else { 0.0 };
        }
        "label" | "flight" | "health" | "experience" | "strength" => {
            if facts.is_crystal {
                return;
            }
            rule.page = "strengths";
            return sheet_strength_rule(settings, kind, rank, facts, rule);
        }
        "row" | "row_icon" | "row_button" | "row_mark" => {
            if facts.is_crystal || rank >= facts.attacks.len() {
                return;
            }
            rule.page = "attacks";
            rule.y = settings.row_step * rank;
            return sheet_row_rule(settings, kind, facts.attacks[rank], rule);
        }
        _ => (),
    }
    rule
}

// A piece of the page of the strengths.
fn sheet_strength_rule(settings, kind, rank, facts, rule) {
    switch kind {
        "label" => if rank == settings.jump_rank && facts.jump < 0 {
            return;
        },
        "flight" => {
            if facts.flight < 1 {
                return;
            }
            if rank > 0 {
                rule.look = facts.flight - 1;
            }
        }
        "strength" => rule.look = facts.strengths[rank],
        _ => {
            let digits = settings[kind];
            let last = sheet_length(facts[kind], digits) - 1;
            if rank > last {
                return;
            }
            rule.look = sheet_figure(facts[kind], rank);
            rule.x = (digits.step * (last - rank) - digits.step * last / 2).to_float();
        }
    }
    rule
}

// A piece of the line of an attack.
fn sheet_row_rule(settings, kind, attack, rule) {
    switch kind {
        "row_icon" => rule.piece = settings.row_icons[attack.slot],
        "row_button" => {
            let button = settings.row_buttons[attack.slot];
            if button == 0 {
                return;
            }
            rule.look = button - 1;
        }
        "row_mark" => rule.look = attack.mark,
        _ => (),
    }
    rule
}

// A figure of a number, from the last one. One below 0 is a zero.
fn sheet_figure(number, rank) {
    max(number, 0) / 10 ** rank % 10
}

// Number of figures shown.
fn sheet_length(number, digits) {
    min(max(number, 0).to_string().len(), digits.count)
}

// Shows what the pages of a view have. The arrows are around them while there are other views.
fn sheet_show_pages(settings, view, has_others) {
    this.tick = 0;
    for piece in this.paged {
        let actor = piece.actor;
        actor.visible = piece.page in view;
        if actor.visible {
            let at = view[piece.page];
            let place = boards_place(settings, piece.page, at, piece.place, piece.row, [1.0, 1.0]);
            actor.x = place[0];
            actor.y = place[1];
            actor.size = at.size;
        }
    }
    this.has_others = has_others;
    let across = view.values().map(|at| at.x);
    across.sort();
    for (arrow, index) in this.arrows {
        arrow.actor.x = arrow.x + across[if index == 0 { 0 } else { across.len() - 1 }];
    }
}

// Makes the clouds go by, the wheels turn and the signs blink.
fn sheet_pieces_update(settings) {
    for cloud in this.clouds {
        cloud.x += settings.clouds.step;
        if cloud.x < this.last_cloud {
            cloud.x = this.first_cloud;
        }
    }
    this.turn += settings.turn;
    for wheel in this.wheels {
        wheel.actor.turn_z = wheel.turn + this.turn;
    }
    this.hint_tick = (this.hint_tick + 1) % settings.hints.ticks;
    for hint in this.hints {
        hint.actor.piece = hint.piece + if this.hint_tick < settings.hints.second { 0 } else { 1 };
    }
    for arrow in this.arrows {
        arrow.actor.visible = this.has_others && this.tick < settings.arrows.shown;
    }
}
