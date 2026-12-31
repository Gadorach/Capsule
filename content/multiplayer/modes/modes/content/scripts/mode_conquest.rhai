// The territories of a conquest: who holds them, those that can be attacked, and what each battle changes.
// A territory has a place of the map, a stage, the name and the squad of those who hold it, their commander if any, and
// what it gives. The place where the player begins is not one of them.

fn new_conquest(screen, run) {
    let settings = mode_rules(screen, run.mode).conquest;
    let commanders = settings.commanders;
    let territories = [];
    for known in settings.territories {
        let territory = #{
            place: known.place,
            stage: known.stage,
            gift: known.gift,
            is_guarded: known.get("is_guarded") ?? false,
            is_taken: false,
            // Whether what is only given once has been given.
            is_spent: false,
        };
        if territory.is_guarded {
            let lead = mode_member(screen, drawn_borgs(screen, settings.guard.costs, 1)[0], settings.guard.level);
            let left = known.energy - member_cost(screen, lead);
            territory += #{
                name: screen.translate(settings.guard.name),
                commander: (),
                squad: [lead] + commander_squad(screen, (), settings.dearest, left, 0),
            };
        } else {
            let commander = commanders.remove(screen.random(commanders.len()));
            territory += #{
                name: screen.translate(screen.definitions("commanders")[commander].name),
                commander: commander,
                squad: commander_squad(screen, commander, settings.dearest, known.energy, 0),
            };
        }
        territories.push(territory);
    }
    // The territory that is attacked, by its position, and the battles that can still be lost.
    #{ territories: territories, target: (), chances: settings.chances }
}

fn conquest_is_won(conquest) {
    conquest.territories.all(|territory| territory.is_taken)
}

fn conquest_is_over(conquest) {
    conquest.chances <= 0 || conquest_is_won(conquest)
}

// Position of the territory of a place of the map, or nothing.
fn territory_at(conquest, place) {
    for (territory, position) in conquest.territories {
        if territory.place == place {
            return position;
        }
    }
}

// The places next to those of the player, from which the player attacks.
fn places_near(screen, run) {
    let ways = screen.definitions("tables").map_ways.rows;
    let own = [mode_rules(screen, run.mode).conquest.home];
    for territory in run.conquest.territories {
        if territory.is_taken {
            own.push(territory.place);
        }
    }
    let near = [];
    for (row, place) in ways {
        for next in row.ways {
            if own.contains(place) {
                near.push(next);
            }
            if own.contains(next) {
                near.push(place);
            }
        }
    }
    near
}

// Positions of the territories that can be attacked.
fn territories_open(screen, run) {
    let near = places_near(screen, run);
    let open = [];
    for (territory, position) in run.conquest.territories {
        if !territory.is_taken && near.contains(territory.place) {
            open.push(position);
        }
    }
    open
}

// The level of those who hold the territories, which grows with those the player has.
fn holders_level(screen, run) {
    mode_ramp(mode_rules(screen, run.mode).conquest.level, run.round)
}

fn raised_squad(squad, levels) {
    squad.map(|unit| unit + #{ level: unit.level + levels })
}

// The levels that the territories of the player add to its borgs.
fn levels_given(screen, run) {
    let gifts = mode_rules(screen, run.mode).conquest.gifts;
    let levels = 0;
    for territory in run.conquest.territories {
        if territory.is_taken {
            levels += gifts[territory.gift].get("levels") ?? 0;
        }
    }
    levels
}

// The one who fights beside the player, which is the strongest of those whose territory gives it, or nothing.
fn conquest_ally(screen, run) {
    let ally = ();
    for territory in run.conquest.territories {
        let is_ally = territory.is_taken && territory.gift == "ally";
        if is_ally && (ally == () || squad_energy(screen, territory.squad) > squad_energy(screen, ally.squad)) {
            ally = territory;
        }
    }
    ally
}

// The battle for the territory that is attacked.
fn siege_plan(screen, run) {
    let settings = mode_rules(screen, run.mode).conquest;
    let conquest = run.conquest;
    let territory = conquest.territories[conquest.target];
    let starts = new_battle_starts(screen, run.stage);
    let levels = levels_given(screen, run);
    let own = player_commanders(run, starts).map(|one| one + #{ squad: raised_squad(one.squad, levels) });
    let level = holders_level(screen, run);
    let skill = mode_ramp(settings.skill, run.round);
    let ally = conquest_ally(screen, run);
    if ally != () {
        own.push(#{
            commander: ally.commander,
            skill: skill,
            squad: raised_squad(ally.squad, level),
            start: starts.next_start(0),
        });
    }
    let holder = #{ skill: skill, squad: raised_squad(territory.squad, level), start: starts.next_start(1) };
    if territory.commander != () {
        holder.commander = territory.commander;
    }
    let teams = [#{ commanders: own, has_energy: true }, #{ commanders: [holder], has_energy: true }];
    battle_of_mode(screen, run, teams, #{ time_out: "lose", time: mode_common(screen).battle.ticks })
}

// The player has the territory it has attacked, with what it gives. `this` is the run.
fn territory_is_taken(screen) {
    let rules = mode_rules(screen, this.mode);
    let target = this.conquest.target;
    this.conquest.territories[target].is_taken = true;
    this.round += 1;
    let territory = this.conquest.territories[target];
    let gift = rules.conquest.gifts[territory.gift];
    if territory.is_spent {
        return;
    }
    this.conquest.territories[target].is_spent = !("lasts" in gift);
    this.conquest.chances += gift.get("chances") ?? 0;
    if "kinds" in gift && !conquest_is_won(this.conquest) {
        let round = this.round;
        this.offers = this.players.map(|player| mode_offers(screen, gift, round, player));
    }
}

// The player has a chance less, and those it attacked take one of its territories back. `this` is the run.
fn territory_is_missed(screen) {
    this.conquest.chances -= 1;
    let own = [];
    for (territory, position) in this.conquest.territories {
        if territory.is_taken {
            own.push(position);
        }
    }
    if this.conquest.chances > 0 && !own.is_empty() {
        this.conquest.territories[own[screen.random(own.len())]].is_taken = false;
        this.round -= 1;
    }
}

// Takes the place of what the battles of the other modes lead to. `this` is the screen.
fn battle_ends(screen, is_won) {
    let run = this.run;
    if is_won {
        run.territory_is_taken(screen);
    } else {
        run.territory_is_missed(screen);
    }
    mode_run_kept(screen, run);
    let next = run_goes_on(screen, run);
    screen.open(next.screen, next.arguments);
}
