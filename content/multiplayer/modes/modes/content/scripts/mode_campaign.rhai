// The campaigns that the modes change. Each one is kept under the name of its mode, apart from the one of the player.
// These functions take the place of those of the game. In those that change it, `this` is the campaign.

// What the mode of the campaign that is played changes, or nothing for the one of the game.
fn campaign_mode(screen) {
    let name = screen.used_part("campaign");
    let tables = screen.definitions("tables");
    if tables.contains(name) {
        tables[name].get("campaign")
    }
}

// The borgs that take the place of others in the battle, and how much stronger the other side is.
fn battle_changed(screen, plan, limits) {
    let mode = campaign_mode(screen);
    if mode == () {
        return plan;
    }
    let kept = screen.saved("campaign");
    let battles = if kept == () { 0 } else { kept.battles };
    if "growth" in mode {
        plan.teams[1] = battle_boosted(plan.teams[1], limits, mode_ramp(mode.growth, battles));
    }
    let pool = mode_pool(screen);
    let changes = #{
        pool: pool,
        rares: pool.filter(|entry| entry.cost >= mode.rare),
        share: mode_ramp(mode.rare_share, battles),
        costs: mode.get("costs"),
    };
    for position in 0..plan.teams[1].commanders.len() {
        for slot in 0..plan.teams[1].commanders[position].squad.len() {
            let own = plan.teams[1].commanders[position].squad[slot].borg;
            plan.teams[1].commanders[position].squad[slot].borg = borg_drawn(screen, own, changes);
        }
    }
    if "waves" in plan.teams[1] {
        for track in 0..plan.teams[1].waves.len() {
            plan.teams[1].waves[track] = steps_drawn(screen, plan.teams[1].waves[track], changes);
        }
    }
    plan
}

fn steps_drawn(screen, steps, changes) {
    for position in 0..steps.len() {
        if "borg" in steps[position] {
            steps[position].borg = borg_drawn(screen, steps[position].borg, changes);
        } else if "steps" in steps[position] {
            steps[position].steps = steps_drawn(screen, steps[position].steps, changes);
        }
    }
    steps
}

// The borg that comes in the place of another one. Those that no battle draws, such as the giants, stay what they are.
fn borg_drawn(screen, borg, changes) {
    let own = changes.pool.find(|entry| entry.borg == borg);
    if own == () {
        return borg;
    }
    let is_rare = screen.random(100) < changes.share;
    if !is_rare && changes.costs == () {
        return borg;
    }
    let known = if is_rare {
        changes.rares
    } else {
        let least = own.cost * changes.costs[0] / 100;
        let most = own.cost * changes.costs[1] / 100;
        changes.pool.filter(|entry| entry.cost >= least && entry.cost <= most)
    };
    if known.is_empty() { borg } else { known[screen.random(known.len())].borg }
}

// Whether borgs that are hurt stay so. They do once the player has several of them to choose from.
fn campaign_wounds(screen) {
    this.builds_force && "growth" in (campaign_mode(screen) ?? #{})
}

fn campaign_suffer(screen, hurt) {
    if !this.campaign_wounds(screen) {
        return;
    }
    for unit in hurt {
        let index = this.owned.index_of(|own| own.number == unit.number);
        if index < 0 {
            continue;
        }
        if unit.health > 0 {
            this.owned[index].health = unit.health;
        } else {
            this.owned.remove(index);
        }
    }
    this.stock_mend_forces();
}

// Nothing is left to do without any borg.
fn campaign_stops(screen) {
    if !this.campaign_wounds(screen) || !this.owned.is_empty() || !this.stored.is_empty() {
        return;
    }
    let mode = screen.used_part("campaign");
    let memory = mode_memory(screen);
    let won = this.records.battles.won;
    let is_best = won > (memory.records.get(mode) ?? 0);
    if is_best {
        memory.records[mode] = won;
        mode_remember(screen, memory);
    }
    let defeated = [];
    for borg in this.met.keys() {
        for count in 0..this.met[borg] {
            defeated.push(borg);
        }
    }
    let run = #{
        mode: mode,
        round: won,
        ticks: this.records.ticks,
        players: [#{ points: this.score, defeated: defeated }],
    };
    #{ screen: mode_common(screen).screens.end, arguments: #{ run: run, is_best: is_best } }
}

fn campaign_gives(screen, borg, colour) {
    let mode = campaign_mode(screen);
    if mode == () || !("growth" in mode) {
        return true;
    }
    screen.definitions("borgs")[borg].energy_cost[colour] < mode.rare
}
