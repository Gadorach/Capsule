// Shows who fights over the stage before a battle, whoever plays it.
// In the functions that change it, `this` is the opening.

// `about` has the stage, those who fight, the number of the battle when the battles follow one another, and `is_watched`
// when nobody plays, so that no button makes the battle start sooner.
// Each one who fights has the `side` it comes from, a `disk`, the `squad` with its place, and what else is shown:
// a `picture` with its place, and a `name` with its place and its colour.
fn new_battle_opening(screen, about) {
    let settings = screen.definitions("tables").battle_opening;
    let behind = opening_layer(screen, settings);
    behind.fit = "covering";
    let background = new_opening_background(behind, settings);
    show_opening_stage(screen, settings.stage, about.stage);
    let layer = opening_layer(screen, settings);
    let opening = #{
        settings: settings,
        tick: 0,
        is_leaving: false,
        skips: if "is_watched" in about { [] } else { settings.skips },
        background: background,
        title: new_opening_title(layer, settings),
        number: if "number" in about { new_opening_number(layer.held(settings.number.hold), settings, about.number) },
        sliding: [],
        names: [],
    };
    for fighter in about.fighters {
        // The first team comes from the left and stays below, the other one from the right and above.
        opening.show_fighter(screen, layer.held([-fighter.side, -fighter.side]), fighter);
    }
    screen.fade_in([0.0, 0.0, 0.0], settings.fade);
    screen.sound(settings.sounds.open);
    screen.music(settings.music);
    opening
}

// Moves everything, and tells whether the battle can start.
fn opening_update(screen) {
    let settings = this.settings;
    this.tick += 1;
    this.background.move_background(screen, settings, this.tick);
    this.title.move_title(screen, settings, this.tick);
    if this.number != () {
        this.number.move_number(settings.number, this.tick);
    }
    this.move_fighters(settings.fighters);
    this.move_names(screen, settings.name);
    if this.is_leaving {
        return !screen.is_fading;
    }
    if this.tick >= settings.patience || this.skips.some(|button| screen.pressed(button)) {
        this.is_leaving = true;
        screen.fade_out([0.0, 0.0, 0.0], settings.fade);
        screen.silence(settings.fade);
    }
    false
}

// A layer seen from the origin.
fn opening_layer(screen, settings) {
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], settings.field_of_view);
    layer.light_with(settings.scene);
    layer.has_haze = false;
    layer.sorted = true;
    layer
}

fn show_opening_stage(screen, settings, stage) {
    let stage = screen.definitions("stages")[stage];
    let model = stage.model;
    let layer = screen.layer();
    layer.look(settings.eye, settings.focus, settings.field_of_view);
    layer.light_with(model);
    layer.has_haze = false;
    layer.sorted = true;
    let pieces = layer.pictures(model);
    // A stage of a mod tells which piece its sky is.
    let sky = if "number" in stage { settings.sky } else if "sky" in stage { stage.sky } else { pieces.len() };
    if sky < pieces.len() {
        pieces[sky].visible = false;
    }
}
