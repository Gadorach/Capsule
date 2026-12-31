// The pages of the online menu, from what is known of the player online.
// In these functions, `this` is the screen: `this.page` is the page, `this.friend` the name of the friend it is about,
// `this.member` the one of the member of the party, and `this.form` what the player writes.

// What is known of the player online.
fn known_network(screen) {
    screen.network
}

// The pages that are next to each other, whose names are over all of them, or none where the player is not among them.
fn page_tabs(network) {
    if network == () || network.step != "online" || page_tab(this.page) == () {
        return [];
    }
    let tabs = ["lobby"];
    if network.server != () {
        tabs.push("parties");
    }
    tabs.push("friends");
    if network.server != () {
        tabs.push("arena");
    }
    tabs.push("profile");
    tabs
}

// Which of them a page belongs to, or nothing.
fn page_tab(page) {
    switch page {
        "lobby" | "rules" | "member" => "lobby",
        "friends" | "friend" | "form" => "friends",
        "arena" | "ranking" | "tournaments" | "tournament" => "arena",
        "parties" | "profile" => page,
        _ => (),
    }
}

// What the board makes the page of.
fn page_kind() {
    switch this.page {
        "lobby" | "form" => this.page,
        "rules" | "profile" => "choices",
        "friend" | "member" => "person",
        "seeking" | "meeting" | "verdict" => "facing",
        "friends" | "parties" | "ranking" | "tournaments" | "tournament" => "list",
        _ => "menu",
    }
}

// A line that does what its name says.
fn page_line(screen, id) {
    #{ id: id, words: screen.translate(this.online.words[id]), note: "", tone: "usual", is_open: true, is_written: false }
}

fn page_choices(screen, names, are_open) {
    let lines = [];
    for id in names {
        let line = this.page_line(screen, id);
        line.is_open = are_open;
        lines.push(line);
    }
    lines
}

fn page_lines(screen, network) {
    switch this.page {
        "closed" => this.page_choices(screen, ["sign_in", "sign_up"], false),
        "door" => this.page_choices(screen, ["sign_in", "sign_up"], true),
        "away" => this.page_choices(screen, ["retry", "sign_out"], true),
        "form" => this.form_lines(screen),
        "lobby" => this.lobby_page(screen, network),
        "rules" => this.rules_lines(screen, network),
        "profile" => {
            this.board.facts.who = new_card(network.name, "", this.note.card, "sun");
            this.profile_lines(screen)
        }
        "parties" => this.party_lines(screen, network),
        "member" => this.member_lines(screen, network),
        "friends" => this.friend_list(screen, network),
        "friend" => {
            this.board.facts.who = this.friend_card(screen, network, this.known_friend(network));
            this.page_choices(screen, this.friend_choices(network), true)
        }
        _ => if this.is_in_arena(network) { this.arena_lines(screen, network) } else { [] },
    }
}

// Whether the page is one of those of what the server keeps.
fn is_in_arena(network) {
    this.page in ["arena", "seeking", "meeting", "verdict", "ranking", "tournaments", "tournament"] && network != () && network.server != ()
}

fn form_lines(screen) {
    let form = this.online.forms[this.form.kind];
    let lines = [];
    for id in form.fields {
        let line = this.page_line(screen, id);
        line.is_written = true;
        line.note = this.form.written[id];
        let field = this.online.fields[id];
        if "hidden" in field {
            line.note = "";
            line.note.pad(this.form.written[id].len(), field.hidden);
        }
        lines.push(line);
    }
    lines.push(this.page_line(screen, form.sends));
    lines
}

// The parties that anybody can join.
fn party_lines(screen, network) {
    let words = this.board.words;
    let stories = this.online.stories;
    this.board.facts.empty = screen.translate(if network.parties == () { stories.loading } else { stories.no_party });
    let lines = [];
    for party in network.parties ?? [] {
        let note = read_note(screen, party.note);
        let game = this.party_game(note.rules);
        let is_full = party.players >= game.most;
        let facts = [
            #{ words: screen.translate(game.name), colour: "light" },
            #{ words: `${party.players}/${game.most}`, colour: if is_full { "dim" } else { "sun" } },
        ];
        if party.difference != () {
            let told = this.online.troubles[party.difference.reason];
            facts[1] = #{ words: screen.translate(told), colour: "dim" };
        }
        let state = if party.is_open { words.in_game } else { "" };
        lines.push(#{
            id: `party ${party.id}`,
            words: party.name,
            note: "",
            tone: "usual",
            is_open: true,
            is_written: false,
            who: new_card(party.name, state, note.card, "edge"),
            facts: facts,
        });
    }
    lines
}

// The member of the party the page is about, or nothing once they have left it.
fn known_member(network) {
    let name = this.member;
    let index = network.party.index_of(|member| member.name == name);
    if index >= 0 { network.party[index] }
}

// What the player can do with somebody of the party.
fn member_lines(screen, network) {
    let member = this.known_member(network);
    let name = this.member;
    if member == () {
        return [];
    }
    let index = network.party.index_of(|member| member.name == name);
    let known = this.party_members(screen, network)[index];
    this.board.facts.who = this.member_card(known, index, "sun");
    let choices = [];
    if !network.friends.some(|friend| friend.name == name) {
        choices.push("befriend");
    }
    if network.own == 0 {
        choices.push("expel");
    }
    this.page_choices(screen, choices, true)
}

