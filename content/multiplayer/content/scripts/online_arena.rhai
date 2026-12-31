// The pages of what the server keeps: the ranked battles, the tournaments and the ranking.
// In these functions, `this` is the screen: `this.page` is the page, and `this.tournament` the name of the tournament it is about.

// The page that what the server tells opens by itself, or nothing.
fn called_page(network) {
    let server = network.server;
    if network.step != "online" || server == () {
        ()
    } else if server.contest != () {
        "meeting"
    } else if server.verdict != () {
        "verdict"
    } else if server.is_seeking {
        "seeking"
    }
}

// Whether a page is only there as long as the server calls it.
fn is_called(page) {
    page in ["meeting", "verdict", "seeking"]
}

// Whether a line is only there to be read.
fn is_only_read(choice) {
    choice.starts_with("rank ") || choice.starts_with("match ") || choice.starts_with("player ")
}

fn arena_lines(screen, network) {
    let server = network.server;
    switch this.page {
        "arena" => {
            let lines = this.page_choices(screen, ["ranked", "tournaments", "ranking"], server.is_there);
            let playing = server.tournaments.filter(|tournament| tournament.is_in && tournament.step != "over").len();
            if playing > 0 {
                lines[1].words = filled(screen.translate(this.online.words.own_tournaments), playing.to_string());
            }
            lines
        }
        "seeking" => {
            this.board.facts.people = [this.own_card(network)];
            this.page_choices(screen, ["stop"], true)
        }
        "meeting" => {
            let contest = server.contest;
            this.board.facts.people = [this.own_card(network), this.met_card(contest)];
            []
        }
        "verdict" => {
            this.board.facts.people = [this.own_card(network)];
            this.page_choices(screen, ["go_on"], true)
        }
        "ranking" => rank_lines(server.ranking ?? [], network.name),
        "tournaments" => {
            let lines = [];
            for tournament in server.tournaments {
                lines.push(this.tournament_line(screen, tournament));
            }
            lines
        }
        "tournament" => this.tournament_lines(screen, this.known_tournament(server)),
        _ => [],
    }
}

// The best players, the one called `own` standing out.
fn rank_lines(players, own) {
    let lines = [];
    for player in players {
        lines.push(#{
            id: "rank " + player.name,
            words: `${player.standing.rank ?? "-"}. ${player.name}`,
            note: player.standing.points.to_string(),
            tone: if player.name == own { "calls" } else { "usual" },
            is_open: true,
            is_written: false,
        });
    }
    lines
}

// The card of the player, with their points.
fn own_card(network) {
    new_card(network.name, network.server.standing.points.to_string(), this.note.card, "green")
}

// The card of the opponent, whose pictures are not known.
fn met_card(contest) {
    let who = new_card(contest.opponent, contest.points.to_string(), (), "red");
    who.colour = "light";
    who
}

fn tournament_line(screen, tournament) {
    let states = this.online.states;
    let note = if tournament.step == "open" {
        `${tournament.players.len()}/${tournament.size}`
    } else {
        screen.translate(states[tournament.step])
    };
    if tournament.is_in && tournament.step == "open" {
        note = screen.translate(states.entered) + " " + note;
    }
    #{
        id: "tournament " + tournament.name,
        words: tournament.title,
        note: note,
        tone: if tournament.step == "over" { "closed" } else if tournament.is_in { "calls" } else { "usual" },
        is_open: true,
        is_written: false,
    }
}

// The tournament the page is about, or nothing once the server does not have it any more.
fn known_tournament(server) {
    let name = this.tournament;
    let index = server.tournaments.index_of(|tournament| tournament.name == name);
    if index >= 0 { server.tournaments[index] }
}

