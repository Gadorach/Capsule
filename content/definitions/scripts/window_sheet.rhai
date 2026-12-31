// What the menus on the whole window are drawn on: sheets, one over the other, with shapes of any size and words.
// A screen that uses them has the scene `window_shapes`, and the table `window_look` tells how they are drawn.
// In the functions that change it, `this` is a sheet.

fn new_window_sheet(screen, look) {
    let layer = screen.layer();
    layer.in_turn = true;
    layer.visible = false;
    let sheet = #{ layer: layer, look: look, count: 0 };
    sheet.sheet_slides(0.0, 0.0);
    sheet
}

fn sheet_clear() {
    this.layer.clear();
    this.count = 0;
}

// How far the next piece is, a little nearer than the one it covers.
fn sheet_depth() {
    this.count += 1;
    this.count * this.look.nearer - this.look.distance
}

// Moves everything the sheet has from its place.
fn sheet_slides(across, up) {
    this.layer.look([-across, -up, 0.0], [-across, -up, -1.0], this.look.field_of_view);
}

fn sheet_shape(piece, place, size, colour) {
    let actor = this.layer.actor("window_shapes", piece);
    actor.place(place[0], place[1], this.sheet_depth());
    actor.size = size;
    let shade = this.look.colours[colour];
    actor.cover(shade[0], shade[1], shade[2]);
    actor
}

// A box around a place, whose corners are as round as they can be without `round`.
fn sheet_box(place, size, colour) {
    this.sheet_box(place, size, colour, min(size[0], size[1]) / 2.0)
}

fn sheet_box(place, size, colour, round) {
    let shapes = this.look.shapes;
    let actor = this.sheet_shape(shapes.round, place, round, colour);
    let room = [max(size[0] / 2.0 - round, 0.0), max(size[1] / 2.0 - round, 0.0)];
    actor.widen([shapes.rim, shapes.rim], room);
    actor
}

// A screw, and its cross that can turn.
fn sheet_screw(place, size, colour) {
    let actors = [
        this.sheet_box(place, [size * 2.0, size * 2.0], "ink"),
        this.sheet_box(place, [size * 1.7, size * 1.7], colour),
    ];
    let cross = this.sheet_shape(this.look.shapes.cross, place, size * 0.52, "ink");
    actors.push(cross);
    #{ actors: actors, cross: cross }
}

// Words at a place, no wider than `most`, or nothing without any.
fn sheet_words(text, place, style, colour, most) {
    if text == "" {
        return ();
    }
    let words = this.layer.letter(style.style, text);
    words.place(place[0], place[1], this.sheet_depth());
    words.size = min(style.size, most / this.layer.letter_width(style.style, text));
    let shade = this.look.colours[colour];
    words.red = shade[0];
    words.green = shade[1];
    words.blue = shade[2];
    words
}

// The same words, which end at a place instead of starting there.
fn sheet_words_to(text, place, style, colour, most) {
    let width = min(this.sheet_width(text, style), most);
    this.sheet_words(text, [place[0] - width, place[1]], style, colour, most)
}

// A part of a picture in a box around a place: its left, its top, its width and its height in pixels.
fn sheet_picture(picture, area, place, size) {
    let actor = this.layer.picture(picture, area);
    actor.place(place[0] - size[0] / 2.0, place[1] + size[1] / 2.0, this.sheet_depth());
    actor.width = size[0] / area[2];
    actor.height = size[1] / area[3];
    actor
}

// A whole picture around a place, `size` times as big as on the disc.
fn sheet_icon(picture, place, size) {
    let actor = this.layer.picture(picture);
    actor.place(place[0], place[1], this.sheet_depth());
    actor.size = size;
    actor
}

// How wide some words are.
fn sheet_width(text, style) {
    if text == "" { 0.0 } else { this.layer.letter_width(style.style, text) * style.size }
}

// A panel with a line around it and a screw in each corner.
fn sheet_panel(place, size) {
    let panel = this.look.panel;
    let edge = panel.edge;
    let round = panel.round;
    this.sheet_box([place[0], place[1] - edge], size_grown(size, edge + 1.0), "rule", round + edge);
    this.sheet_box(place, size_grown(size, edge), "edge", round + edge);
    this.sheet_box(place, size, "panel", round);
    let far = [size[0] / 2.0 - panel.screw, size[1] / 2.0 - panel.screw];
    for corner in [[-1, 1], [1, 1], [-1, -1], [1, -1]] {
        let at = [place[0] + corner[0] * far[0], place[1] + corner[1] * far[1]];
        let screw = this.sheet_screw(at, panel.screw, "steel");
        screw.cross.turn_z = panel.leaning * corner[0] * corner[1];
    }
}

// A button that stands out, with a line around it when it is chosen.
fn sheet_button(place, size, text, is_chosen) {
    let button = this.look.line.button;
    if is_chosen {
        this.sheet_box([place[0], place[1] - button.depth / 2.0], size_grown([size[0], size[1] + button.depth], button.outline), "light");
    }
    this.sheet_box([place[0], place[1] - button.depth], size, "moss");
    this.sheet_box(place, size, "leaf");
    this.sheet_words(text, place, button, "light", size[0] - size[1]);
}

// A size with some more on every side.
fn size_grown(size, more) {
    [size[0] + more * 2.0, size[1] + more * 2.0]
}
