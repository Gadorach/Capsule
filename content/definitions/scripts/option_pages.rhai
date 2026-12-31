// What each page has, but for the one of the keys, and what its lines change.
// In these functions, `this` is the board.

fn page_lines(screen) {
    let words = this.words;
    switch this.page {
        "image" => page_image(words, this.computer),
        "sound" => page_sound(screen, words),
        "mods" => page_mods(words, this.mods.lines),
        "extras" => page_extras(screen, words),
    }
}

fn page_image(words, computer) {
    let shown = computer.shown;
    let resolutions = [];
    for resolution in computer.resolutions {
        resolutions.push(`${resolution} %`);
    }
    let samples = [];
    for count in computer.samples {
        samples.push(if count > 1 { `x${count}` } else { words.none });
    }
    [
        option_choice("full_screen", words.full_screen, [words.window, words.covered], option_place(shown.full_screen)),
        option_choice("fills_window", words.fills_window, [words.original_shape, words.window], option_place(shown.fills_window)),
        option_choice("resolution", words.resolution, resolutions, max(0, computer.resolutions.index_of(shown.resolution))),
        option_choice("samples", words.samples, samples, max(0, computer.samples.index_of(shown.samples))),
        option_choice("vertical_sync", words.vertical_sync, [words.unlimited, words.display], option_place(shown.vertical_sync)),
        option_choice("counts_pictures", words.counts_pictures, [words.no, words.yes], option_place(shown.counts_pictures)),
        option_button("reset", words.reset),
    ]
}

fn page_sound(screen, words) {
    let options = screen.saved("options");
    let volumes = screen.values.panel.volumes;
    let lines = [option_choice("mono", words.mono, [words.stereo, words.single], options.mono)];
    for name in ["music", "effects", "voices"] {
        lines.push(#{ id: name, name: words[name], kind: "slider", share: fine_volume(screen, volumes, options, name) });
    }
    lines.push(option_button("reset", words.reset));
    lines
}

fn page_mods(words, contents) {
    let lines = [];
    for (content, place) in contents {
        let line = option_choice(place, content.name.to_upper(), [words.no, words.yes], option_place(content.is_on));
        line.note = content.version;
        lines.push(line);
    }
    lines
}

fn page_extras(screen, words) {
    let still = screen.saved("options").still;
    let lines = [];
    for port in 0..still.len() {
        lines.push(option_choice(port, `${words.vibration}${port + 1}`, [words.no, words.yes], 1 - still[port]));
    }
    lines.push(option_button("credits", words.credits));
    lines
}

fn option_choice(id, name, choices, at) {
    #{ id: id, name: name, note: "", kind: "choice", choices: choices, at: at }
}

fn option_button(id, name) {
    #{ id: id, name: name, kind: "button" }
}

// Position of the choice for no or for yes.
fn option_place(is_so) {
    if is_so { 1 } else { 0 }
}

// Gives a line another of its choices, and tells whether it is possible.
fn page_choose(screen, values, line, at) {
    this.is_stale = true;
    switch this.page {
        "image" => {
            let shown = this.computer.shown;
            switch line.id {
                "resolution" => shown.resolution = this.computer.resolutions[at],
                "samples" => shown.samples = this.computer.samples[at],
                _ => shown[line.id] = at == 1,
            }
            screen.show_game(shown);
            true
        }
        "mods" => this.mods.content_turn(line.id, at == 1),
        _ => {
            let options = screen.saved("options");
            if this.page == "sound" {
                options.mono = at;
            } else {
                options.still[line.id] = 1 - at;
            }
            screen.keep("options", options);
            follow_options(screen, values.panel);
            if this.page == "extras" && at == 1 {
                screen.port(line.id).rumble(values.panel.vibration);
            }
            true
        }
    }
}

// Makes a volume as loud as asked, in hundredths.
fn page_slide(screen, values, line, share) {
    keep_volume(screen, values.panel.volumes, line.id, max(0, min(share, 100)));
    follow_options(screen, values.panel);
    this.is_stale = true;
}

// Does what a button is for, and gives what the main menu has to do.
fn page_press(screen, values, line) {
    if line.id == "credits" {
        return "credits";
    }
    this.is_stale = true;
    if this.page == "image" {
        let shown = this.computer.shown;
        let usual = this.look.usual;
        for name in usual.keys() {
            shown[name] = usual[name];
        }
        screen.show_game(shown);
        return ();
    }
    let options = screen.saved("options");
    let usual = usual_settings(values.panel);
    usual.still = options.still;
    screen.keep("options", usual);
    screen.keep("fine_volumes", #{});
    follow_options(screen, values.panel);
}
