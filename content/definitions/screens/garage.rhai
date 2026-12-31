// The garage goes from a page to another: the box and the ring of the force, the lists, and the names.
// `this` holds what the player owns, the parts of the pages and what happens now.

fn start(screen) {
    let values = screen.values;
    let colour = screen.values.background;
    screen.background(colour[0], colour[1], colour[2]);
    screen.music(values.music);
    // Most energy a force can take, or -1 when there is no limit.
    this.limit = if "limit" in screen.arguments { screen.arguments.limit } else { -1 };
    this.page = "main";
    // Menus that are open or that close, the state they go back to, and the one that has opened the next one.
    this.menus = [];
    this.before_menu = "free";
    this.opener = ();
    // Ticks left before the next state.
    this.wait = 0;
    this.next_state = ();
    this.list = ();
    this.orders = values.list.orders;
    this.warning = ();
    // What the sheet of a borg shows, and the state it goes back to.
    this.sheet = ();
    this.before_sheet = "free";
    this.garage_take_stock(screen);
    this.desk_open(screen);
    this.frame_open(screen);
    this.entry = new_name_entry(screen, "force");
    // What the player is taught before anything else, or nothing.
    this.lesson = if "is_first" in screen.arguments && screen.arguments.is_first {
        let steps = [#{ act: "wait", ticks: values.lesson_wait }];
        new_lesson(screen, steps + screen.definitions("tables").force_lesson.rows)
    };
    this.garage_show(screen, if "page" in screen.arguments { screen.arguments.page } else { "main" });
}

// Goes on with what the player is taught, and tells whether the garage goes on too.
fn garage_teach(screen) {
    let is_over = this.lesson.lesson_update(screen);
    let goes_on = !this.lesson.stops;
    if is_over {
        this.lesson = ();
        this.state = this.garage_rest_state();
    }
    goes_on
}

// Shows a page, which comes out of the dark.
fn garage_show(screen, page) {
    this.menu_clear();
    this.list_close();
    this.page = page;
    this.state = "arriving";
    this.desk_show(page == "main");
    if page != "main" {
        this.list_open(screen);
    }
    screen.fade_in([0.0, 0.0, 0.0], screen.values.fade);
}

// What the player does on the page.
fn garage_rest_state() {
    if this.page != "main" {
        "reading"
    } else if this.carried > 0 {
        "carrying"
    } else {
        "free"
    }
}

// Goes to another page.
fn garage_go(screen, page) {
    this.next_page = page;
    this.state = "switching";
    screen.fade_out([0.0, 0.0, 0.0], screen.values.fade);
}

// Opens a menu over the page, which goes on after it.
fn garage_open_menu(screen, kind) {
    this.before_menu = this.state;
    this.menu_start(screen, kind, 0);
    screen.sound(screen.values.sounds.accept);
}

// Shows everything about a borg or a part of a borg, which is known from now on.
fn garage_show_sheet(screen, number) {
    this.before_sheet = this.state;
    this.state = "looking";
    if this.page == "main" {
        this.garage_look_at(number);
        this.sheet = this.garage_unit(number);
    } else {
        this.list_look_at(number);
        this.sheet = this.list_chosen();
    }
    if this.page == "crystals" {
        let shown = this.sheet;
        this.sheet.count = 0;
        for crystal in this.kept.crystals {
            if crystal.borg == shown.borg && crystal.colour == shown.colour && crystal.part == shown.part {
                this.sheet.count += 1;
            }
        }
    }
    screen.sound(screen.values.sounds.accept);
    screen.fade_out([0.0, 0.0, 0.0], screen.values.fade);
}

// Goes on with the page once the sheet is closed.
fn garage_leave_sheet(screen) {
    this.sheet = ();
    this.state = "coming_back";
    if this.page == "main" {
        this.desk_refresh(screen);
    } else {
        this.list_show(screen);
    }
    screen.fade_in([0.0, 0.0, 0.0], screen.values.fade);
}

// Leaves when there is a force, otherwise warns.
fn garage_ask_leave(screen) {
    let values = screen.values;
    screen.sound(values.sounds.accept);
    if this.garage_has_no_force() {
        this.before_menu = this.state;
        this.warning_open(screen);
        return;
    }
    this.state = "leaving";
    screen.fade_out([0.0, 0.0, 0.0], values.leaving_fade);
    screen.silence(values.leaving_fade);
}

// Keeps what the player has done, or gives it back to the screen that has given the stock.
fn garage_leave(screen) {
    this.garage_write_forces(screen);
    let values = screen.values;
    let is_given = "stock" in screen.arguments;
    if !is_given {
        screen.keep("campaign", this.kept);
        screen.save();
    }
    if "is_visit" in screen.arguments && screen.arguments.is_visit {
        screen.close();
    } else if "back" in screen.arguments {
        let back = screen.arguments.back;
        if is_given {
            back.arguments.stock = this.kept;
        }
        screen.open(back.screen, back.arguments);
    } else {
        // The title gave its choice, and selects it again.
        screen.open(values.title, screen.arguments);
    }
}

// The player writes the name of the force.
fn garage_name(screen, sounds) {
    let name = this.entry.entry_update(screen, sounds);
    if name != () {
        this.forces[this.force].name = name;
        this.ring_name(screen);
        this.state = this.before_menu;
    }
}

// The window has another shape.
fn fit(screen) {
    this.list_fit(screen);
}

fn update(screen) {
    let values = screen.values;
    let state = this.state;
    switch state {
        "arriving" => if !screen.is_fading {
            this.state = if this.lesson != () { "learning" } else { this.garage_rest_state() };
        },
        "learning" => if !this.garage_teach(screen) {
            return;
        },
        "switching" => if !screen.is_fading {
            this.garage_show(screen, this.next_page);
        },
        "looking" => if !screen.is_fading {
            if this.sheet == () {
                this.garage_leave_sheet(screen);
            } else {
                screen.visit(values.sheet, #{ thing: this.sheet, is_crystal: this.page == "crystals", is_owner: true });
                this.sheet = ();
            }
        },
        "coming_back" => if !screen.is_fading {
            this.state = this.before_sheet;
        },
        "leaving" => if !screen.is_fading {
            this.garage_leave(screen);
            return;
        },
        "reading" => this.list_choose(screen, values),
        "menu" => this.menu_choose(screen, values.sounds),
        "menu_closing" => this.menu_wait_end(),
        "naming" => this.garage_name(screen, values.sounds),
        "warning" => this.warning_choose(screen),
    }
    if this.page == "main" {
        this.desk_update(screen, state);
    } else {
        this.list_draw(screen);
    }
    this.menu_draw(screen);
    this.warning_draw(screen);
    this.frame_update(screen);
}
