// The players come over the stage with their forces, then the battle starts.
// The arguments are the battle, its number, the names of the forces by controller, the screen that leads the battle
// and what that screen is given.

fn start(screen) {
    let request = screen.arguments;
    this.opening = new_battle_opening(screen, #{
        stage: request.plan.stage,
        fighters: players_fighters(screen, request.plan, request.names),
        number: request.number,
    });
}

fn update(screen) {
    if this.opening.opening_update(screen) {
        let request = screen.arguments;
        // Some battles count the ticks of the whole course they are in.
        screen.fight(request.plan, request.next, request.arguments + #{ opening_ticks: this.opening.tick });
    }
}
