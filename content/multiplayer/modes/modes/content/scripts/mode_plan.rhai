// The battles of the modes: the players on the first side, and rivals who grow from one battle to the next one.

// What the screen that opens the next battle is given.
fn mode_opening(screen, run) {
    let screens = mode_common(screen).screens;
    let stages = screen.definitions("tables").challenge_stages.rows.map(|row| row.stage);
    if "conquest" in run {
        run.stage = run.conquest.territories[run.conquest.target].stage;
    } else {
        let last = run.stage;
        stages.retain(|stage| stage != last);
        run.stage = stages[screen.random(stages.len())];
    }
    let names = ["", "", "", ""];
    for player in run.players {
        names[player.port] = player.name;
    }
    let opening = #{ number: run.round + 1, names: names };
    if "waves" in mode_rules(screen, run.mode) {
        let invasion = invasion_plan(screen, run);
        // The sizes of the waves tell which ones are over.
        run.sizes = invasion.sizes;
        opening += #{ plan: invasion.plan, next: screens.invasion };
    } else if "bracket" in run {
        opening += #{ plan: match_plan(screen, run), next: mode_rules(screen, run.mode).battle };
    } else if "conquest" in run {
        opening += #{ plan: siege_plan(screen, run), next: mode_rules(screen, run.mode).battle };
    } else {
        opening += #{ plan: mode_plan(screen, run), next: screens.battle };
    }
    opening + #{ arguments: #{ run: run } }
}

fn mode_plan(screen, run) {
    let rules = mode_rules(screen, run.mode);
    let starts = new_battle_starts(screen, run.stage);
    let players = player_commanders(run, starts);
    let rivals = [];
    for squad in rival_squads(screen, rules.rivals, run.round) {
        rivals.push(#{ skill: mode_ramp(rules.rivals.skill, run.round), squad: squad, start: starts.next_start(1) });
    }
    let teams = [#{ commanders: players, has_energy: true }, #{ commanders: rivals, has_energy: true }];
    battle_of_mode(screen, run, teams, #{ time_out: "draw", time: mode_common(screen).battle.ticks })
}

// A battle on the stage of a run, which has the rules of its mode.
fn battle_of_mode(screen, run, teams, ending) {
    let stage = stage_at(screen, run.stage, screen.random(mode_common(screen).battle.times));
    let plan = #{
        stage: stage,
        obstacles: screen.random(screen.definitions("stages")[stage].obstacles.len()),
        teams: teams,
        ending: ending,
    };
    let rules = mode_rules(screen, run.mode).get("rules");
    if rules != () {
        plan.rules = rules;
    }
    plan
}

// The players who still have a borg, in the order of their views.
fn player_commanders(run, starts) {
    let commanders = [];
    for player in run.players {
        if !player.squad.is_empty() {
            commanders.push(#{
                is_player: true,
                port: player.port,
                view: commanders.len(),
                squad: player.squad,
                start: starts.next_start(0),
            });
        }
    }
    commanders
}

// Whether a boss leads the rivals of a round, or a wave.
fn is_boss_round(rules, round) {
    "boss" in rules && (round + 1) % rules.boss.every == 0
}

// The squads of the rivals of a round, who share its energy and all have a borg at least.
fn rival_squads(screen, rivals, round) {
    let energy = mode_ramp(rivals.energy, round);
    let dearest = mode_ramp(rivals.dearest, round);
    let level = mode_ramp(rivals.level, round);
    let slots = mode_common(screen).battle.slots;
    let squads = [];
    if is_boss_round(rivals, round) {
        let boss = drawn_borgs(screen, rivals.boss.costs, 1)[0];
        squads.push([mode_member(screen, boss, level + rivals.boss.level)]);
        energy *= rivals.boss.share;
    }
    let first = squads.len();
    for commander in first..max(mode_ramp(rivals.commanders, round), first + 1) {
        squads.push([]);
    }
    let pool = mode_pool(screen);
    let next = first;
    while squads[next].len() < slots {
        let limit = min(dearest, energy);
        let known = pool.filter(|entry| entry.cost <= limit);
        if known.is_empty() {
            break;
        }
        let entry = known[screen.random(known.len())];
        energy -= entry.cost;
        squads[next].push(mode_member(screen, entry.borg, level));
        next = if next + 1 < squads.len() { next + 1 } else { first };
    }
    squads.retain(|squad| !squad.is_empty());
    squads
}
