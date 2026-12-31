// How a commander is shown before a battle.

// The picture of a commander, or nothing when it has none. One that a mod brings tells its own with its `versus`.
fn commander_picture(screen, pictures, commander, place, side) {
    if commander == () {
        return;
    }
    let there = [place[0] + pictures.place[0] * side, place[1] + pictures.place[1]];
    let known = screen.definitions("commanders")[commander];
    if "versus" in known {
        return #{ piece: pictures.piece, own: known.versus, place: there };
    }
    let number = shown_as(screen, commander);
    if number != () && number >= 1 && number <= pictures.last {
        #{ piece: pictures.piece, look: number, place: there }
    }
}
