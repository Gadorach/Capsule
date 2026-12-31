// What the players of a party tell each other: their card, the side they want, the rules they would play with and what they
// write. What comes from another computer is only used once it has been read here, whatever it is.

// The names of the parts of a list of pictures, one of which is told by its identifier.
fn known_id(list, id) {
    let place = list.index_of(|one| one.id == id);
    list[max(place, 0)].id
}

fn as_map(value) {
    if type_of(value) == "map" { value } else { #{} }
}

fn known_or(list, value, usual) {
    if value in list { value } else { usual }
}

// Reads a note, with what a player has who tells nothing.
fn read_note(screen, note) {
    let tables = screen.definitions("tables");
    let online = tables.online;
    let look = tables.online_look;
    let given = as_map(note);
    let card = as_map(given.get("card"));
    let rules = as_map(given.get("rules"));
    let usual = online.rules.first;
    let energies = rules.get("energies");
    if type_of(energies) != "array" || energies.len() != usual.energies.len() {
        energies = usual.energies;
    }
    for side in 0..energies.len() {
        energies[side] = known_or(online.rules.energies, energies[side], usual.energies[side]);
    }
    let stage = rules.get("stage");
    #{
        card: #{ back: known_id(look.backs, card.get("back")), figure: known_id(look.figures, card.get("figure")) },
        side: known_or([0, 1], given.get("side"), ()),
        rules: #{
            game: known_or(online.games.keys(), rules.get("game"), usual.game),
            energies: energies,
            time: known_or(online.rules.times, rules.get("time"), usual.time),
            fills: if type_of(rules.get("fills")) == "bool" { rules.fills } else { usual.fills },
            // The level of every borg, or nothing when each one has its own.
            level: known_or(online.rules.levels, rules.get("level"), ()),
            // The number of the stage, or nothing for any of them.
            stage: if type_of(stage) == "i64" && stage >= 0 { stage },
            rounds: known_or(online.rules.rounds, rules.get("rounds"), usual.rounds),
        },
        said: read_talk(online.talk, given.get("said")),
    }
}

fn read_talk(talk, said) {
    let lines = [];
    if type_of(said) != "array" {
        return lines;
    }
    for line in said {
        let one = as_map(line);
        if type_of(one.get("at")) == "i64" && type_of(one.get("text")) == "string" && lines.len() < talk.kept {
            lines.push(#{ at: one.at, text: one.text.sub_string(0, talk.letters) });
        }
    }
    lines
}

// What the player tells, from what they have kept.
// In the next functions, `this` is the screen.
fn note_starts(screen) {
    this.note = read_note(screen, screen.saved(this.online.memory));
    this.note.side = ();
    this.note.said = [];
    // What the player writes, and what has happened in the room, between what was written.
    this.talk = "";
    this.events = [];
    screen.tell_party(this.note);
}

// Tells the others what has changed, and keeps what stays from a day to the next one.
fn note_changes(screen) {
    screen.tell_party(this.note);
    screen.keep(this.online.memory, #{ card: this.note.card, rules: this.note.rules });
    screen.save();
}

// Every member of the party, with their note.
fn party_members(screen, network) {
    let members = [];
    for (member, index) in network.party {
        let note = if index == network.own { this.note } else { read_note(screen, member.get("note")) };
        members.push(#{ name: member.name, state: member.state, trip: member.get("trip"), note: note, is_own: index == network.own });
    }
    members
}

// The last moment something was written, each line coming after all those its writer had read.
fn last_said(members) {
    let last = 0;
    for member in members {
        for line in member.note.said {
            last = max(last, line.at);
        }
    }
    last
}

// Everything that was written in the room and what has happened there, in order.
fn talk_lines(members) {
    let lines = this.events;
    for (member, index) in members {
        for line in member.note.said {
            lines.push(#{ at: line.at, from: index, name: member.name, text: line.text });
        }
    }
    lines.sort(|one, other| if one.at != other.at { one.at - other.at } else { one.from - other.from });
    let most = this.online.talk.most;
    if lines.len() > most { lines.extract(lines.len() - most) } else { lines }
}

// Sends what the player has written.
fn talk_sends(screen, network) {
    let written = this.talk;
    written.trim();
    this.talk = "";
    if written == "" {
        return false;
    }
    let members = this.party_members(screen, network);
    this.note.said.push(#{ at: last_said(members) + 1, text: written });
    if this.note.said.len() > this.online.talk.kept {
        this.note.said.remove(0);
    }
    screen.tell_party(this.note);
    true
}

// Follows who comes and who goes. What was written is forgotten with the room.
fn talk_follows(screen, network) {
    let names = network.party.map(|member| member.name);
    let before = if this.known == () { [] } else { this.known.party.map(|member| member.name) };
    if names == before {
        return;
    }
    if names.len() < 2 || (!before.is_empty() && names[0] != before[0]) {
        this.events = [];
        this.note.said = [];
        this.note.side = ();
        screen.tell_party(this.note);
        return;
    }
    let at = last_said(this.party_members(screen, network));
    for name in names {
        if !(name in before) && name != network.name {
            this.talk_event(at, filled(screen.translate(this.online.news.arrives), name));
        }
    }
    for name in before {
        if !(name in names) {
            this.talk_event(at, filled(screen.translate(this.online.news.goes), name));
        }
    }
}

fn talk_event(at, text) {
    this.events.push(#{ at: at, from: this.online.talk.events, name: "", text: text });
}
