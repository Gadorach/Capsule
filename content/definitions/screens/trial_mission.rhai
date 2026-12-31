// The arguments have the `mission`.

fn start(screen) {
}

fn update(screen) {
    let id = screen.arguments.mission;
    let mission = mission_named(screen, id);
    let ally_squad = if "ally_squad" in mission {
        mission.ally_squad
    } else if mission.ally == 0 {
        []
    } else {
        trial_force(screen, battle_commander(mission.ally)).map(|unit| unit.borg)
    };
    screen.open(screen.values.next, #{
        mission: id,
        level: 0,
        time: 0,
        name: "",
        squad: trial_squad(screen),
        ally: mission.ally,
        ally_skill: mission.ally_skill,
        ally_squad: ally_squad,
        mode: "play",
    });
}
