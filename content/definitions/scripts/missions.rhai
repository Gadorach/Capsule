// The missions of the campaign.

// A mission, with the usual values where it tells nothing: a mod only writes what its missions are about.
fn mission_named(screen, id) {
    let mission = screen.definitions("missions")[id];
    if mission != () {
        mission.fill_with(screen.definitions("tables").usual_mission);
    }
    mission
}
