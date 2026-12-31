// The three lists of what a player owns, and what the player picks in them.
// In these functions but the last ones, `this` is the whole screen and `side` the position of a side.

// The positions of the things of a list, in its order.
fn entries_of(screen, side, list) {
    if this.entries[side][list] == () {
        this.entries[side][list] = this.stocks[side].stock_sorted(screen, screen.values.sides.lists[list]);
    }
    this.entries[side][list]
}

// What the player of a side offers, without the empty places.
fn picked(side) {
    this.sides[side].picks.filter(|pick| pick != ())
}

// How many things, borgs and parts the player of a side offers.
fn offer_counts(side) {
    let crystals = this.picked(side).filter(|pick| pick.kind == "crystals").len();
    let all = this.picked(side).len();
    #{ all: all, borgs: all - crystals, crystals: crystals }
}

// Offers the chosen thing, or keeps it when it was offered, and tells whether it is possible.
fn side_picks(screen, values, side) {
    let list = this.sides[side].list;
    let entries = this.entries_of(screen, side, list);
    if entries.is_empty() {
        return false;
    }
    let kind = values.sides.lists[list];
    let pick = #{ kind: kind, position: entries[this.sides[side].chosen[list]] };
    if this.stocks[side].stock_holds(screen, kind, pick.position) {
        return false;
    }
    let place = this.sides[side].picks.index_of(|kept| kept != () && kept.kind == pick.kind && kept.position == pick.position);
    if place >= 0 {
        this.sides[side].picks[place] = ();
        return true;
    }
    place = this.sides[side].picks.index_of(|kept| kept == ());
    if place < 0 {
        return false;
    }
    this.sides[side].picks[place] = pick;
    true
}

// What a row of a side shows: a thing of the list or of the offer, or nothing.
fn row_thing(screen, side, index) {
    let list = this.sides[side].list;
    let position = this.sides[side].first[list] + index;
    let pick = if this.sides[side].shows == "offer" {
        let picks = this.picked(side);
        if position < picks.len() { picks[position] }
    } else {
        let entries = this.entries_of(screen, side, list);
        if position < entries.len() { #{ kind: screen.values.sides.lists[list], position: entries[position] } }
    };
    if pick == () {
        return;
    }
    let thing = this.stocks[side][pick.kind][pick.position];
    thing.kind = pick.kind;
    thing.is_held = this.stocks[side].stock_holds(screen, pick.kind, pick.position);
    thing.is_picked = this.sides[side].shows == "list"
        && this.picked(side).some(|kept| kept.kind == pick.kind && kept.position == pick.position);
    thing
}

// The positions of the things of a kind that a player, who is `this`, owns.
// The borgs go by name, then the rarest colour and the highest level first. The parts go by number.
fn stock_sorted(screen, kind) {
    let sorting = screen.definitions("tables").sorting;
    let colours = stock_limits(screen).colours;
    let borgs = screen.definitions("borgs");
    let numbers = screen.definitions("tables").borg_list;
    let busy = this.stock_busy();
    let keys = [];
    for (thing, index) in this[kind] {
        let colour = colours.len() - colours.index_of(thing.colour);
        let fields = if kind == "crystals" {
            [numbers[thing.borg], colour, thing.part]
        } else {
            [colour, 100 - thing.level, if thing.number in busy { 1 } else { 0 }]
        };
        let key = if kind == "crystals" { "" } else { sortable_name(sorting, screen.translate(borgs[thing.borg].name), false) };
        for field in fields {
            key += sortable_number(sorting, field, false);
        }
        keys.push(key + sortable_number(sorting, index, false));
    }
    keys.sort();
    keys.map(|key| sorted_number(sorting, key))
}

// Numbers of the borgs that are in a force of a player, who is `this`.
fn stock_busy() {
    let busy = [];
    for force in this.forces {
        busy += force.units;
    }
    busy
}

// Whether a thing has to stay with its player, who is `this`: a borg that leads, or one that is in a force.
fn stock_holds(screen, kind, position) {
    if kind == "crystals" {
        return false;
    }
    let unit = this[kind][position];
    this.stock_stays(screen, unit.borg) || unit.number in this.stock_busy()
}
