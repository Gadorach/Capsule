// The main page of the garage: the hand takes the borgs of the box and puts them in the ring of the force.
// In these functions, `this` is the garage.

fn desk_open(screen) {
    this.view = new_view(screen.values.desk);
    this.desk_look(screen);
    this.box_open(screen);
    this.ring_open(screen);
    this.hand_open(screen);
    this.ring_make(screen, 0.0);
    this.ring_draw(screen);
}

fn desk_show(is_shown) {
    for layer in [this.wall_layer, this.box_layer, this.cells_layer, this.ring_layer, this.hand_layer, this.front_layer] {
        layer.visible = is_shown;
    }
}

// Shows what the box and the ring hold after a change.
fn desk_refresh(screen) {
    this.box_fill(screen);
    this.ring_fill(screen);
}

// `state` is what the page does during this tick.
fn desk_update(screen, state) {
    let values = screen.values;
    this.desk_look(screen);
    if this.memory_is_open && ["free", "carrying"].contains(state) && desk_is_left(screen) {
        this.memory_close(screen);
        this.state = this.garage_rest_state();
        state = this.state;
    }
    switch state {
        "free" => this.desk_choose(screen, values),
        "carrying" => this.desk_carry(screen, values),
    }
    this.ring_moving = max(this.ring_moving - 1, 0);
    this.ring_turning = max(this.ring_turning - 1, 0);
    this.box_draw(screen);
    this.ring_draw(screen);
    this.hand_draw(screen);
}

// Whether the player does something else than moving the borgs.
fn desk_is_left(screen) {
    ["start", "previous", "next", "extra", "other"].some(|button| screen.pressed(button))
}

// Turns the ring, hides it and moves the hand.
fn desk_move(screen, values) {
    let ring = values.ring;
    if !this.hides_ring {
        if this.ring_turning == 0 && this.carried == 0 {
            let count = this.forces.len();
            if screen.held("cross_left") || screen.held("cross_down") {
                this.ring_go(screen, (this.force + count - 1) % count);
                screen.sound(values.sounds.turn);
            } else if screen.held("cross_right") || screen.held("cross_up") {
                this.ring_go(screen, (this.force + 1) % count);
                screen.sound(values.sounds.turn);
            }
        }
        if this.ring_moving == 0 {
            let count = this.ring_radii.len();
            let step = if screen.held("view_up") || screen.held("view_left") {
                count - 1
            } else if screen.held("view_down") || screen.held("view_right") {
                1
            } else {
                0
            };
            if step != 0 {
                this.ring_first = (this.ring_first + step) % count;
                this.ring_moving = ring.step_ticks;
                screen.sound(values.sounds.move);
            }
        }
    }
    if screen.pressed("detail") {
        this.hides_ring = !this.hides_ring;
        screen.sound(values.sounds.turn);
    }
    this.hand_move(screen);
}

// Whether the hand is over a borg of the box that is not in the force yet.
fn desk_is_free(number) {
    number > 0 && !this.garage_is_in_force(number)
}

// The hand is free.
fn desk_choose(screen, values) {
    this.desk_move(screen, values);
    if screen.pressed("start") {
        this.garage_ask_leave(screen);
    } else if screen.pressed("previous") {
        this.garage_go(screen, "crystals");
        screen.sound(values.sounds.accept);
    } else if screen.pressed("next") {
        this.garage_go(screen, "warehouse");
        screen.sound(values.sounds.accept);
    } else if screen.pressed("confirm") {
        if !this.memory_is_open && this.memory_is_reached(screen) {
            this.memory_open(screen);
        }
        if this.memory_is_open {
            this.memory_take(screen, values.sounds);
        } else if this.slot >= 0 && this.hovered > 0 {
            this.forces[this.force].slots[this.slot] = 0;
            this.desk_take(screen, values);
        } else if this.cell >= 0 && this.desk_is_free(this.hovered) {
            this.desk_take(screen, values);
        }
    } else {
        this.desk_open_more(screen, values);
    }
}

// Shows everything about the borg of the hand, or opens the menu of the force.
fn desk_open_more(screen, values) {
    if screen.pressed("extra") {
        let number = this.menu_borg();
        if number > 0 {
            this.garage_show_sheet(screen, number);
        } else {
            screen.sound(values.sounds.refuse);
        }
    } else if screen.pressed("other") {
        this.garage_open_menu(screen, "force");
    }
}

// Takes the borg under the hand.
fn desk_take(screen, values) {
    this.carried = this.hovered;
    this.state = "carrying";
    screen.sound(values.sounds.accept);
    this.desk_carry_known(screen);
}

// Shows what has changed, the borg in the hand being known from now on.
fn desk_carry_known(screen) {
    this.garage_look_at(this.carried);
    this.desk_refresh(screen);
}

fn desk_drop(screen) {
    this.carried = 0;
    this.state = "free";
    this.desk_carry_known(screen);
}

// The hand carries a borg.
fn desk_carry(screen, values) {
    this.desk_move(screen, values);
    if screen.pressed("cancel") {
        this.desk_drop(screen);
        screen.sound(values.sounds.cancel);
        return;
    }
    if !screen.pressed("confirm") {
        this.desk_open_more(screen, values);
        return;
    }
    if this.memory_is_open {
        this.memory_put(screen, values.sounds);
    } else if this.cell >= 0 {
        let from = this.garage_unit(this.carried).place;
        if this.cell == from {
            this.desk_drop(screen);
        } else {
            // The borgs of the two cells change places, and the hand keeps what is in the first one now.
            this.garage_swap_cells(from, this.cell);
            this.carried = this.cells[from];
            if this.garage_is_in_force(this.carried) {
                this.carried = 0;
            }
            if this.carried == 0 {
                this.desk_drop(screen);
            } else {
                this.desk_carry_known(screen);
            }
        }
        screen.sound(values.sounds.accept);
    } else if this.slot >= 0 && !this.garage_is_in_force(this.carried) {
        let other = this.forces[this.force].slots[this.slot];
        this.forces[this.force].slots[this.slot] = this.carried;
        this.carried = other;
        if other == 0 {
            this.state = "free";
        }
        this.desk_carry_known(screen);
        screen.sound(values.sounds.accept);
    }
}
