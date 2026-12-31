// The player signs in, finds friends, and gathers a party that plays together.
// `this.page` is what the board shows: `closed` when nobody can meet, the `door` of a player without any account,
// `waiting` to be online, `away` once nobody answers, the `lobby` with the party, its `rules`, one `member` of it,
// the `parties` that anybody can join, the `friends`, one `friend`, the `profile` of the player,
// a `form` that the player writes, or nothing while everybody is `playing`.
// What the server keeps has its own pages: the `arena`, the `ranking`, the `tournaments` and one `tournament`,
// then `seeking` an opponent, `meeting` one, and the `verdict` of the battle.

fn start(screen) {
    keep_prizes(screen);
    this.online = screen.definitions("tables").online;
    this.look = screen.definitions("tables").online_look;
    screen.background(0.0, 0.0, 0.0);
    screen.watches_computer = true;
    screen.stay = screen.arguments;
    this.board = new_online_board(screen);
    this.sounds = #{ sounds: this.look.sounds };
    this.games = this.known_games();
    this.stages = known_stages(screen);
    // The kind of name that is written with the letters of the grid, by the field it is for.
    this.entries = #{};
    for id in this.online.fields.keys() {
        let kind = this.online.fields[id].kind;
        if !(kind in this.entries) {
            this.entries[kind] = new_name_entry(screen, kind);
        }
    }
    // The field that is written with the grid, or nothing.
    this.writing = ();
    this.form = ();
    // The line that the player has left for the cards of the players.
    this.duty = ();
    this.friend = "";
    this.tournament = "";
    // What the player has just done, which is told.
    this.done = ();
    this.next = ();
    // Ticks since the player has written a letter, and since the public parties were asked for.
    this.rest = 0;
    this.age = 0;
    this.step = ();
    this.known = ();
    this.page = "waiting";
    this.note_starts(screen);
    this.follows_step(screen, known_network(screen));
    screen.fade_in(this.look.arriving_colour, this.look.fade);
    screen.music(screen.values.music);
}

fn update(screen) {
    let network = known_network(screen);
    if this.next != () {
        if !screen.is_fading {
            screen.open(this.next.screen, this.next.arguments);
            return;
        }
    } else {
        this.follows_step(screen, network);
        if this.writing != () {
            this.follows_entry(screen);
        } else if this.page != "playing" && !screen.is_fading && this.board.board_is_ready() {
            this.chooses(screen, network);
        }
    }
    this.asks_parties(screen);
    screen.writes = this.next == () && this.writing == () && this.is_on_field();
    this.board.board_learn(screen);
    this.board.board_show(screen, this.next == () && this.writing == () && this.page != "playing");
    this.board.board_beats();
}

// Asks again now and then which parties anybody can join, as long as the player reads them.
fn asks_parties(screen) {
    if this.page != "parties" {
        this.age = 0;
        return;
    }
    if this.age % screen.values.asking == 0 {
        screen.ask_parties();
    }
    this.age += 1;
}

