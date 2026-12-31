// Where the borgs start in the battles outside of the campaign.
// In the functions that change it, `this` is what `new_battle_starts` makes.

// Each side of a stage has four places, and luck chooses which one is taken first.
fn new_battle_starts(screen, stage) {
    let rows = screen.definitions("tables").versus_starts.rows;
    let sides = [];
    for side in 0..2 {
        let places = rows.extract((stage * 2 + side) * 4, 4).map(|row| row.place);
        sides.push(#{ next: screen.random(places.len()), places: places });
    }
    #{ sides: sides }
}

// How the next borg of a side starts.
// The borgs that only come back at the places of the stage start at one of them too.
fn next_start(side) {
    let own = this.sides[side];
    let place = own.places[own.next % own.places.len()];
    this.sides[side].next += 1;
    #{ place: [place[0], 0.0, place[1]], keeps_to_stage: true }
}
