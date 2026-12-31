// The game calls these functions for every unit, which is `this`.

fn on_start() {
    this.memory.jumps = 0;
}

fn on_action(name) {
    if "lightness" in this.borg.extra && name.contains("jump") {
        this.memory.jumps += 1;
    }
}

fn on_tick() {
    if "lightness" in this.borg.extra && !this.grounded {
        this.vertical_speed += this.borg.extra.lightness * min(this.memory.jumps, 5);
    }
    if this.grounded {
        this.memory.jumps = 0;
    }
}
