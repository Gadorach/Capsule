// Shows what a run was once it is over, then goes back to the list of the modes.

fn start(screen) {
    let values = screen.values;
    let run = screen.arguments.run;
    this.run = run;
    this.tick = 0;
    this.is_leaving = false;
    this.board = new_mode_board(screen, values.board);
    let rules = mode_rules(screen, run.mode);
    if "campaign" in rules {
        // The next one begins from nothing.
        screen.keep(run.mode, ());
        screen.save();
    }
    let name = screen.translate(rules.name);
    put_words(this.board.layer, name, values.heading);
    let numbers = values.numbers;
    this.numbers = numbers;
    let told = run_told(run, values.ticks_by_second) + #{ won: mode_place(screen, rules, run.round, 0).to_string() };
    for (row, index) in numbers.rows {
        let height = numbers.height + numbers.step * index;
        // Some words depend on what the mode counts.
        let words = if rules.counts in row.words { row.words[rules.counts] } else { row.words };
        this.put_number(screen.translate(words), numbers.labels, height);
        this.put_number(told[row.value], numbers.values, height);
    }
    this.best = ();
    if screen.arguments.is_best {
        this.best = put_words(this.board.layer, screen.translate(values.best.words), values.best);
    }
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

// The words of a number, or the number itself.
fn put_number(words, side, height) {
    let numbers = this.numbers;
    put_words(this.board.layer, words, numbers + #{ place: [side, height, numbers.depth] })
}

// What is told of a run, by the name of each line.
fn run_told(run, ticks_by_second) {
    let defeated = 0;
    let points = 0;
    for player in run.players {
        defeated += player.defeated.len();
        points += player.points;
    }
    let seconds = run.ticks / ticks_by_second;
    let rest = seconds % 60;
    #{
        defeated: defeated.to_string(),
        points: points.to_string(),
        time: `${seconds / 60}:${if rest < 10 { "0" } else { "" }}${rest}`,
    }
}

fn update(screen) {
    let values = screen.values;
    this.tick += 1;
    if this.best != () {
        let wave = (1.0 - cos((this.tick * values.best.pulse).to_radians())) / 2.0;
        this.best.size = values.best.size * (1.0 + values.best.growth * wave);
    }
    if this.is_leaving {
        if !screen.is_fading {
            screen.open(mode_common(screen).screens.choice, #{ mode: this.run.mode });
            return;
        }
    } else if !screen.is_fading && accepts(screen) {
        screen.sound(values.sounds.accept);
        screen.fade_out([0.0, 0.0, 0.0], values.fade);
        screen.silence(values.fade);
        this.is_leaving = true;
    }
    this.board.board_draw(!this.is_leaving);
}
