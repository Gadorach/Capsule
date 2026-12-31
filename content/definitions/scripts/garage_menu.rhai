// The menus of the garage open over the page, one after the other.
// In these functions, `this` is the garage.

// Opens a menu on one of its lines.
fn menu_start(screen, kind, chosen) {
    this.state = "menu";
    for index in 0..this.menus.len() {
        this.menus[index].menu_close(screen.values.menu);
    }
    let settings = screen.values.menu;
    let looks = settings.kinds[kind];
    let count = looks.labels.len();
    let menu = #{
        kind: kind,
        chosen: chosen,
        first: 0,
        count: count,
        shown: if "shown" in looks { looks.shown } else { count },
        disabled: this.menu_disabled(screen, kind),
        wait: settings.wait,
        tick: 0,
        is_open: true,
        frame: 0,
        labels: [],
        depth: settings.place.depth + if "depth" in looks { looks.depth } else { 0.0 },
    };
    let layer = this.frame_layer;
    menu.panel = put_straight(layer, "deck", looks.panel, [0.0, 0.0, menu.depth]);
    menu.bar = put_straight(layer, "deck", settings.bar, [settings.bar_x, 0.0, menu.depth + settings.bar_depth]);
    menu.wheel = put_straight(layer, "deck", settings.wheel, [settings.wheel_x, 0.0, menu.depth + settings.label_depth]);
    let label_x = if "label_x" in looks { looks.label_x } else { settings.place.label_x };
    for line in 0..menu.shown {
        menu.labels.push(put_straight(layer, "deck", looks.labels[line], [label_x, looks.first + settings.step * line, menu.depth + settings.label_depth]));
    }
    menu.arrows = if menu.shown < count { new_arrows(layer, settings.arrows, [0.0, 0.0, menu.depth]) } else { [] };
    if "title" in looks {
        let piece = if this.page == "crystals" { looks.crystal_title } else { looks.title };
        menu.arrows.push(put_straight(layer, "deck", piece, [label_x, looks.title_y, menu.depth + settings.label_depth]));
    }
    this.menus.push(menu);
    this.menu_draw(screen);
}

// Closes the menus, and goes back to a state once they have had the time to.
fn menu_stop(screen, state) {
    for index in 0..this.menus.len() {
        this.menus[index].menu_close(screen.values.menu);
    }
    this.state = "menu_closing";
    this.wait = screen.values.menu.wait;
    this.next_state = state;
}

// Starts closing a menu, which `this` is.
fn menu_close(settings) {
    if this.is_open {
        this.is_open = false;
        this.tick = settings.closing;
    }
}

fn menu_wait_end() {
    this.wait -= 1;
    if this.wait <= 0 {
        this.state = this.next_state;
    }
}

// Moves the menus, and takes away those that are closed.
fn menu_draw(screen) {
    let settings = screen.values.menu;
    let left = [];
    for menu in this.menus {
        menu.one_menu_draw(settings);
        if menu.is_open || menu.tick > 0 {
            left.push(menu);
            continue;
        }
        this.menu_remove(menu);
    }
    this.menus = left;
}

fn menu_remove(menu) {
    for actor in [menu.panel, menu.bar, menu.wheel] + menu.labels + menu.arrows {
        this.frame_layer.remove(actor);
    }
}

// Takes every menu away at once.
fn menu_clear() {
    for menu in this.menus {
        this.menu_remove(menu);
    }
    this.menus = [];
}

// Moves a menu, which `this` is.
fn one_menu_draw(settings) {
    let looks = settings.kinds[this.kind];
    this.tick = if this.is_open { min(this.tick + 1, settings.open) } else { this.tick - 1 };
    this.frame += 1;
    let is_shown = this.tick > settings.closing;
    this.panel.shape = max(this.tick, 0);
    let y = looks.first + settings.step * (this.chosen - this.first);
    this.bar.visible = is_shown;
    this.bar.y = y;
    this.bar.look = 1;
    this.wheel.visible = is_shown;
    this.wheel.y = y;
    this.wheel.turn_z = settings.wheel_turn * this.frame;
    for (label, line) in this.labels {
        let position = this.first + line;
        label.visible = is_shown;
        label.piece = looks.labels[position];
        label.look = if position in this.disabled { settings.unavailable } else { 0 };
    }
    for (arrow, index) in this.arrows {
        arrow.visible = is_shown && ("title" in looks || this.frame % settings.arrows.ticks < settings.arrows.shown);
    }
}

// What the player does with the menu that is open.
fn menu_choose(screen, sounds) {
    let last = this.menus.len() - 1;
    if this.menus[last].wait > 0 {
        this.menus[last].wait -= 1;
        return;
    }
    let menu = this.menus[last];
    let chosen = menu.chosen;
    if screen.repeated("up") {
        chosen = (chosen + menu.count - 1) % menu.count;
    } else if screen.repeated("down") {
        chosen = (chosen + 1) % menu.count;
    }
    if chosen != menu.chosen {
        this.menus[last].chosen = chosen;
        this.menus[last].first = max(min(menu.first, chosen), chosen - menu.shown + 1);
        screen.sound(sounds.move);
    }
    let is_first = menu.kind in ["force", "sort", "sort_crystals"];
    if screen.pressed("cancel") || is_first && screen.pressed("other") {
        screen.sound(sounds.cancel);
        this.menu_leave(screen, menu.kind);
    } else if screen.pressed("confirm") {
        if chosen in menu.disabled {
            screen.sound(sounds.refuse);
        } else {
            screen.sound(sounds.accept);
            this.menu_choice(screen, menu.kind, chosen);
        }
    }
}

// Goes back to the menu that has opened this one, or to the page.
fn menu_leave(screen, kind) {
    let from = if kind == "kind" || kind == "discard" { this.opener } else { () };
    if from == () {
        this.menu_stop(screen, this.before_menu);
    } else {
        this.menu_start(screen, from, screen.values.menu.kinds[from].back);
    }
}