// Goes to the page of what the player is online, and writes it again when anything has changed.
fn follows_step(screen, network) {
    if this.page == "playing" {
        if network != () && network.is_starting {
            return;
        }
        // The game is over, or does not start.
        this.step = ();
        screen.fade_in([0.0, 0.0, 0.0], this.look.fade);
        screen.music(screen.values.music);
    }
    let step = if network == () { "no_relay" } else { network.step };
    if step != this.step {
        this.step = step;
        let page = switch step {
            "online" => called_page(network) ?? "lobby",
            "connecting" => "waiting",
            "resting" | "offline" => "away",
            // What the player has written is there again when it is refused.
            "signed_out" => if this.is_signing() { "form" } else { "door" },
            _ => "closed",
        };
        if step == "online" {
            this.form = ();
            screen.tell_party(this.note);
        }
        if network != () && network.trouble != () {
            screen.sound(this.look.sounds.refuse);
        }
        this.opens(screen, network, page);
    } else if this.known != network && network != () {
        let is_new = this.known == () || this.known.trouble != network.trouble;
        this.talk_follows(screen, network);
        if this.known != () && !same_people(this.known.party, network.party) {
            this.done = ();
        }
        if is_new && network.trouble != () {
            screen.sound(this.look.sounds.refuse);
        }
        if network.is_starting {
            this.starts(screen);
        } else if this.goes_where_called(screen, network) {
            // The page that the server calls is there.
        } else if this.page == "friend" && this.known_friend(network) == () {
            this.opens(screen, network, "friends");
        } else if this.page == "member" && this.known_member(network) == () || this.page == "rules" && network.own != 0 {
            this.opens(screen, network, "lobby");
        } else {
            // The game of the party is what the player most likely wants once they can come into it.
            let is_opening = network.is_open && (this.known == () || !this.known.is_open);
            let chosen = if is_opening && this.page == "lobby" { "come_in" } else { this.board.board_choice() };
            this.shows(screen, network, chosen);
        }
    }
    this.known = network;
}

fn same_people(party, other) {
    party.map(|member| member.name + member.state) == other.map(|member| member.name + member.state)
}

// Opens the page that the server calls, or leaves the one it no longer does, and tells whether there is another page.
fn goes_where_called(screen, network) {
    let called = called_page(network);
    let page = called ?? if is_called(this.page) { "arena" } else { this.page };
    let is_other = page != this.page;
    if is_other {
        this.opens(screen, network, page);
    }
    is_other
}

fn is_signing() {
    this.form != () && this.form.kind != "add"
}

fn opens(screen, network, page) {
    let before = this.page;
    let chosen = switch page {
        "friends" => if before == "friend" { "friend " + this.friend } else { first_friend(network) },
        "lobby" => if before in ["rules", "member"] { before },
        _ => (),
    };
    if page == "form" && this.is_signing() && this.form.is_sent {
        // The name is right more often than the password is.
        this.form.is_sent = false;
        this.form.written.password = "";
        this.form.written.again = "";
        chosen = "password";
    }
    this.page = page;
    if this.is_in_arena(network) {
        chosen = if page == "arena" { before } else { this.arena_choice(network.server, network) };
    }
    this.shows(screen, network, chosen);
}

fn shows(screen, network, chosen) {
    let kind = this.page_kind();
    this.board.board_goes_to(this.page_tabs(network), page_tab(this.page) ?? this.page, kind);
    this.board.facts = #{};
    let lines = this.page_lines(screen, network);
    if this.page == "lobby" && chosen == () {
        // Whoever comes into the room of somebody else has nothing to start.
        chosen = if network.own == 0 { "play" };
    }
    this.board.board_titles(screen.translate(this.online.words.title), this.page_heading(screen, network));
    this.board.board_lists(lines, chosen);
    this.tells(screen, network);
}

fn tells(screen, network) {
    let told = [];
    for line in this.page_story(screen, network).split("\n") + [this.page_news(screen, network)] {
        if line != "" {
            told.push(line);
        }
    }
    this.board.board_tells(told);
}

fn chooses(screen, network) {
    let sounds = this.look.sounds;
    let before = this.board.board_choice();
    let asked = this.board.mouse_update(screen, this.sounds);
    if asked != () {
        this.does_asked(screen, network, asked);
        return;
    }
    if this.follows_change(screen, network) {
        return;
    }
    if this.is_on_field() && this.writes(screen, network) {
        return;
    }
    if screen.pressed("cancel") {
        this.goes_back(screen, network);
        return;
    }
    if this.turns(screen, network) {
        return;
    }
    if this.board.kind == "choices" {
        asked = this.board.rows_update(screen, this.sounds);
        if asked != () {
            this.does_asked(screen, network, asked);
        } else if !this.follows_change(screen, network) && before != this.board.board_choice() {
            this.forgets(screen);
        }
        return;
    }
    let step = if screen.repeated("down") { 1 } else if screen.repeated("up") { -1 } else { 0 };
    if this.board.kind == "form" && this.is_on_field() && screen.pressed("detail") {
        step = 1;
    }
    let has_moved = if step != 0 { this.board.board_goes(step) } else { this.crosses(screen) };
    if has_moved {
        screen.sound(sounds.move);
    }
    if before != this.board.board_choice() {
        this.forgets(screen);
        this.tells(screen, known_network(screen));
    } else if accepts(screen) {
        this.does_line(screen, network);
    }
}

