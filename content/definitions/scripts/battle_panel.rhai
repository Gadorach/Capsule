// What the players read over a battle, whatever the number of views is.
// In the functions that change it, `this` is the panel.

fn new_battle_panel(screen) {
    let tables = screen.definitions("tables");
    let common = tables["battle_panel"];
    let seats = screen.battle.seats;
    let layout = panel_layout(tables, common.layouts, screen.battle.views);
    let settings = panel_merged(common, layout.common);

    let panel = #{ elements: [], reticles: [], covers: [], layer: (), scene: layout.scene, field_of_view: settings.field_of_view, lights: layout.lights };
    panel.marks = settings.reticle;
    // What is there once goes with the first view on this screen.
    panel.first = seats.index_of(|seat| seat.place != ());
    for position in 0..seats.len() {
        let marks = panel_layer(screen, panel);
        marks.sorted = false;
        panel.reticles.push(#{ layer: marks, part: (), marks: () });
    }
    if "cover" in layout {
        panel.covers = panel_hide_empty(screen, panel, layout.cover, layout.views, seats);
    }
    panel.layer = panel_layer(screen, panel);
    // What makes the units of the other computers speak is followed out of sight, for everybody to hear the same voices.
    panel.unseen = panel_layer(screen, panel);
    panel.unseen.visible = false;
    for name in layout.elements {
        // The energies are compared: a team alone has nothing to compare its own with.
        if name != "gauges" || screen.battle.teams.len() > 1 {
            panel.panel_add(screen, name, settings, layout.scene, ());
        }
    }
    for position in 0..seats.len() {
        let is_here = seats[position].place != ();
        let own = panel_merged(settings, layout.seats[seats[position].place ?? 0]);
        for name in layout.seat_elements {
            if is_here || name in settings.speaking {
                panel.panel_add(screen, name, own, layout.scene, position);
            }
        }
    }
    panel.words = panel_layer(screen, panel);
    let banner = settings.banner;
    banner.scene = layout.scene;
    panel.banner = new_battle_banner(banner, panel.words);
    panel
}

// The first way to share the screen that has enough views.
fn panel_layout(tables, names, count) {
    for name in names {
        let layout = tables[name];
        if layout.views >= count {
            return layout;
        }
    }
}

// A layer in front of the battle, seen and lit as `settings` tells: its scene, its field of view and its lights.
fn panel_layer(screen, settings) {
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
    layer.light_with(settings.scene);
    layer.share_lights(settings.lights);
    layer.sorted = true;
    layer
}

// A piece that goes from a side of the picture to the other.
fn panel_across(layer, scene, own) {
    gauge_put(layer.fitted("stretched"), scene, own.piece, own.place)
}

// Values completed or replaced by others, the records of a list being completed one by one.
fn panel_merged(values, others) {
    for name in others.keys() {
        let other = others[name];
        if !(name in values) {
            values[name] = other;
        } else if type_of(other) == "map" {
            values[name] = panel_merged(values[name], other);
        } else if type_of(other) == "array" && other.len() > 0 && type_of(other[0]) == "map" {
            let list = values[name];
            for position in 0..other.len() {
                if position < list.len() {
                    list[position] = panel_merged(list[position], other[position]);
                } else {
                    list.push(other[position]);
                }
            }
            values[name] = list;
        } else {
            values[name] = other;
        }
    }
    values
}

// The marks over the units of a view have the size they would have on the whole screen.
fn panel_reticle(settings, part, scene) {
    settings.scene = scene;
    settings.flat = [settings.flat[0] * part[2], settings.flat[1] * part[3]];
    settings.aspect = settings.aspect * part[2] / part[3];
    settings
}

// Share of its hit points that a unit has with so many of them. It has none at all when it is made without any.
fn health_left(health, maximum) {
    if maximum == 0.0 { 0.0 } else { health / maximum }
}

// Shows the marks of a view, made again when the view takes another part of the screen.
fn panel_mark(screen, position, is_shown) {
    let is_seen = is_shown && screen.battle.seats[position].is_on_screen;
    let part = screen.battle.seats[position].part;
    if is_seen && this.reticles[position].part != part {
        let layer = this.reticles[position].layer;
        layer.clear();
        layer.part = part;
        this.reticles[position].part = part;
        this.reticles[position].marks = new_battle_reticle(panel_reticle(this.marks, part, this.scene), this.field_of_view, layer);
    }
    if this.reticles[position].part != () {
        this.reticles[position].marks.reticle_update(screen, position, is_seen);
    }
}

fn panel_add(screen, name, settings, scene, seat) {
    let own = settings[name];
    own.scene = scene;
    if name in ["health", "weapons"] {
        own.slide = if "slide" in own { panel_merged(settings.slide, own.slide) } else { settings.slide };
    }
    let is_here = seat == () || screen.battle.seats[seat].place != ();
    let whole = if is_here { this.layer } else { this.unseen };
    // The arrows are all around the battle, each one with its own side.
    let layer = if name == "threats" { whole } else { whole.held(own.hold) };
    let part = switch name {
        "gauges" => new_battle_gauges(own, layer),
        "timer" => new_battle_timer(own, layer),
        "divider" => panel_across(layer, scene, own),
        "boost" => new_battle_boost(own, layer),
        "health" => new_battle_health(own, layer),
        "weapons" => new_battle_weapons(own, layer),
        "threats" => {
            let layers = [];
            for side in own.sides {
                layers.push(layer.held(side.hold));
            }
            new_battle_threats(own, layers)
        }
        "combo" => new_battle_combo(own, layer),
        "burst" => new_battle_burst(own, layer),
        "plate" => new_battle_plate(own, layer, this.layer.held(own.defeat.hold)),
        "alert" => new_battle_alert(own, layer),
        "reserve" => new_battle_reserve(own, layer),
    };
    this.elements.push(#{ name: name, seat: seat, part: part });
}

// Covers the quarters of the screen without any unit, and gives the layers that do.
fn panel_hide_empty(screen, settings, piece, count, seats) {
    let taken = seats.map(|seat| seat.position);
    let covers = [];
    let sides = 2;
    let share = 1.0 / sides;
    for position in 0..count {
        if position in taken {
            continue;
        }
        let layer = panel_layer(screen, settings);
        layer.part = [position % sides * share, position / sides * share, share, share];
        let cover = layer.fitted("covering").actor(settings.scene, piece);
        cover.place(0.0, 0.0, cover.z);
        cover.size = sides;
        covers.push(layer);
    }
    covers
}

// Whether a player looks at something else than their own unit.
fn panel_is_watched(screen) {
    for position in 0..screen.battle.seats.len() {
        if screen.battle.seats[position].is_watching {
            return true;
        }
    }
    false
}

// Shows what the battle has become, with the marks over the units or without them.
fn panel_update(screen, is_shown, is_marked) {
    this.banner.banner_update();
    let is_seen = is_shown && !panel_is_watched(screen) && !screen.battle.stands_still;
    for layer in this.covers + [this.layer] {
        layer.visible = is_seen;
    }
    for position in 0..this.reticles.len() {
        this.panel_mark(screen, position, is_seen && is_marked);
    }
    if !is_seen {
        return;
    }
    let emptied = screen.battle.events.filter(|event| event.kind == "out_of_ammunition");
    for position in 0..this.elements.len() {
        let place = this.elements[position].seat;
        let seat = if place == () { this.first } else { place };
        let unit = screen.battle.seats[seat].unit;
        switch this.elements[position].name {
            "gauges" => this.elements[position].part.gauges_update(screen.battle.teams),
            "timer" => this.elements[position].part.timer_update(screen.battle.ticks_left),
            "boost" => this.elements[position].part.boost_update(screen, unit),
            "health" => this.elements[position].part.health_update(screen, unit),
            "weapons" => this.elements[position].part.weapons_update(screen, unit),
            "threats" => this.elements[position].part.threats_update(screen, unit, screen.battle.seats[seat].view),
            "combo" => {
                let partner = screen.battle.units[unit].strikes_with;
                this.elements[position].part.combo_update(screen.battle.hits, unit, partner);
            }
            "burst" => {
                let team = screen.battle.units[unit].team;
                this.elements[position].part.burst_update(screen, screen.battle.teams[team]);
            }
            "plate" => this.elements[position].part.plate_update(screen, place, screen.battle.seats[seat]),
            "alert" => this.elements[position].part.alert_update(screen, unit, emptied),
            "reserve" => this.elements[position].part.reserve_update(screen, unit),
        }
    }
}
