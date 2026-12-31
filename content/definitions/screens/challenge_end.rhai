// Shows what the players have done in a course, whether it is won or not.
// The arguments are the course that was played and whether it is won.

fn start(screen) {
    let values = screen.values;
    let run = screen.arguments.run;
    let scene = if screen.arguments.is_won { values.scenes[run.course] } else { values.lost };
    let pictures = values.pictures;
    this.tick = 0;
    this.step = "opening";
    screen.background(0.0, 0.0, 0.0);
    let back = end_layer(screen, values, scene);
    back.fit = "covering";
    this.first = back.actor(scene, pictures.first);
    this.second = back.actor(scene, pictures.second);
    this.second.visible = false;
    let view = values.views[run.players.len() - 1];
    this.boards = [];
    for (player, position) in run.players {
        let layers = [end_layer(screen, values, scene), end_layer(screen, values, scene)];
        for layer in layers {
            layer.part = view.parts[position];
        }
        this.boards.push(new_end_board(screen, layers, scene, view, player, run.ticks));
    }
    let front = end_layer(screen, values, scene);
    this.word = front.actor(scene, pictures.word);
    this.word.play(0);
    this.bar = front.fitted("across").actor(scene, pictures.bar);
    this.bar.visible = false;
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
}

fn end_layer(screen, values, scene) {
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.field_of_view);
    layer.light_with(scene);
    layer.has_haze = false;
    layer.sorted = true;
    layer
}

fn update(screen) {
    let values = screen.values;
    switch this.step {
        "opening" => if !screen.is_fading {
            screen.music(if screen.arguments.is_won { values.musics.won } else { values.musics.lost });
            this.step = "changing";
        },
        "changing" => {
            this.tick += 1;
            let share = max((this.tick - values.waiting).to_float() / values.changing, 0.0);
            if share > 0.0 {
                this.word.speed = 0.0;
            }
            this.word.opacity = max(1.0 - share, 0.0);
            this.second.visible = share > 0.0;
            this.second.look = min(share, 1.0);
            if share >= 1.0 {
                this.first.visible = false;
                this.word.visible = false;
                this.bar.visible = this.boards.len() > 1;
                this.step = "reading";
            }
        }
        "reading" => if this.boards_move(screen) {
            screen.fade_out([0.0, 0.0, 0.0], values.fade);
            screen.silence(values.fade);
            this.step = "leaving";
        },
        "leaving" => {
            this.boards_move(screen);
            if !screen.is_fading {
                screen.open(values.next, #{ skips_logos: true });
            }
        }
    }
}

// Moves the board of each player, and tells whether everybody has read theirs.
fn boards_move(screen) {
    let is_read = true;
    for position in 0..this.boards.len() {
        let port = choosing_port(screen, this.boards[position].port);
        this.boards[position].board_move(screen.port(port), screen.values);
        is_read = is_read && this.boards[position].step == "leaving";
    }
    is_read
}