// Goes to the page before or after, those of the ends being next to each other, and tells whether there is one.
fn turns(screen, network) {
    let pages = this.board.pages;
    let step = if screen.repeated("next") { 1 } else if screen.repeated("previous") { -1 } else { 0 };
    if step == 0 || pages.is_empty() {
        return false;
    }
    let count = pages.len();
    screen.sound(this.look.sounds.move);
    this.leaves_page(screen);
    this.opens(screen, network, pages[(pages.index_of(this.board.page) + step + count) % count]);
    true
}

// In the room, the cards are on the left of what can be done, one of whose lines is the side of the player.
fn crosses(screen) {
    let direction = if screen.repeated("right") { 1 } else if screen.repeated("left") { -1 } else { 0 };
    if direction == 0 || this.board.kind != "lobby" || this.board.lines.is_empty() {
        return false;
    }
    let line = this.board.lines[this.board.line];
    if "group" in line {
        return direction > 0 && this.board.board_crosses((), this.duty);
    }
    if "choices" in line {
        let at = line.at + direction;
        if at >= 0 && at < line.choices.len() {
            this.board.rows_choose(screen, this.sounds, line, at);
            this.follows_change(screen, known_network(screen));
            return false;
        }
    }
    this.duty = line.id;
    direction < 0 && this.board.board_crosses("cards", "member " + known_network(screen).name)
}

// Follows a line whose choice the player has changed, and tells whether there is one.
fn follows_change(screen, network) {
    let changed = this.board.changed;
    if changed == () {
        return false;
    }
    this.board.changed = ();
    this.forgets(screen);
    this.choice_changes(screen, changed.id, changed.at);
    this.shows(screen, known_network(screen), changed.id);
    true
}

// Does what the mouse has pressed.
fn does_asked(screen, network, asked) {
    switch asked.act {
        "back" => this.goes_back(screen, network),
        "page" => {
            let page = this.board.pages[asked.place];
            screen.sound(this.look.sounds.move);
            this.leaves_page(screen);
            this.opens(screen, network, page);
        }
        _ => {
            this.board.board_chooses(asked.place);
            if !this.is_on_field() {
                this.does_line(screen, network);
            } else {
                this.tells(screen, network);
            }
        }
    }
}

// What the player was writing or had been told is forgotten with the page.
fn leaves_page(screen) {
    this.form = ();
    this.forgets(screen);
}

fn does_line(screen, network) {
    let choice = this.board.board_choice();
    if choice == () || is_only_read(choice) {
        return;
    }
    if line_waits(this.board.lines[this.board.line]) {
        screen.sound(this.look.sounds.refuse);
        return;
    }
    screen.sound(this.look.sounds.accept);
    if this.is_on_field() {
        this.opens_entry(screen, network);
        return;
    }
    this.forgets(screen);
    this.does(screen, network, choice);
}

// Forgets why the last thing is not done, or what it has done.
fn forgets(screen) {
    this.done = ();
    let network = known_network(screen);
    if network != () && network.trouble != () {
        screen.forget_refusal();
    }
}

