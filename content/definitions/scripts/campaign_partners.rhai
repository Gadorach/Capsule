// Choice of the commander who fights with the player.
// In the functions that change it, `this` is the choice.

fn new_campaign_partners(settings, layer) {
    #{
        settings: settings,
        layer: layer,
        state: "away",
        tick: 0,
        count: 0,
        parts: [],
        arrows: [],
        portrait: (),
        shadow: (),
        name: (),
        // The name of a commander that no picture gives.
        written: (),
        borgs: [],
        caption: (),
        // Tick at which the caption is gone.
        caption_end: 0,
        shown: (),
        is_chosen: false,
        // Ticks since the arrows have begun to blink as they do.
        arrow_tick: 0,
    }
}

fn partners_open(screen, commander, icons) {
    let settings = this.settings;
    this.partners_clear();
    this.is_chosen = false;
    this.count = 0;
    this.arrow_tick = 0;
    this.caption_end = settings.caption.stay + settings.caption.fade;
    for part in settings.parts {
        this.partners_put(part.piece, part.place);
    }
    this.name = this.partners_put(settings.name.piece, settings.name.place);
    this.written = new_written_name(this.layer, settings.written);
    for arrow in settings.arrows {
        let actor = this.partners_put(arrow.piece, arrow.place);
        actor.turn_z = arrow.turn;
        this.arrows.push(actor);
    }
    this.caption = put(this.layer, settings.scene, settings.caption.piece, settings.caption.place);
    this.caption.visible = false;
    this.slide_start("arriving");
    this.partners_show(screen, commander, icons);
}

fn partners_put(piece, place) {
    let actor = put(this.layer, this.settings.scene, piece, place);
    this.parts.push(#{ actor: actor, x: place[0] });
    actor
}

// Shows a commander and the icons of the borgs that come with it.
// One that a mod brings gives its name, and the picture of its `portrait`, of its `face` or of the one it is like.
fn partners_show(screen, commander, icons) {
    let settings = this.settings;
    this.shown = commander;
    let portrait = ();
    let number = commander;
    if !is_numbered(commander) {
        let known = screen.definitions("commanders")[commander];
        if "portrait" in known {
            portrait = known.portrait;
        } else if "face" in known {
            portrait = known.face;
        }
        number = screen.look_alike(commander);
        this.written.name_write(screen.translate(known.name).to_upper());
    } else {
        this.written.name_write("");
        this.name.look = if commander == 0 { settings.name.nobody } else { commander - 1 };
    }
    if portrait == () && number != () && number > 0 {
        portrait = #{ scene: settings.scene, piece: settings.portrait.first + number };
    }
    this.name.visible = true;
    if this.portrait != () {
        this.layer.remove(this.portrait);
        this.portrait = ();
    }
    if portrait != () {
        this.portrait = put_likeness(this.layer, portrait, settings.portrait.place);
    }
    for borg in this.borgs {
        this.layer.remove(borg.actor);
    }
    this.borgs = [];
    let count = icons.len();
    for position in 0..count {
        let place = partners_borg_place(settings, count, position);
        let actor = this.layer.picture(icons[position]);
        actor.place(place[0], place[1], settings.icons.depth);
        actor.zoom = place[2];
        this.borgs.push(#{ actor: actor, x: place[0] });
    }
}

// Place and size of a borg among the others.
fn partners_borg_place(settings, count, position) {
    let layouts = settings.icons.layouts;
    if count <= layouts.len() {
        return layouts[count - 1][position];
    }
    let grid = settings.icons.grid;
    let column = position % grid.columns.len();
    let row = 2 * (position / grid.columns.len()) + if column > 2 { 1 } else { 0 };
    let gap = if count > grid.crowd { grid.crowded_gap } else { grid.gap };
    [grid.x + grid.columns[column], grid.y + gap * row, 1.0]
}

fn partners_choose() {
    this.is_chosen = true;
    this.arrow_tick = 0;
    this.partners_end_caption();
}

fn partners_close() {
    this.slide_start("leaving");
    this.partners_end_caption();
}

// The caption goes away as soon as the player has decided.
fn partners_end_caption() {
    this.caption_end = min(this.caption_end, this.count + this.settings.caption.fade);
}

// Whether the player can choose.
fn partners_are_ready() {
    this.state == "there" && this.count >= this.settings.caption.ready
}

fn partners_clear() {
    for part in this.parts + this.borgs {
        this.layer.remove(part.actor);
    }
    if this.portrait != () {
        this.layer.remove(this.portrait);
    }
    if this.caption != () {
        this.layer.remove(this.caption);
        this.written.name_remove();
    }
    this.parts = [];
    this.arrows = [];
    this.borgs = [];
    this.portrait = ();
    this.caption = ();
}

fn partners_update() {
    if this.state == "away" {
        return;
    }
    let settings = this.settings;
    this.count += 1;
    let share = this.slide_step(settings.ticks);
    if share == () {
        this.partners_clear();
        return;
    }
    let offset = settings.far * share;
    let hold = slide_hold(settings.hold, -1.0, share);
    for part in this.parts + this.borgs {
        part.actor.x = part.x + offset;
        part.actor.hold = hold;
    }
    if this.portrait != () {
        this.portrait.x = settings.portrait.place[0] + offset;
        this.portrait.hold = hold;
    }
    if this.written.text != "" {
        this.name.visible = true;
        this.written.name_replace(this.name);
    }
    let is_shown = if this.is_chosen {
        this.arrow_tick % (2 * settings.blink) < settings.blink
    } else {
        this.partners_are_ready() && this.arrow_tick % settings.arrow_ticks < settings.arrow_shown
    };
    if this.is_chosen || this.partners_are_ready() {
        this.arrow_tick += 1;
    }
    for arrow in this.arrows {
        arrow.visible = is_shown;
    }
    this.partners_update_caption();
}

// The caption jumps in, stays and fades.
fn partners_update_caption() {
    let caption = this.settings.caption;
    let count = this.count;
    this.caption.visible = count <= this.caption_end;
    size_caption(this.caption, caption, count);
    let left = (this.caption_end - count).to_float() / caption.fade;
    this.caption.opacity = min(left, 1.0);
}
