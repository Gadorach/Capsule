// The gauges of a battle that nothing leads: it starts at once, and goes on once a team has won.

fn start(screen) {
    this.panel = new_battle_panel(screen);
    this.is_over = false;
    screen.runs_battle = true;
    screen.plays_battle = true;
}

fn update(screen) {
    if screen.battle.is_over && !this.is_over {
        this.is_over = true;
        this.panel.banner.banner_show("over");
    }
    this.panel.panel_update(screen, true, true);
}