fn goes_back(screen, network) {
    screen.sound(this.look.sounds.cancel);
    this.forgets(screen);
    switch this.page {
        "form" => {
            let is_signing = this.is_signing();
            this.form = ();
            this.opens(screen, network, if is_signing { "door" } else { "friends" });
        }
        "parties" | "friends" | "arena" | "profile" | "rules" | "member" => this.opens(screen, network, "lobby"),
        "friend" => this.opens(screen, network, "friends"),
        "ranking" | "tournaments" => this.opens(screen, network, "arena"),
        "tournament" => this.opens(screen, network, "tournaments"),
        "seeking" => screen.stop_seeking(),
        "verdict" => screen.forget_verdict(),
        // Whoever is called has to come.
        "meeting" => {}
        "waiting" => if this.form != () {
            this.form.is_sent = false;
            screen.sign_out();
        } else {
            this.leaves(screen);
        },
        _ => this.leaves(screen),
    }
}

fn leaves(screen) {
    let values = screen.values;
    this.next = #{ screen: values.title, arguments: #{ skips_logos: true, selected: values.title_choice } };
    screen.fade_out([0.0, 0.0, 0.0], this.look.fade);
    screen.silence(this.look.fade);
}

// Does what a line says.
fn does(screen, network, asked) {
    switch asked {
        "sign_in" | "sign_up" => {
            this.new_form(asked);
            this.opens(screen, network, "form");
        }
        "add" => {
            this.new_form("add");
            this.opens(screen, network, "form");
        }
        "enter" | "create" | "ask" => this.sends(screen, network),
        "retry" => screen.go_online(),
        "sign_out" => {
            this.form = ();
            screen.sign_out();
        }
        "play" => screen.start_party(),
        "come_in" => screen.join_game(),
        "rules" | "arena" | "tournaments" => this.opens(screen, network, asked),
        "leave" => screen.leave_party(),
        "ranking" => {
            screen.ask_ranking();
            this.opens(screen, network, "ranking");
        }
        "ranked" => screen.seek_battle(),
        "stop" => screen.stop_seeking(),
        "go_on" => screen.forget_verdict(),
        "step_in" => {
            screen.enter_tournament(this.tournament);
            this.done = #{ news: "enters", name: "" };
        }
        "step_out" => screen.withdraw(this.tournament),
        "accept" => screen.befriend(this.friend),
        "refuse" | "remove" | "withdraw" => screen.unfriend(this.friend),
        "decline" => screen.decline(this.friend),
        "invite" => {
            screen.invite(this.friend);
            this.done = #{ news: "invited", name: this.friend };
        }
        "join" => {
            screen.join_party(this.friend);
            this.opens(screen, network, "lobby");
        }
        "befriend" => {
            screen.befriend(this.member);
            this.done = #{ news: "asked", name: "" };
            this.opens(screen, network, "lobby");
        }
        "expel" => {
            screen.expel(this.member);
            this.opens(screen, network, "lobby");
        }
        _ => this.does_named(screen, network, asked),
    }
    if this.page == "friend" && asked in ["accept", "refuse", "remove", "withdraw", "decline", "invite"] {
        this.opens(screen, network, "friends");
    }
}

// Does what a line says of somebody or of something, whose name comes after the kind of the line.
fn does_named(screen, network, asked) {
    let name = this.chosen_name(asked);
    if asked.starts_with("tournament ") {
        this.tournament = name;
        this.opens(screen, network, "tournament");
    } else if asked.starts_with("friend ") {
        this.friend = name;
        this.opens(screen, network, "friend");
    } else if asked.starts_with("party ") {
        screen.enter_party(name);
        this.opens(screen, network, "lobby");
    } else if asked.starts_with("free ") {
        this.opens(screen, network, "friends");
    } else if name == network.name {
        this.opens(screen, network, "profile");
    } else {
        this.member = name;
        this.opens(screen, network, "member");
    }
}

fn new_form(kind) {
    this.form = #{ kind: kind, written: #{}, is_sent: false };
    for id in this.online.forms[kind].fields {
        this.form.written[id] = "";
    }
    this.rest = 0;
}

fn is_on_field() {
    let choice = this.board.board_choice();
    switch this.page {
        "form" => choice in this.online.forms[this.form.kind].fields,
        "lobby" => choice == "talk",
        _ => false,
    }
}

