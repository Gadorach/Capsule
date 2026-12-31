// The arguments have what is tried: a `borg`, a `commander` or a `stage`, which has nobody else when it `is_alone`.

fn start(screen) {
}

fn update(screen) {
    let asked = screen.arguments;
    let rules = screen.definitions("tables").trial_rules;
    let squad = if "borg" in asked { [#{ borg: asked.borg }] } else { trial_squad(screen) };
    let usual = if "is_alone" in asked { () } else { rules.commander };
    let commander = if "commander" in asked { asked.commander } else { usual };
    let stage = if "stage" in asked { asked.stage } else { rules.stage };
    let own = screen.definitions("stages")[stage];
    if "by_time" in own {
        stage = own.by_time[0];
    }
    screen.fight(trial_plan(screen, squad, stage, commander), screen.values.next, #{});
}
