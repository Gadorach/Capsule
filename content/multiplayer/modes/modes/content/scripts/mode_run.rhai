// The runs of the modes: the battles of one follow each other until the players lose.
// A run has its mode, the battles that are won, the last stage, the ticks it has lasted, what each player can choose,
// and its players, each with a controller, a name, a squad, the borgs it has lost, points and those it has defeated.

// What every mode shares.
fn mode_common(screen) {
    screen.definitions("tables").mode_common
}

// The rules of a mode.
fn mode_rules(screen, mode) {
    screen.definitions("tables")[mode]
}

// The modes, in the order they are shown.
fn mode_list(screen) {
    screen.definitions("tables").mode_list.rows.map(|row| row.mode)
}

// A number that grows from one battle to the next one, up to a limit.
fn mode_ramp(ramp, round) {
    min(ramp.from + ramp.step * round * 1.0, ramp.most * 1.0).to_int()
}

// A run at its beginning, for players who each have a controller, a name and a squad.
fn new_mode_run(screen, mode, players) {
    let run = #{
        mode: mode,
        round: 0,
        stage: (),
        ticks: 0,
        offers: [],
        players: players.map(|player| player + #{ lost: [], points: 0, defeated: [] }),
    };
    if "bracket" in mode_rules(screen, mode) {
        run.bracket = new_bracket(screen, run);
    } else if "conquest" in mode_rules(screen, mode) {
        run.conquest = new_conquest(screen, run);
    }
    run
}

// The players of a mode that gives them their first borgs.
fn drawn_players(screen, mode, ports) {
    let rules = mode_rules(screen, mode);
    let players = [];
    for port in ports {
        let squad = [];
        for borg in drawn_borgs(screen, rules.team.costs, rules.team.count) {
            squad.push(mode_member(screen, borg, rules.team.level));
        }
        players.push(#{ port: port, name: screen.translate(rules.name).to_upper(), squad: squad });
    }
    players
}

// The controllers of some players, the first one having its own and the others those that are plugged in, if any.
fn next_ports(screen, first, count) {
    let others = [1, 2, 3].map(|step| (first + step) % 4);
    let plugged = others.filter(|port| screen.port(port).is_there);
    let ports = [first] + plugged + others.filter(|port| !plugged.contains(port));
    ports.extract(0, count)
}

// Where a run goes on: what its players still have to choose, or the next battle.
fn run_goes_on(screen, run) {
    let screens = mode_common(screen).screens;
    for (offers, player) in run.offers {
        if !offers.is_empty() {
            return #{ screen: screens.reward, arguments: #{ run: run, player: player } };
        }
    }
    #{ screen: mode_rules(screen, run.mode).get("camp") ?? screens.camp, arguments: #{ run: run } }
}

// A borg of a squad.
fn mode_member(screen, borg, level) {
    #{ borg: borg, colour: mode_common(screen).draw.colour, level: level }
}

// The energy of a borg of a squad.
fn member_cost(screen, unit) {
    screen.definitions("borgs")[unit.borg].energy_cost[unit.colour]
}

// Position of the dearest borg of a squad, or of the one that costs the least.
fn member_at_edge(screen, squad, is_dearest) {
    let found = 0;
    let edge = ();
    for (unit, position) in squad {
        let cost = member_cost(screen, unit);
        if edge == () || (if is_dearest { cost > edge } else { cost < edge }) {
            edge = cost;
            found = position;
        }
    }
    found
}

// Some borgs drawn among those whose energy is between two others, all different as long as there are enough of them.
fn drawn_borgs(screen, costs, count) {
    let known = mode_pool(screen).filter(|entry| entry.cost >= costs[0] && entry.cost <= costs[1]);
    let left = known;
    let drawn = [];
    while drawn.len() < count && !known.is_empty() {
        if left.is_empty() {
            left = known;
        }
        drawn.push(left.remove(screen.random(left.len())).borg);
    }
    drawn
}

// Every borg that can be drawn, with its energy.
fn mode_pool(screen) {
    let tables = screen.definitions("tables");
    let borgs = screen.definitions("borgs");
    let draw = mode_common(screen).draw;
    let pool = [];
    for row in tables.borg_list.rows {
        if "borg" in row && !(row.borg in draw.never) && borgs.contains(row.borg) {
            pool.push(#{ borg: row.borg, cost: borgs[row.borg].energy_cost[draw.colour] });
        }
    }
    pool
}

// What the player keeps of the modes: the runs under way and the best ones, by mode.
fn mode_memory(screen) {
    let kept = screen.saved(mode_common(screen).memory.name);
    if kept == () { #{ runs: #{}, records: #{} } } else { kept }
}

// The runs that can go on, by mode. One that names something no content brings, as when a mod is turned off, waits for it.
fn mode_runs(screen, memory) {
    let known = #{};
    let named = mode_common(screen).memory.named;
    for name in named.keys() {
        known[name] = screen.definitions(named[name]).ids;
    }
    let runs = #{};
    for mode in memory.runs.keys() {
        if mode_is_there(known, memory.runs[mode]) {
            runs[mode] = memory.runs[mode];
        }
    }
    runs
}

// Whether everything that a part of a run names is known.
fn mode_is_there(known, part) {
    if type_of(part) == "array" {
        return part.all(|one| mode_is_there(known, one));
    }
    if type_of(part) != "map" {
        return true;
    }
    for name in part.keys() {
        if name in known && part[name] != () && !(part[name] in known[name]) || !mode_is_there(known, part[name]) {
            return false;
        }
    }
    true
}

fn mode_remember(screen, memory) {
    screen.keep(mode_common(screen).memory.name, memory);
    screen.save();
}

fn mode_run_kept(screen, run) {
    let memory = mode_memory(screen);
    memory.runs[run.mode] = run;
    mode_remember(screen, memory);
}

// Ends a run, and tells whether it is the longest one of its mode.
fn mode_run_ended(screen, run) {
    let memory = mode_memory(screen);
    memory.runs.remove(run.mode);
    let is_best = run.round > (memory.records.get(run.mode) ?? 0);
    if is_best || !(run.mode in memory.records) {
        memory.records[run.mode] = run.round;
    }
    mode_remember(screen, memory);
    is_best
}

// The highest campaign under way in the saves of the player, from which the modes open.
fn mode_playthrough(screen, saves) {
    let highest = 1;
    for number in 1..=saves {
        let campaign = screen.saved_in(number, "campaign");
        if campaign != () {
            highest = max(highest, (campaign.get("clears") ?? 0) + 1);
        }
    }
    highest
}

// Where a run is, or was at best: the name of a round for a tournament, a number otherwise, which goes from `first`.
fn mode_place(screen, rules, round, first) {
    if rules.counts == "places" {
        screen.translate(mode_common(screen).texts.places[round])
    } else {
        round + first
    }
}

// A text of the modes in the language of the player, with a number in it.
fn mode_text(screen, name, number) {
    let text = screen.translate(mode_common(screen).texts[name]);
    text.replace("{0}", number.to_string());
    text
}

// Tells those who do not see the game which mode is played, and where the run is.
fn mode_is_told(screen, run) {
    let rules = mode_rules(screen, run.mode);
    let step = if rules.counts == "places" {
        mode_place(screen, rules, run.round, 0)
    } else {
        mode_text(screen, rules.counts, run.round + 1)
    };
    screen.told_as("mode", screen.translate(rules.name));
    screen.told_as("step", step);
}
