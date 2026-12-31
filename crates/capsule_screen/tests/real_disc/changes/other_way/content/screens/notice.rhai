fn start(screen) {
    let values = screen.values;
    screen.variable(0, values.name);
    let words = screen.layer().write("messages", screen.translate(values.words));
    words.colour = values.colour;
}

fn update(screen) {
    if screen.pressed("confirm") {
        screen.open(screen.values.title, #{});
    }
}

fn draw(screen) {
}