// What the player has written in the field, and most letters it has.
fn field_written(network) {
    let id = this.board.board_choice();
    if this.page == "lobby" {
        #{ id: id, text: this.talk, most: this.online.talk.letters }
    } else {
        #{ id: id, text: this.form.written[id], most: network[this.online.fields[id].most] }
    }
}

fn field_changes(id, text) {
    if this.page == "lobby" {
        this.talk = text;
    } else {
        this.form.written[id] = text;
    }
}

// Writes the letters of the keyboard in the field, and tells whether the player has pressed any.
fn writes(screen, network) {
    let typed = screen.typed;
    this.rest += 1;
    if typed == "" {
        return false;
    }
    let field = this.field_written(network);
    let written = screen.written(field.text, field.most);
    let is_left = this.page == "form" && field.text == "" && typed == "\u0008" && this.rest > screen.values.rest;
    this.rest = 0;
    if written != field.text {
        this.field_changes(field.id, written);
        this.forgets(screen);
        this.shows(screen, known_network(screen), field.id);
    } else if is_left {
        this.goes_back(screen, network);
        return true;
    }
    if typed.contains("\n") {
        this.ends_field(screen, network);
    }
    true
}

// Goes to the next field, or sends what is written once it was the last one.
fn ends_field(screen, network) {
    if this.page == "lobby" {
        this.says(screen, network);
        return;
    }
    let fields = this.online.forms[this.form.kind].fields;
    let id = this.board.board_choice();
    this.board.board_goes(1);
    if id == fields[fields.len() - 1] {
        this.does_line(screen, network);
    } else {
        screen.sound(this.look.sounds.accept);
        this.tells(screen, network);
    }
}

// Tells everybody in the room what the player has written.
fn says(screen, network) {
    screen.sound(if this.talk_sends(screen, network) { this.look.sounds.accept } else { this.look.sounds.refuse });
    this.shows(screen, network, "talk");
}

fn opens_entry(screen, network) {
    let field = this.field_written(network);
    let kind = this.online.fields[field.id].kind;
    this.writing = #{ id: field.id, kind: kind };
    this.entries[kind].entry_open(screen, field.text);
}

fn follows_entry(screen) {
    let written = this.entries[this.writing.kind].entry_update(screen, this.look.sounds);
    if written == () {
        return;
    }
    let id = this.writing.id;
    let network = known_network(screen);
    this.writing = ();
    this.field_changes(id, written);
    this.forgets(screen);
    if this.page == "lobby" {
        this.says(screen, network);
        return;
    }
    this.shows(screen, network, id);
    if written != "" {
        this.board.board_goes(1);
        this.tells(screen, network);
    }
}

fn sends(screen, network) {
    let written = this.form.written;
    switch this.form.kind {
        "add" => if written.friend.len() < network.shortest_name {
            screen.sound(this.look.sounds.refuse);
            this.done = #{ news: "bad_name", name: "" };
            this.shows(screen, network, "friend");
        } else {
            screen.befriend(written.friend);
            this.done = #{ news: "asked", name: "" };
            this.form = ();
            this.opens(screen, network, "friends");
        },
        "sign_up" => if written.password != written.again {
            screen.sound(this.look.sounds.refuse);
            this.done = #{ news: "different", name: "" };
            this.form.written.again = "";
            this.shows(screen, network, "again");
        } else {
            this.form.is_sent = true;
            screen.sign_up(written.name, written.password);
        },
        "sign_in" => {
            this.form.is_sent = true;
            screen.sign_in(written.name, written.password);
        }
    }
}

// The party plays.
fn starts(screen) {
    this.page = "playing";
    this.writing = ();
    this.board.board_tells([screen.translate(this.online.news.starting)]);
    screen.fade_out([0.0, 0.0, 0.0], this.look.fade);
    screen.silence(this.look.fade);
}
