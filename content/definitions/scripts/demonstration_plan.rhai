// The battle the machines fight while nobody plays.

fn demonstration_plan(screen) {
    let tables = screen.definitions("tables");
    let rules = tables.demonstration_rules;
    let stages = tables.demonstration_stages.rows;
    let number = stages[screen.random(stages.len())].stage;
    let stage = stage_at(screen, number, screen.random(rules.times));
    let lists = screen.definitions("stages")[stage].obstacles.len();
    // One time out of all, nothing on the stage can be broken.
    let list = screen.random(lists + 1);
    let plan = #{ stage: stage, teams: [#{ commanders: [] }, #{ commanders: [] }] };
    if list > 0 {
        plan.obstacles = list - 1;
    }
    let draw = new_demonstration_draw(screen, tables);
    let starts = new_battle_starts(screen, number);
    for fighter in 0..rules.fighters {
        let side = fighter % 2;
        plan.teams[side].commanders.push(#{
            skill: rules.skill,
            repeats: true,
            squad: draw.draw_squad(screen, rules.borgs),
            start: starts.next_start(side),
        });
    }
    plan
}

// What luck draws the borgs from: every family has the same chances, whatever the number of its borgs.
fn new_demonstration_draw(screen, tables) {
    #{
        families: tables.borg_family_sizes.rows.map(|row| row.count),
        borgs: screen.definitions("borgs"),
        never: listed_borgs(tables.demonstration_absent.rows),
        // Only one of these comes in the whole battle.
        once: listed_borgs(tables.demonstration_rare.rows),
        has_rare: false,
        without: tables.demonstration_rules.absent_family,
    }
}

fn listed_borgs(rows) {
    rows.map(|row| borg_numbered(row.borg))
}

fn borg_numbered(number) {
    let digits = number.to_hex();
    while digits.len() < 4 {
        digits = `0${digits}`;
    }
    `pl${digits}`
}

fn draw_squad(screen, count) {
    let squad = [];
    while squad.len() < count {
        let family = screen.random(this.families.len());
        let borg = borg_numbered(family * 256 + screen.random(this.families[family]));
        let is_rare = borg in this.once;
        let is_absent = family == this.without || !(borg in this.borgs) || "form_of" in this.borgs[borg] || borg in this.never;
        if is_absent || is_rare && this.has_rare {
            continue;
        }
        this.has_rare = this.has_rare || is_rare;
        squad.push(#{ borg: borg, colour: "normal", level: 0 });
    }
    squad
}
