// What each player has done in a battle, over its last pictures.
// In the functions that change it, `this` is the results.

fn new_battle_results(screen, about) {
    let tables = screen.definitions("tables");
    let common = tables["battle_results"];
    let seats = screen.battle.seats;
    let layout = panel_layout(tables, common.layouts, screen.battle.views);
    let settings = panel_merged(common, layout.common);
    settings.views = layout.views;
    let sums = results_sums(screen.battle, tables, settings.score);
    let awards = if settings.shows == "awards" { results_awards(screen.battle, sums, settings.awards.rules) } else { [] };

    let results = #{ boards: [], is_read: false };
    let order = results_award_order(awards);
    for position in 0..seats.len() {
        let unit = seats[position].unit;
        let layer = panel_layer(screen, settings);
        layer.in_turn = true;
        layer.visible = seats[position].place != ();
        results.boards.push(new_results_board(settings, layer, #{
            seat: position,
            is_player: seats[position].is_player,
            port: seats[position].port,
            is_won: screen.battle.winner == screen.battle.units[unit].team,
            sums: sums[unit],
            awards: if unit < awards.len() { awards[unit] } else { [] },
            order: order,
        }));
        if "plate" in settings && seats[position].is_player {
            let port = if seats[position].port == () { position } else { seats[position].port };
            results_put_plate(settings, layer.held(settings.plate.hold), #{ port: port, name: if "names" in about { about.names[port] } });
        }
    }
    if "cover" in settings {
        panel_hide_empty(screen, settings, settings.cover, settings.views, seats);
    }
    if "divider" in settings {
        let whole = panel_layer(screen, settings);
        panel_across(whole, settings.scene, settings.divider);
    }
    if settings.speaks && "speakers" in about {
        let layer = panel_layer(screen, settings);
        results.boards[0].speakers = new_results_speakers(screen, settings.speakers, layer, about.speakers, results.boards[0].is_won);
    }
    results
}

// Goes on with the results, and tells whether a player has done something.
fn results_update(screen) {
    let is_touched = false;
    let is_read = true;
    for position in 0..this.boards.len() {
        this.boards[position].layer.part = screen.battle.seats[position].part;
        let port = this.boards[position].port;
        // Nobody is awaited where the controller is missing.
        let is_awaited = this.boards[position].is_player && (port == () || screen.port(port).is_there);
        if is_awaited {
            let pad = battle_pad(screen, port);
            is_touched = is_touched || pad.pressed("confirm") || pad.pressed("start");
        }
        this.boards[position].board_update(screen);
        is_read = is_read && (this.boards[position].is_read || !is_awaited);
    }
    this.is_read = is_read;
    is_touched
}
