// What the editor plays to try something of the content.

// The force of the player, or a usual one until the player has any.
fn trial_squad(screen) {
    let kept = screen.saved("campaign");
    if kept != () {
        kept.stock_complete(screen);
        let units = kept.stock_units(kept.force);
        if !units.is_empty() {
            let colours = screen.definitions("tables").stock.colours;
            return units.map(|unit| #{ borg: unit.borg, colour: trial_colour(colours, unit.colour), level: unit.level });
        }
    }
    screen.definitions("tables").trial_rules.squad
}

// The name of a colour that may be a number.
fn trial_colour(names, colour) {
    if type_of(colour) == "string" { colour } else { names[colour] }
}

// The last force of a commander, which is its strongest one.
fn trial_force(screen, commander) {
    let squads = screen.definitions("commanders")[commander].squads;
    if squads.is_empty() { screen.definitions("tables").trial_rules.squad } else {
        squads[squads.len() - 1].map(|borg| #{ borg: borg })
    }
}

// A battle against a commander or against nobody, each force coming back as long as the player wants.
fn trial_plan(screen, squad, stage, commander) {
    let rules = screen.definitions("tables").trial_rules;
    let teams = [#{ commanders: [#{ is_player: true, repeats: true, squad: squad }] }];
    if commander != () {
        teams.push(#{ commanders: [#{ commander: commander, skill: rules.skill, repeats: true, squad: trial_force(screen, commander) }] });
    }
    #{ stage: stage, teams: teams }
}
