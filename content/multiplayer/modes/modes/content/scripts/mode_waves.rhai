// The battle whose enemies never stop coming, wave after wave.

// The players against waves that are written in advance, the last ones coming again without end, and the size of each.
fn invasion_plan(screen, run) {
    let rules = mode_rules(screen, run.mode).waves;
    let starts = new_battle_starts(screen, run.stage);
    let players = player_commanders(run, starts);
    let kinds = wave_kinds(screen, rules);
    let steps = [];
    let sizes = [];
    let first_again = 0;
    for wave in 0..rules.count {
        if wave == rules.count - rules.again {
            first_again = steps.len();
        }
        let units = wave_units(screen, rules, kinds, wave);
        sizes.push(units.len());
        for (unit, position) in units {
            let is_first = position == 0;
            let room = if is_first && wave > 0 { rules.left } else { rules.crowd };
            steps.push(wave_step(if is_first { rules.between } else { rules.apart }, room, unit));
        }
    }
    steps.push(wave_step(0, rules.crowd, #{ act: "repeat", steps: steps.len() - first_again }));
    let teams = [#{ commanders: players, has_energy: true }, #{ commanders: [], waves: [steps], has_energy: false }];
    #{ plan: battle_of_mode(screen, run, teams, #{}), sizes: sizes }
}

// Something that happens after some ticks, once few enough units are left.
fn wave_step(delay, most_units, step) {
    step + #{ delay: delay, most_units: most_units, most_special: most_units }
}

// The few borgs an invasion is made of, from the cheapest to the dearest, and its bosses.
fn wave_kinds(screen, rules) {
    let pool = mode_pool(screen);
    let costs = #{};
    for entry in pool {
        costs[entry.borg] = entry.cost;
    }
    let soldiers = drawn_borgs(screen, rules.costs, rules.kinds).map(|borg| #{ borg: borg, cost: costs[borg] });
    soldiers.sort(|one, other| one.cost - other.cost);
    #{ soldiers: soldiers, bosses: drawn_borgs(screen, rules.boss.costs, rules.boss.kinds) }
}

// The units of a wave, each of which costs less than what the wave allows.
fn wave_units(screen, rules, kinds, wave) {
    let level = mode_ramp(rules.level, wave);
    let skill = mode_ramp(rules.skill, wave);
    let limit = mode_ramp(rules.dearest, wave);
    let known = kinds.soldiers.filter(|kind| kind.cost <= limit);
    if known.len() < rules.least_kinds {
        known = kinds.soldiers.extract(0, rules.least_kinds);
    }
    let units = [];
    if is_boss_round(rules, wave) {
        let boss = kinds.bosses[screen.random(kinds.bosses.len())];
        units.push(wave_unit(boss, level + rules.boss.level, skill));
    }
    for unit in units.len()..mode_ramp(rules.size, wave) {
        units.push(wave_unit(known[screen.random(known.len())].borg, level, skill));
    }
    units
}

fn wave_unit(borg, level, skill) {
    #{
        act: "send",
        borg: borg,
        level: level,
        skill: skill,
        manner: 0,
        is_special: false,
        is_marked: false,
        start: #{ keeps_to_stage: true },
    }
}

// How many waves are over once some units are defeated, the last waves coming again and again.
fn waves_over(sizes, again, defeated) {
    let over = 0;
    let left = defeated;
    loop {
        let wave = if over < sizes.len() {
            over
        } else {
            sizes.len() - again + (over - sizes.len()) % again
        };
        if left < sizes[wave] {
            return over;
        }
        left -= sizes[wave];
        over += 1;
    }
}
