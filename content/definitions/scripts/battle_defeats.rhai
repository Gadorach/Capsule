// Who defeats whom in a battle.

// The borgs of the other teams that a unit has defeated in this tick, whatever they had turned into.
fn defeated_by(screen, number) {
    let defeated = [];
    for event in screen.battle.events {
        if event.kind != "defeated" || event.by != number {
            continue;
        }
        if screen.battle.units[event.unit].team != screen.battle.units[number].team {
            defeated.push(screen.battle.units[event.unit].first_borg);
        }
    }
    defeated
}
