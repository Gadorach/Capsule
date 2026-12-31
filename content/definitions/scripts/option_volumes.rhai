// How loud the sounds are, by hundredths instead of the few steps of the original.

// The hundredths of a volume, which only count as long as the step of the original beside them has not changed.
fn fine_volume(screen, volumes, options, name) {
    let fine = screen.saved("fine_volumes");
    if fine != () && name in fine && fine[name].step == options[name] {
        return fine[name].share;
    }
    round(volumes[options[name]] * 100.0).to_int()
}

// Gives a volume its hundredths, and the original the nearest of its steps.
fn keep_volume(screen, volumes, name, share) {
    let options = screen.saved("options");
    let step = 0;
    for place in 0..volumes.len() {
        if abs(volumes[place] * 100.0 - share) < abs(volumes[step] * 100.0 - share) {
            step = place;
        }
    }
    options[name] = step;
    screen.keep("options", options);
    let fine = screen.saved("fine_volumes") ?? #{};
    fine[name] = #{ share: share, step: step };
    screen.keep("fine_volumes", fine);
}

fn follow_options(screen, panel) {
    follow_options(screen, panel, 1.0);
}

// The same with a music that is only heard by a share of its volume.
fn follow_options(screen, panel, music_share) {
    let options = screen.saved("options");
    if options == () {
        // Nothing is saved yet, and a new save has the first step of each volume.
        let first = panel.volumes[0];
        screen.mix_sounds(#{ is_mono: false, music: first * music_share, effects: first, voices: first });
        return;
    }
    let mix = #{ is_mono: options.mono == 1 };
    for name in ["music", "effects", "voices"] {
        mix[name] = fine_volume(screen, panel.volumes, options, name) / 100.0;
    }
    mix.music *= music_share;
    screen.mix_sounds(mix);
    let still = options.still;
    for port in 0..still.len() {
        screen.port(port).allow_rumble(still[port] == 0);
    }
}