// Those who have entered as long as others can, then the matches.
fn tournament_lines(screen, tournament) {
    if tournament == () {
        return [];
    }
    if tournament.step == "open" {
        let lines = this.page_choices(screen, [if tournament.is_in { "step_out" } else { "step_in" }], true);
        for name in tournament.players {
            lines.push(#{ id: "player " + name, words: name, note: "", tone: "usual", is_open: true, is_written: false });
        }
        return lines;
    }
    let lines = [];
    for (matches, round) in tournament.rounds {
        for (played, place) in matches {
            let line = this.match_line(screen, played);
            line.id = `match ${round} ${place}`;
            lines.push(line);
        }
    }
    lines
}

fn match_line(screen, played) {
    let states = this.online.states;
    let names = played.players.filter(|name| name != ());
    let line = #{ words: "", note: "", tone: "usual", is_open: true, is_written: false };
    line.words = if played.winner != () && names.len() == 1 {
        names[0]
    } else {
        played.players.map(|name| name ?? "?").reduce(|all, name| if all == () { name } else { all + " - " + name })
    };
    if played.winner != () {
        let name = played.players[played.winner] ?? "";
        line.note = if names.len() == 1 { screen.translate(states.goes_on) } else { filled(screen.translate(states.wins), name) };
    } else if names.len() == 2 {
        line.note = screen.translate(states.fights);
        line.tone = "calls";
    }
    line
}

// The line the player most likely looks for when a page opens.
fn arena_choice(server, network) {
    switch this.page {
        "ranking" => "rank " + network.name,
        "tournaments" => if this.tournament != "" { "tournament " + this.tournament },
        "tournament" => this.own_match(this.known_tournament(server), network.name),
    }
}

// The last match of the player in a tournament, or nothing.
fn own_match(tournament, name) {
    let found = ();
    if tournament != () {
        for (matches, round) in tournament.rounds {
            for (played, place) in matches {
                if name in played.players {
                    found = `match ${round} ${place}`;
                }
            }
        }
    }
    found
}

fn arena_title(screen, server) {
    let words = this.online.words;
    switch this.page {
        "arena" => "",
        "seeking" => screen.translate(words.ranked),
        "meeting" => arena_battle(screen, words, server.contest),
        "verdict" => screen.translate(words[server.verdict.outcome]),
        "tournament" => {
            let tournament = this.known_tournament(server);
            if tournament == () { screen.translate(words.tournaments) } else { tournament.title }
        }
        _ => screen.translate(words[this.page]),
    }
}

// What a battle is for.
fn arena_battle(screen, words, battle) {
    if battle.about.kind == "tournament" { battle.about.title } else { screen.translate(words.ranked) }
}

// What the bubble tells of the page or of its chosen line.
fn arena_story(screen, server, choice) {
    let stories = this.online.stories;
    switch this.page {
        "seeking" => this.arena_tells(screen, "seeking", []),
        "meeting" => {
            let contest = server.contest;
            if contest.is_over {
                this.arena_tells(screen, "judging", [])
            } else if contest.about.kind == "ranked" {
                this.arena_tells(screen, "meeting", [])
            } else {
                filled(screen.translate(stories.meeting_round), contest.opponent) + "\n" + this.round_name(screen, contest.about.left)
            }
        }
        "verdict" => {
            let verdict = server.verdict;
            if verdict.about.kind == "ranked" && verdict.outcome != "void" {
                let sign = if verdict.change > 0 { "+" } else { "" };
                this.arena_tells(screen, "counted", [verdict.opponent, verdict.points, sign + verdict.change])
            } else {
                this.arena_tells(screen, "against", [verdict.opponent])
            }
        }
        "ranking" => {
            let name = this.chosen_name(choice);
            let ranking = server.ranking ?? [];
            let index = ranking.index_of(|player| player.name == name);
            if index < 0 {
                this.arena_tells(screen, if server.ranking == () { "loading" } else { "nobody" }, [])
            } else {
                let standing = ranking[index].standing;
                this.arena_tells(screen, "standing", [standing.wins, standing.losses, standing.draws])
            }
        }
        "tournaments" => {
            let name = this.chosen_name(choice);
            let index = server.tournaments.index_of(|tournament| tournament.name == name);
            if index < 0 { this.arena_tells(screen, "no_tournament", []) } else { this.tournament_story(screen, server.tournaments[index]) }
        }
        "tournament" => {
            let tournament = this.known_tournament(server);
            if tournament == () {
                this.arena_tells(screen, "no_tournament", [])
            } else if choice != () && choice.starts_with("match ") {
                let round = parse_int(choice.split(" ")[1]);
                this.round_name(screen, tournament.rounds[round].len() * 2)
            } else {
                this.tournament_story(screen, tournament)
            }
        }
        _ => if !server.is_there {
            this.arena_tells(screen, "server_away", [])
        } else if server.maintenance != () {
            this.arena_tells(screen, "maintenance", [server.maintenance])
        } else {
            ""
        },
    }
}

fn arena_tells(screen, name, values) {
    filled_all(screen.translate(this.online.stories[name]), values)
}

// What comes after the first word of the name of a line.
fn chosen_name(choice) {
    if choice == () { "" } else { choice.sub_string(choice.index_of(" ") + 1) }
}

// What a tournament is played for, and with which rules.
fn tournament_story(screen, tournament) {
    let stories = this.online.stories;
    let prize = tournament.prize;
    let first = if prize == () { screen.translate(stories.no_prize) } else { filled(screen.translate(stories.prize), prize) };
    let rules = tournament.rules;
    first + "\n" + filled_all(screen.translate(stories.rules), [rules.energy, rules.seconds / screen.values.minute, rules.level])
}

// A round, by the number of players who are in it.
fn round_name(screen, left) {
    let rounds = this.online.rounds;
    let known = left.to_string();
    if known in rounds.known { screen.translate(rounds.known[known]) } else { filled(screen.translate(rounds.other), known) }
}

// What happens, in the last line of the bubble.
fn arena_news(screen, network) {
    let server = network.server;
    let news = this.online.news;
    switch this.page {
        "meeting" => {
            let contest = server.contest;
            if contest.is_over { "" } else { screen.translate(if contest.is_met { news.starting } else { news.gets_ready }) }
        }
        "verdict" => this.verdict_news(screen, server.verdict, server.standing),
        "tournaments" => {
            let name = this.chosen_name(this.board.board_choice());
            let index = server.tournaments.index_of(|tournament| tournament.name == name);
            if index < 0 { "" } else { this.tournament_news(screen, server.tournaments[index]) }
        }
        "tournament" => {
            let tournament = this.known_tournament(server);
            if tournament == () { "" } else { this.tournament_news(screen, tournament) }
        }
        _ => this.standing_news(screen, server.standing),
    }
}

fn standing_news(screen, standing) {
    let news = this.online.news;
    if standing.rank == () {
        screen.translate(news.no_rank)
    } else {
        filled_all(screen.translate(news.rank), [standing.rank, standing.points])
    }
}

fn verdict_news(screen, verdict, standing) {
    let news = this.online.news;
    if verdict.about.kind == "ranked" {
        return if verdict.outcome == "void" { screen.translate(news.not_counted) } else { this.standing_news(screen, standing) };
    }
    let is_final = verdict.about.left <= 2;
    let words = screen.translate(switch verdict.outcome {
        "won" => if !is_final { news.goes_on } else if verdict.about.prize == () { news.champion } else { news.champion_of },
        "lost" => news.is_out,
        _ => news.again,
    });
    filled(words, verdict.about.prize ?? "")
}

fn tournament_news(screen, tournament) {
    let news = this.online.news;
    if tournament.champion != () {
        return filled(screen.translate(news.winner), tournament.champion);
    }
    if tournament.step != "open" {
        return screen.translate(news.playing);
    }
    let start = tournament.start;
    if start == () { screen.translate(news.when_full) } else { this.start_news(screen, start) }
}

// When a tournament starts, on the clock of the player.
fn start_news(screen, start) {
    let dates = this.online.dates;
    let clock = [start.hour, padded(start.minute, 2, "0")];
    if start.is_today {
        return filled_all(screen.translate(dates.today), clock);
    }
    let day = [];
    for part in screen.translate(dates.order).split(" ") {
        day.push(start[part]);
    }
    filled_all(screen.translate(dates.later), day + clock)
}

// Puts several values in a text, one after the other.
fn filled_all(text, values) {
    for value in values {
        text = filled(text, value.to_string());
    }
    text
}
