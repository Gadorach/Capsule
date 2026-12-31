// The identifiers of what a battle is made of, from their numbers.

// The stage that has a number, at a time of the day when it has several.
fn stage_at(screen, number, time) {
    let stages = screen.definitions("stages");
    let found = ();
    for id in stages.ids {
        let stage = stages[id];
        if !("number" in stage) || stage.number != number {
            continue;
        }
        if "by_time" in stage {
            return stage.by_time[time];
        }
        if found == () {
            found = id;
        }
    }
    found
}

// The identifier of a commander, from its number. A commander of a mod is only known by its identifier.
fn battle_commander(number) {
    if type_of(number) == "string" {
        number
    } else if number < 10 { `commander_0${number}` } else { `commander_${number}` }
}

// What the missions and the saves call a commander: its number on the disc, or its identifier when it has none.
fn commander_name(screen, id) {
    let commander = screen.definitions("commanders")[id];
    if "number" in commander { commander.number } else { id }
}

// The number of the one whose pictures of the disc show a commander, or nothing for one that has its own or none.
fn shown_as(screen, id) {
    if !("face" in screen.definitions("commanders")[id]) {
        screen.look_alike(id)
    }
}

// Whether a commander is one of the disc, whose pictures and voices have numbers.
fn is_numbered(commander) {
    type_of(commander) != "string"
}
