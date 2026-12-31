// The collection: the player goes through the list of the borgs, and looks at those that are known.

fn start(screen) {
    let values = screen.values;
    screen.background(0.0, 0.0, 0.0);
    this.state = "appearing";
    this.tick = 0;
    this.layer = screen.layer();
    this.layer.light_with("list");
    this.layer.has_haze = false;
    this.layer.sorted = true;
    this.layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.field_of_view);
    this.words = screen.layer();
    this.frame = new_collection_frame(screen, this.layer);
    let kept = screen.saved("campaign");
    if kept == () {
        kept = new_stock();
    } else {
        kept.stock_complete(screen);
    }
    this.list = new_collection_list(screen, this.layer, this.words, kept.known);
    this.add_order(screen);
    this.list.collection_show(screen, this.shift);
    this.show_all(false);
    screen.fade_in(values.fades.start.colour, values.fades.start.ticks);
}

// The window has another shape.
fn fit(screen) {
    this.list.collection_fit(screen, this.layer, this.words);
    this.list.collection_show(screen, this.shift);
}

fn show_all(is_shown) {
    this.layer.visible = is_shown;
    this.words.visible = is_shown;
}

// The words over the list, and the name of its order.
fn add_order(screen) {
    let settings = screen.values.order;
    let layout = settings.layout;
    this.shift = layout.borgs;
    let words = this.words.held(settings.hold);
    let title = words.write("messages", order_name(screen, 0));
    this.order = words.write("messages", order_name(screen, 1));
    title.x = layout.place[0];
    this.order.x = layout.place[0] + layout.name;
    for text in [title, this.order] {
        text.y = -layout.place[1];
        text.size = settings.size;
        text.advance = settings.advance;
        text.colour = settings.colour;
    }
}

fn order_name(screen, row) {
    screen.translate(screen.definitions("tables").collection_orders.rows[row].text)
}

fn update(screen) {
    let values = screen.values;
    switch this.state {
        "appearing" => {
            if !screen.is_fading {
                this.show_all(true);
                this.state = "arriving";
                screen.music(values.music);
                screen.fade_in([0.0, 0.0, 0.0], values.fades.arriving);
            }
            return;
        }
        "arriving" => if !screen.is_fading {
            this.state = "reading";
        },
        "reading" => this.read_list(screen, values),
        "looking" => if !screen.is_fading {
            this.show_sheet(screen, values);
            return;
        },
        "returning" => {
            this.state = "arriving";
            screen.fade_in([0.0, 0.0, 0.0], values.fades.sheet);
        }
        "leaving" => {
            this.tick += 1;
            if this.tick >= values.fades.leaving + values.fades.rest {
                // The title gave its choice, and selects it again.
                screen.open(values.title, screen.arguments);
            }
        }
    }
    this.frame.collection_frame_draw(values.frame, values.list.step * this.list.chosen);
}

// Moves in the list, sorts it, looks at a borg or leaves.
fn read_list(screen, values) {
    let sounds = values.sounds;
    if screen.pressed("other") {
        let fields = values.order.fields;
        this.list.order = (this.list.order + 1) % fields.len();
        this.list.collection_sort(screen, fields[this.list.order]);
        this.list.collection_show(screen, this.shift);
        this.order.write(order_name(screen, this.list.order + 1));
        screen.sound(sounds.move);
    } else if screen.pressed("extra") || screen.pressed("confirm") {
        if this.list.collection_chosen().is_known {
            this.state = "looking";
            screen.sound(sounds.accept);
            screen.fade_out([0.0, 0.0, 0.0], values.fades.sheet);
        } else {
            screen.sound(sounds.refuse);
        }
    } else if screen.pressed("cancel") {
        this.state = "leaving";
        this.tick = 0;
        screen.sound(sounds.cancel);
        screen.fade_out([0.0, 0.0, 0.0], values.fades.leaving);
        screen.silence(values.fades.leaving);
    } else if this.list.collection_move(screen) {
        this.frame.bar_tick = 0;
        this.list.collection_show(screen, this.shift);
        screen.sound(sounds.move);
    }
}

// Shows everything about the chosen borg, as it is at first.
fn show_sheet(screen, values) {
    let entry = this.list.collection_chosen();
    let thing = #{ borg: entry.borg, colour: "normal", level: 0, experience: 0 };
    screen.visit(values.sheet, #{ thing: thing, is_crystal: false, is_owner: entry.is_owned });
    this.state = "returning";
}
