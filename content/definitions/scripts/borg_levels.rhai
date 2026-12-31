// What a borg has at its level, also at one that no battle gives, where the disc has the values of other borgs.

// Hit points of a borg at the level and in the colour it has.
fn borg_health(screen, unit) {
    let levels = screen.definitions("borgs")[unit.borg].health[unit.colour];
    if unit.level in 0..levels.len() {
        return levels[unit.level];
    }
    let stray = borg_stray_levels(screen);
    if !(unit.borg in stray.borgs) {
        return if unit.level < 0 { levels[0] } else { levels[-1] };
    }
    stray.health[stray.borgs[unit.borg].record + stray.colours[unit.colour] + unit.level]
}

// Experience with which it reaches the next level, or nothing once it has the last one.
fn borg_next_experience(screen, unit) {
    let steps = screen.definitions("borgs")[unit.borg].experience;
    if unit.level >= 0 {
        return if unit.level < steps.len() { steps[unit.level] };
    }
    let stray = borg_stray_levels(screen);
    if unit.borg in stray.borgs { stray.experience[stray.borgs[unit.borg].experience + unit.level] } else { steps[0] }
}

fn borg_stray_levels(screen) {
    screen.definitions("stray_levels")[screen.definitions("tables").stock.stray_levels]
}