// The card of a friend, whose pictures are only known in the same party.
fn friend_card(screen, network, friend) {
    if friend == () {
        return new_card(this.friend, "", (), "edge");
    }
    let name = friend.name;
    let index = network.party.index_of(|member| member.name == name);
    let card = if index >= 0 { read_note(screen, network.party[index].get("note")).card };
    let state = this.friend_state(screen, friend);
    let who = new_card(name, state.words, card, if state.tone == "calls" { "sun" } else { "edge" });
    who.colour = "light";
    who
}

fn friend_list(screen, network) {
    let lines = [this.page_line(screen, "add")];
    for friend in network.friends {
        let state = this.friend_state(screen, friend);
        lines.push(#{
            id: "friend " + friend.name,
            words: friend.name,
            note: state.words,
            tone: state.tone,
            is_open: true,
            is_written: false,
        });
    }
    lines
}

// Whether a friend waits for an answer.
fn friend_calls(friend) {
    friend.has_invited || friend.tie == "asks"
}

// The line of the friend the player most likely looks for: one who waits for an answer, or else the first one.
fn first_friend(network) {
    let friends = network.friends;
    if friends.is_empty() {
        return ();
    }
    let calling = friends.filter(|friend| friend_calls(friend));
    "friend " + if calling.is_empty() { friends[0].name } else { calling[0].name }
}

// What a friend does, those who wait for an answer standing out.
fn friend_state(screen, friend) {
    let states = this.online.states;
    if friend.tie == "asks" {
        #{ words: screen.translate(states.asks), tone: "calls" }
    } else if friend.has_invited {
        #{ words: screen.translate(states.invites), tone: "calls" }
    } else if friend.tie == "asked" {
        #{ words: screen.translate(states.asked), tone: "closed" }
    } else if !friend.is_online {
        #{ words: screen.translate(states.offline), tone: "closed" }
    } else if friend.is_together {
        #{ words: screen.translate(states.together), tone: "usual" }
    } else {
        #{ words: friend.activity, tone: "usual" }
    }
}

// The friend the page is about, or nothing once they are no longer in the list.
fn known_friend(network) {
    let name = this.friend;
    let index = network.friends.index_of(|friend| friend.name == name);
    if index >= 0 { network.friends[index] }
}

// What the player can do with the friend.
fn friend_choices(network) {
    let friend = this.known_friend(network);
    if friend == () {
        return [];
    }
    switch friend.tie {
        "asks" => ["accept", "refuse"],
        "asked" => ["withdraw"],
        _ => {
            let choices = [];
            if friend.is_online && !friend.is_together {
                choices = if friend.has_invited { ["join", "decline"] } else { ["invite", "join"] };
            }
            choices.push("remove");
            choices
        }
    }
}

// What is over the lines of the page.
fn page_heading(screen, network) {
    let words = this.online.words;
    let stories = this.online.stories;
    if this.is_in_arena(network) {
        return this.arena_title(screen, network.server);
    }
    switch this.page {
        "form" => screen.translate(words[this.form.kind]),
        "waiting" | "closed" => screen.translate(stories[this.page]),
        "away" => screen.translate(stories.retry),
        _ => "",
    }
}

// What is told of the page or of its chosen line.
fn page_story(screen, network) {
    if this.is_in_arena(network) {
        return this.arena_story(screen, network.server, this.board.board_choice());
    }
    if this.page == "form" && this.form.kind == "sign_up" && network != () {
        return filled(screen.translate(this.online.stories.password), network.shortest_password.to_string());
    }
    ""
}

// What happens, which is why something is not done, what has just been done, or who is waited for.
fn page_news(screen, network) {
    let news = this.online.news;
    if network == () {
        return "";
    }
    if network.trouble != () {
        return screen.translate(this.online.troubles[network.trouble.reason]);
    }
    if this.done != () {
        // What cannot be sent is told as what is refused.
        let told = news.get(this.done.news) ?? this.online.troubles[this.done.news];
        return filled(screen.translate(told), this.done.name);
    }
    if this.is_in_arena(network) {
        return this.arena_news(screen, network);
    }
    if this.page != "lobby" {
        return "";
    }
    let calling = network.friends.filter(|friend| friend_calls(friend));
    if !calling.is_empty() {
        let name = if calling[0].has_invited { "invites" } else { "asks" };
        return filled(screen.translate(news[name]), calling[0].name);
    }
    let away = network.party.filter(|member| member.state == "away");
    let playing = network.party.filter(|member| member.state == "playing");
    let game = this.party_game(this.party_members(screen, network)[0].note.rules);
    let told = if network.party.len() > game.most {
        #{ news: "crowd", name: "" }
    } else if network.party.len() < 2 {
        #{ news: "alone", name: "" }
    } else if !playing.is_empty() {
        #{ news: if network.is_open { "plays" } else { "plays_alone" }, name: playing[0].name }
    } else if !away.is_empty() {
        #{ news: "awaited", name: away[0].name }
    } else if network.own == 0 {
        #{ news: "ready", name: "" }
    } else {
        #{ news: "guest", name: network.party[0].name }
    };
    filled(screen.translate(news[told.news]), told.name)
}
