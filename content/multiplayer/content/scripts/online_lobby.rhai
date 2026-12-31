// The room of the party: who is on which side, what is played and with which rules.
// In the functions that use it, `this` is the screen.

// Which of the members are on each side of a game: first those who have chosen one, then the others where there are fewer.
fn party_sides(members, game) {
    let sides = [];
    for side in 0..game.sides {
        sides.push([]);
    }
    let others = [];
    for (member, index) in members {
        let side = member.note.side;
        if side != () && side < game.sides && sides[side].len() < game.seats {
            sides[side].push(index);
        } else {
            others.push(index);
        }
    }
    for index in others {
        let fewest = 0;
        for side in 1..game.sides {
            if sides[side].len() < sides[fewest].len() {
                fewest = side;
            }
        }
        if sides[fewest].len() < game.seats {
            sides[fewest].push(index);
        }
    }
    sides
}

// Every game, in order.
fn known_games() {
    let games = [];
    let all = this.online.games;
    for id in all.keys() {
        games.push(all[id] + #{ id: id });
    }
    games.sort(|one, other| one.order - other.order);
    games
}

// What the first of the party has chosen, or the first game when this one is not there.
fn party_game(rules) {
    let id = rules.game;
    let place = this.games.index_of(|game| game.id == id);
    this.games[max(place, 0)]
}

// The stages the player knows, by their numbers.
fn known_stages(screen) {
    let stages = versus_stages([brought_file(screen, brought_campaign(screen, 0))], screen.definitions("tables").versus_stages.rows);
    stages.pop();
    stages
}

// The lines of the room, with what the board shows besides them.
fn lobby_page(screen, network) {
    let words = this.board.words;
    let members = this.party_members(screen, network);
    let rules = members[0].note.rules;
    let game = this.party_game(rules);
    let sides = party_sides(members, game);
    let lines = [];
    let shown = [];
    let own_side = 0;
    let tints = this.look.sides[game.sides - 1];
    for (indices, side) in sides {
        let cards = [];
        for index in indices {
            if index == network.own {
                own_side = side;
            }
            let member = members[index];
            cards.push(#{ line: lines.len(), who: this.member_card(member, index, tints[side].tint) });
            lines.push(#{ id: "member " + member.name, words: member.name, group: "cards", is_open: true });
        }
        while cards.len() < game.seats {
            let is_computer = game.has_rules && rules.fills;
            let free = new_card(if is_computer { words.computer } else { words.free }, "", (), "faint");
            cards.push(#{ line: lines.len(), who: free });
            lines.push(#{ id: `free ${side} ${cards.len()}`, words: "", group: "cards", is_open: true });
        }
        shown.push(#{
            words: words[tints[side].words],
            tint: tints[side].tint,
            energy: if game.has_rules { rules.energies[side].to_string() } else { "" },
            cards: cards,
        });
    }
    let is_first = network.own == 0;
    if network.is_open {
        // The game of the party goes on without the player.
        lines.push(this.page_line(screen, "come_in"));
    } else if is_first {
        let play = this.page_line(screen, "play");
        // The player is on it before anybody has come.
        play.waits = !network.is_ready || members.len() > game.most;
        lines.push(play);
    }
    if is_first {
        lines.push(this.page_line(screen, "rules"));
    }
    if game.sides > 1 {
        lines.push(choice_line("side", words.side, [words.green, words.red], own_side));
    }
    let talk = this.page_line(screen, "talk");
    talk.is_written = true;
    talk.note = this.talk;
    lines.push(talk);
    if members.len() > 1 {
        lines.push(this.page_line(screen, "leave"));
    }
    this.board.facts = #{
        sides: shown,
        rules: this.rules_told(screen, network, game, rules),
        stage: if game.has_rules { #{ number: rules.stage } },
        said: this.talk_lines(members),
    };
    lines
}

// The card of a member of the party, `index` being their place in it.
fn member_card(member, index, edge) {
    let words = this.board.words;
    let line = if member.state == "away" {
        words.away
    } else if member.state == "playing" {
        words.in_game
    } else if member.is_own {
        words.you
    } else if index == 0 {
        words.host
    } else if member.trip != () {
        filled(words.delay, member.trip.to_string())
    } else {
        ""
    };
    new_card(member.name, line, member.note.card, edge)
}

fn choice_line(id, name, choices, at) {
    #{ id: id, kind: "choice", name: name, note: "", choices: choices, at: max(at, 0), is_open: true }
}

fn told_time(words, seconds) {
    if seconds == 0 { words.no_limit } else { filled(words.minutes, (seconds / 60).to_string()) }
}

fn told_level(words, level) {
    if level == () { words.own_levels } else { filled(words.same_levels, level.to_string()) }
}

// What is played, for everybody to read.
fn rules_told(screen, network, game, rules) {
    let words = this.board.words;
    let told = [#{ words: words.game, value: screen.translate(game.name) }];
    if game.has_rules {
        told.push(#{ words: words.time, value: told_time(words, rules.time) });
        told.push(#{ words: words.fills, value: if rules.fills { words.yes } else { words.no } });
        told.push(#{ words: words.level, value: told_level(words, rules.level) });
        told.push(#{ words: words.rounds, value: rules.rounds.to_string() });
    }
    if network.server != () {
        told.push(#{ words: words.audience, value: if network.is_public { words.everybody } else { words.only_friends } });
    }
    told
}

// The lines where the first of the party changes the rules.
fn rules_lines(screen, network) {
    let words = this.board.words;
    let known = this.online.rules;
    let rules = this.note.rules;
    let game = this.party_game(rules);
    let id = game.id;
    let lines = [choice_line("game", words.game, this.games.map(|one| screen.translate(one.name)), this.games.index_of(|one| one.id == id))];
    if game.has_rules {
        let energies = known.energies.map(|energy| energy.to_string());
        lines.push(choice_line("energy 0", words.green_energy, energies, known.energies.index_of(rules.energies[0])));
        lines.push(choice_line("energy 1", words.red_energy, energies, known.energies.index_of(rules.energies[1])));
        lines.push(choice_line("time", words.time, known.times.map(|seconds| told_time(words, seconds)), known.times.index_of(rules.time)));
        lines.push(choice_line("fills", words.fills, [words.yes, words.no], if rules.fills { 0 } else { 1 }));
        let levels = [words.own_levels] + known.levels.map(|level| told_level(words, level));
        lines.push(choice_line("level", words.level, levels, if rules.level == () { 0 } else { known.levels.index_of(rules.level) + 1 }));
        let names = [words.any_stage];
        let place = 0;
        for (stage, index) in this.stages {
            names.push(stage_title(this.look.lobby.stage_picture, stage));
            if stage == rules.stage {
                place = index + 1;
            }
        }
        lines.push(choice_line("stage", words.stage, names, place));
        lines.push(choice_line("rounds", words.rounds, known.rounds.map(|count| count.to_string()), known.rounds.index_of(rules.rounds)));
    }
    // Only the server lets everybody in.
    if network.server != () {
        lines.push(choice_line("audience", words.audience, [words.only_friends, words.everybody], if network.is_public { 1 } else { 0 }));
    }
    lines
}

// Follows a line whose choice has changed.
fn choice_changes(screen, id, at) {
    let known = this.online.rules;
    let look = this.look;
    switch id {
        "side" => this.note.side = at,
        "game" => this.note.rules.game = this.games[at].id,
        "energy 0" => this.note.rules.energies[0] = known.energies[at],
        "energy 1" => this.note.rules.energies[1] = known.energies[at],
        "time" => this.note.rules.time = known.times[at],
        "fills" => this.note.rules.fills = at == 0,
        "level" => this.note.rules.level = if at > 0 { known.levels[at - 1] },
        "stage" => this.note.rules.stage = if at > 0 { this.stages[at - 1] },
        "rounds" => this.note.rules.rounds = known.rounds[at],
        "back" => this.note.card.back = look.backs[at].id,
        "figure" => this.note.card.figure = look.figures[at].id,
        "audience" => {
            screen.show_party(at == 1);
            return;
        }
    }
    this.note_changes(screen);
}

// The lines where the player changes their card.
fn profile_lines(screen) {
    let words = this.board.words;
    let look = this.look;
    let card = this.note.card;
    let back = card.back;
    let figure = card.figure;
    let commanders = screen.definitions("commanders");
    let names = look.figures.map(|one| {
        let name = screen.translate(commanders[battle_commander(one.number)].name);
        // The hero of the disc is called as the player.
        if name == "" { words.hero } else { name.to_upper() }
    });
    [
        choice_line("back", words.back_picture, look.backs.map(|one| screen.translate(one.name)), look.backs.index_of(|one| one.id == back)),
        choice_line("figure", words.figure, names, look.figures.index_of(|one| one.id == figure)),
        #{ id: "sign_out", kind: "button", name: words.sign_out, words: words.sign_out, is_open: true },
    ]
}
