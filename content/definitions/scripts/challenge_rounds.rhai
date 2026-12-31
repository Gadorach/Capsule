// The battles of a course of the challenge, which are drawn one after the other.
// A course that is played has its number, the battles that are won, the last stage, the ticks it has lasted, and
// its players, each with a controller, a squad, the name of its force, its points and the borgs it has defeated.

fn new_challenge_run(course, players) {
    #{
        course: course,
        round: 0,
        stage: (),
        ticks: 0,
        players: players.map(|player| player + #{ points: 0, defeated: [] }),
    }
}

// How many battles a course has.
fn challenge_length(screen, course) {
    screen.definitions("tables").challenge_rounds.rows[course].rounds
}

// What the screen that opens the next battle is given.
fn challenge_opening(screen, run) {
    let tables = screen.definitions("tables");
    let stages = tables.challenge_stages.rows.map(|row| row.stage);
    let last = run.stage;
    stages.retain(|stage| stage != last);
    run.stage = stages[screen.random(stages.len())];
    let names = ["", "", "", ""];
    for player in run.players {
        names[player.port] = player.name;
    }
    #{
        plan: challenge_plan(screen, tables, run),
        number: run.round + 1,
        names: names,
        next: "challenge_battle",
        arguments: #{ run: run },
    }
}

// The players are on the first side. The machine completes it, then fights on the other one.
fn challenge_plan(screen, tables, run) {
    let rules = tables.challenge_rules;
    let teams = [];
    let missing = [];
    for side in 0..2 {
        teams.push(#{
            commanders: [],
            has_energy: true,
            only_players_cost: side == 0,
            outlives_squads: side == 0,
            halves_machine: side == 0,
            handicap: tables.challenge_handicaps.rows[run.course].sides[side],
        });
        missing.push(rules.fighters);
    }
    missing[0] -= run.players.len();
    let starts = new_battle_starts(screen, run.stage);
    for place in 0..rules.places {
        let side = 0;
        let commander = ();
        for (player, view) in run.players {
            if player.port == place {
                commander = #{ is_player: true, port: place, view: view, squad: player.squad };
            }
        }
        if commander == () {
            if missing[0] == 0 {
                side = 1;
            }
            if missing[side] == 0 {
                continue;
            }
            missing[side] -= 1;
            commander = #{
                skill: tables.challenge_skills.rows[run.course].sides[side],
                squad: challenge_squad(screen, tables, run, side),
            };
            if commander.squad.is_empty() {
                continue;
            }
        }
        commander.start = starts.next_start(side);
        teams[side].commanders.push(commander);
    }
    let stage = stage_at(screen, run.stage, screen.random(rules.times));
    #{
        stage: stage,
        // One of the lists of what can be broken on the stage.
        obstacles: screen.random(screen.definitions("stages")[stage].obstacles.len()),
        teams: teams,
        ending: #{ time_out: "draw", time: rules.ticks },
    }
}

// Draws borgs among the groups of a battle until the energy of a side does not pay for the next one.
fn challenge_squad(screen, tables, run, side) {
    let rules = tables.challenge_rules;
    let kinds = rules.sides[side];
    let most = tables[kinds.counts].rows[run.course].values[run.round];
    let energy = tables[kinds.energies].rows[run.course].values[run.round];
    let numbers = tables[kinds.groups].rows[run.course].values;
    let groups = screen.definitions("groups");
    let borgs = screen.definitions("borgs");
    let squad = [];
    for slot in 0..most {
        let number = numbers[run.round * rules.draws + screen.random(rules.draws)];
        let group = groups[if number < 10 { `group_0${number}` } else { `group_${number}` }].borgs;
        let borg = group[screen.random(group.len())];
        energy -= brought_cost(#{ cost: borgs[borg].energy_cost.normal }, rules.share);
        if energy < 0 {
            break;
        }
        squad.push(#{ borg: borg, colour: "normal", level: 0 });
    }
    squad
}
