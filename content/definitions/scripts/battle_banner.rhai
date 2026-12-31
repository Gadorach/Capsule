// The words that jump over the battle: ready, fight, and the end.
// In the functions that change it, `this` is the banner.

fn new_battle_banner(settings, layer) {
    #{ settings: settings, layer: layer, actor: (), tick: 0, ticks: 0 }
}

fn banner_show(name) {
    let words = this.settings.words[name];
    this.banner_hide();
    this.actor = gauge_put(this.layer, this.settings.scene, words.piece, this.settings.place);
    this.tick = 0;
    this.ticks = words.ticks;
    this.actor.size = this.banner_size();
}

fn banner_hide() {
    if this.actor != () {
        this.layer.remove(this.actor);
        this.actor = ();
    }
}

fn banner_update() {
    if this.actor == () {
        return;
    }
    this.tick += 1;
    if this.tick >= this.ticks {
        this.banner_hide();
        return;
    }
    this.actor.size = this.banner_size();
}

fn banner_size() {
    size_at(this.settings.sizes, this.tick)
}

// Size between the two moments around a tick, each moment being a tick and a size.
fn size_at(sizes, tick) {
    for next in 1..sizes.len() {
        if tick < sizes[next][0] {
            let before = sizes[next - 1];
            let share = (tick - before[0]).to_float() / (sizes[next][0] - before[0]);
            return before[1] + (sizes[next][1] - before[1]) * share;
        }
    }
    sizes[sizes.len() - 1][1]
}
