// The players of the challenge choose a course, how many they are, their files and their forces, then fight.
// `this` holds the pages, the players who have joined and what they have chosen.

fn start(screen) {
    let values = screen.values;
    let arguments = screen.arguments;
    this.tick = 0;
    this.ports = [];
    for port in 0..4 {
        this.ports.push(screen.port(port));
    }
    this.pages = menu_pages(values.pages);
    this.question = ();
    this.asks = false;
    this.is_sure = false;
    this.answer = 0;
    // The players who have joined, each with a controller and the force it chooses, then what they own and bring.
    this.players = [];
    this.stocks = [];
    this.files = [];
    this.course = 0;
    this.is_pair = false;
    let is_back = "setup" in arguments;
    if is_back {
        this.challenge_comes_back(screen, arguments);
    } else {
        // The controller that has opened the menu.
        this.first = if "port" in arguments { arguments.port } else { 0 };
        this.players_begin(screen);
    }
    this.page = if is_back { "force" } else { values.first_page };
    this.pages[this.page].is_there = true;
    this.step = "opening";
    this.challenge_show(screen, values);

    screen.music(values.music);
    screen.fade_in(if is_back { [0.0, 0.0, 0.0] } else { values.first_shade }, values.fade);
}

// Goes on with what the players had chosen, the last one having changed its forces.
fn challenge_comes_back(screen, arguments) {
    let setup = arguments.setup;
    this.first = setup.first;
    this.course = setup.course;
    this.is_pair = setup.is_pair;
    let last = setup.players.len() - 1;
    for (player, position) in setup.players {
        this.players.push(player);
        let stock = if position == last { arguments.stock } else { setup.stocks[position] };
        let force = player.force;
        this.challenge_owns(screen, stock, stock.force + 1);
        if position < last {
            this.players[position].force = force;
        }
    }
}

fn update(screen) {
    let values = screen.values;
    this.tick += 1;
    switch this.page {
        "leaving" => {
            let would_lose = this.players_would_lose(screen);
            this.leaving_update(screen, values, would_lose, challenge_left(screen, values));
        },
        "starting" => if this.waited() {
            this.leaves(screen, values.starting_fade, this.challenge_starts(screen, values));
        },
        "gone" => if this.leaving_ends(screen) {
            return;
        },
        _ => this.challenge_page(screen, values),
    }
    this.challenge_draw(screen, values);
}

// What happens on a page, whose choice starts again when the players come to it.
fn challenge_page(screen, values) {
    switch this.step {
        "opening" => if !screen.is_fading {
            this.step = "arriving";
        },
        "arriving" => {
            this.pages[this.page] = #{ is_there: true, is_active: false, is_accepted: false };
            switch this.page {
                "course" => {
                    this.course = 0;
                }
                "players" => {
                    this.is_pair = false;
                }
            }
            this.waits("going", values.arriving);
        }
        "going" => if this.waited() {
            this.page_opens(this.page);
        },
        "choosing" => switch this.page {
            "course" => this.course_choose(screen, values),
            "players" => this.players_choose(screen, values),
            "loading" => this.loading_choose(screen, values),
            "force" => this.force_choose(screen, values),
        },
        "reading" => if this.waited() {
            this.loading_read(screen, values);
        },
        "leaving" => if this.waited() {
            this.challenge_goes_on(screen, values);
        },
    }
}

fn page_is_accepted(screen, values, page) {
    screen.sound(values.sounds.accept);
    this.page_accepts(page);
    this.waits("leaving", values.leaving);
}
