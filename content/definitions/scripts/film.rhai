// A film, which Start skips. The next screen receives what this one was given.

fn start(screen) {
    screen.film(screen.values.film);
    this.tick = 0;
    this.is_leaving = false;
}

fn update(screen) {
    let values = screen.values;
    if this.is_leaving {
        if !screen.is_fading {
            screen.open(values.next, screen.arguments);
        }
        return;
    }
    this.tick += 1;
    if screen.is_film_over || this.tick >= values.limit || screen.pressed("start") {
        this.is_leaving = true;
        screen.fade_out([0.0, 0.0, 0.0], values.fade);
        screen.silence(values.fade);
    }
}
