// A player takes one of the things that a victory offers, then the next player does.

fn start(screen) {
    let values = screen.values;
    let arguments = screen.arguments;
    this.run = arguments.run;
    mode_is_told(screen, this.run);
    this.player = arguments.player;
    let offers = this.run.offers[this.player];
    this.count = offers.len();
    this.phase = "choosing";
    this.tick = 0;
    this.chosen = this.count / 2;
    this.board = new_mode_board(screen, values.board);
    let heading = values.heading;
    let reward = mode_rules(screen, this.run.mode).reward;
    put_words(this.board.layer, screen.translate(reward.words), heading);
    this.offers = new_mode_offers(screen, offers, values.offers);
    this.told = new_mode_bubble(screen, values.told);
    if this.run.players.len() > 1 {
        put_words(this.told.layer, mode_text(screen, "player", this.player + 1), heading.player);
    }
    this.told.bubble_tells(this.offers.shown[this.chosen].told);
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

fn update(screen) {
    let values = screen.values;
    this.tick += 1;
    switch this.phase {
        "choosing" => if !screen.is_fading {
            this.choose(screen, values);
        },
        "taking" => if this.tick >= values.taking {
            screen.fade_out([0.0, 0.0, 0.0], values.fade);
            this.phase = "leaving";
        },
        "leaving" => if !screen.is_fading {
            let next = run_goes_on(screen, this.run);
            screen.open(next.screen, next.arguments);
            return;
        },
    }
    this.offers.offers_draw(this.chosen, this.phase == "choosing", values.offers);
    this.board.board_draw(this.phase == "choosing");
}

fn choose(screen, values) {
    let port = screen.port(choosing_port(screen, this.run.players[this.player].port));
    let step = if port.repeated("right") { 1 } else if port.repeated("left") { -1 } else { 0 };
    let next = min(max(this.chosen + step, 0), this.count - 1);
    if next != this.chosen {
        this.chosen = next;
        this.told.bubble_tells(this.offers.shown[next].told);
        screen.sound(values.sounds.move);
    }
    let offer = this.run.offers[this.player][this.chosen];
    if port.pressed("extra") {
        screen.sound(values.sounds.accept);
        screen.visit(values.sheet, #{ thing: offer.unit + #{ experience: 0 }, is_crystal: false, is_owner: true });
    } else if accepts(port) {
        screen.sound(values.sounds.taken);
        let reward = mode_rules(screen, this.run.mode).reward;
        this.run.players[this.player].player_takes(screen, reward, offer);
        this.run.offers[this.player] = [];
        mode_run_kept(screen, this.run);
        this.offers.offer_poses(this.chosen, values.offers);
        this.phase = "taking";
        this.tick = 0;
    }
}
