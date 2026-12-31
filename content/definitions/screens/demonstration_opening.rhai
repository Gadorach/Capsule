// The machines come over the stage with their forces, then they fight.

fn start(screen) {
    this.plan = demonstration_plan(screen);
    this.opening = new_battle_opening(screen, #{
        stage: this.plan.stage,
        fighters: players_fighters(screen, this.plan, []),
        is_watched: true,
    });
}

fn update(screen) {
    let values = screen.values;
    if screen.pressed("start") {
        screen.open(values.title);
    } else if this.opening.opening_update(screen) {
        screen.fight(this.plan, values.next, #{ opening_ticks: this.opening.tick });
    }
}
