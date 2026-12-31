// What the menus of the garage do.
// In these functions, `this` is the garage.

// The lines of a menu the player cannot choose now.
fn menu_disabled(screen, kind) {
    let limits = stock_limits(screen);
    let disabled = [];
    if kind == "force" {
        let number = this.menu_borg();
        if this.carried > 0 {
            disabled += [0, 1, 2, 3];
        } else {
            if this.garage_is_empty(this.force) {
                disabled += [2, 3];
            }
            if !this.garage_has_room() {
                disabled.push(2);
            }
        }
        if number == 0 {
            disabled += [4, 5];
        } else {
            if this.kept.stored.len() >= limits.warehouse {
                disabled.push(4);
            }
            if this.kept.stock_stays(screen, this.garage_unit(number).borg) {
                disabled.push(5);
            }
        }
    } else if kind == "stored" {
        if this.kept.owned.len() >= limits.box {
            disabled.push(0);
        }
        if this.kept.stock_stays(screen, this.list_chosen().borg) {
            disabled.push(1);
        }
    }
    disabled
}

// The borg the menu of the force is about: the one the hand carries, or the one under it.
fn menu_borg() {
    if this.carried > 0 { this.carried } else { this.hovered }
}

fn menu_choice(screen, kind, chosen) {
    switch kind {
        "force" => this.choose_for_force(screen, chosen),
        "discard" => this.choose_discard(screen, chosen),
        "sort" | "sort_crystals" => {
            let orders = screen.values.menu.orders[kind];
            if chosen < orders.len() {
                this.list.order_choose(orders[chosen]);
                this.list_fill(screen);
                this.menu_stop(screen, this.before_menu);
            } else {
                this.opener = kind;
                this.menu_start(screen, "kind", 0);
            }
        }
        "kind" => {
            this.list.kind = if chosen > 0 { screen.definitions("affinities").ids[chosen - 1] };
            this.list.first = 0;
            this.list.chosen = 0;
            this.list_fill(screen);
            this.menu_stop(screen, this.before_menu);
        }
        "stored" => if chosen == 0 {
            this.garage_retrieve(screen, this.list_chosen().number);
            this.list_fill(screen);
            this.menu_stop(screen, this.before_menu);
        } else {
            this.opener = kind;
            this.menu_start(screen, "discard", 1);
        },
        "crystal" => {
            this.opener = kind;
            this.menu_start(screen, "discard", 1);
        }
    }
}

fn choose_for_force(screen, chosen) {
    let number = this.menu_borg();
    switch chosen {
        0 => this.garage_go(screen, "roster"),
        1 => {
            this.menu_stop(screen, this.before_menu);
            this.state = "naming";
            let name = this.forces[this.force].name;
            this.entry.entry_open(screen, if name == () { "" } else { name });
        }
        2 => {
            let copy = this.garage_copy_force();
            if copy != () {
                this.ring_go(screen, copy);
            }
            this.menu_stop(screen, this.before_menu);
        }
        3 => {
            this.garage_disband_force();
            this.desk_refresh(screen);
            this.menu_stop(screen, this.before_menu);
        }
        4 => {
            this.garage_look_at(number);
            this.garage_store(screen, number);
            this.desk_forget(screen, number);
            this.menu_stop(screen, "free");
        }
        5 => {
            this.garage_look_at(number);
            this.opener = "force";
            this.menu_start(screen, "discard", 1);
        }
    }
}

// Throws the borg or the part away, or not.
fn choose_discard(screen, chosen) {
    if chosen == 0 {
        if this.page == "main" {
            let number = this.menu_borg();
            this.garage_discard(number);
            this.desk_forget(screen, number);
            this.before_menu = "free";
        } else {
            let number = this.list_chosen().number;
            let kind = if this.page == "crystals" { "crystals" } else { "stored" };
            this.kept[kind].remove(this.kept[kind].index_of(|thing| thing.number == number));
            this.list_fill(screen);
        }
    }
    this.menu_stop(screen, this.before_menu);
}

// Nothing holds a borg any more once it has gone.
fn desk_forget(screen, number) {
    if this.carried == number {
        this.carried = 0;
    }
    if this.hovered == number {
        this.hovered = 0;
    }
    this.desk_refresh(screen);
}
