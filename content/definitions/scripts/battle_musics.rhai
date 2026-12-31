// Chooses the music of the battles that have none of their own.

// The music of a battle of the versus.
fn versus_music(screen) {
    drawn_music(screen, "battle_musics")
}

// The music of a battle of the challenge, whose `round` counts from 1.
fn challenge_music(screen, round, is_last) {
    let settings = screen.definitions("tables").challenge_music;
    let list = if is_last {
        settings.last
    } else if round % settings.period == 0 {
        settings.at_period
    } else {
        settings.usual
    };
    drawn_music(screen, list)
}

// A music that luck takes in the table called `list`.
fn drawn_music(screen, list) {
    let musics = screen.definitions("tables")[list].rows;
    musics[screen.random(musics.len())].music
}
