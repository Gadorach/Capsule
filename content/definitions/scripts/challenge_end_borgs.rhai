// The borgs a player has defeated in a course of the challenge, in rows, with how many they are under them.
// In the functions that change it, `this` is the borgs.

fn new_end_borgs(screen, board, defeated) {
    let settings = screen.values.borgs;
    let borgs = screen.definitions("borgs");
    let view = board.view;
    let icons = [];
    for (borg, position) in defeated {
        let row = position / settings.columns;
        let icon = ();
        if "icon" in borgs[borg] {
            let column = position % settings.columns;
            // The columns share the width of a picture of any shape.
            let side = 2.0 * column / (settings.columns - 1) - 1.0;
            icon = board.layer.held([side, 1.0]).picture(borgs[borg].icon);
            icon.x = (settings.first[0] + settings.step[0] * column) * view.stretch;
            icon.y = (settings.first[1] + settings.step[1] * row) * view.size[1];
            icon.z = settings.first[2];
            icon.width = settings.size * view.size[0] * view.stretch;
            icon.height = settings.size * view.size[1];
            icon.visible = false;
        }
        icons.push(icon);
    }
    let number = settings.number;
    let count = new_parts(board.layer.held([1.0, 1.0]), board.scene, [0.0, 0.0, 0.0]);
    let place = number.place;
    count.end_put(view, number.piece, place);
    let looks = figures(defeated.len(), number.most);
    for position in 0..looks.len() {
        place[0] += number.step;
        let digit = count.end_put(view, number.digit, place);
        digit.look = looks[looks.len() - 1 - position];
    }
    place[0] += number.step + number.title_step;
    count.end_put(view, number.title, place);
    count.parts_show(false);
    #{ settings: settings, stretch: view.size[1], icons: icons, count: count, tick: 0, shown: 0 }
}

// Shows one more borg now and then, and tells whether they are all there, with their number below.
fn borgs_come(settings) {
    this.count.parts_show(true);
    this.tick += 1;
    if this.tick % settings.ticks != 0 {
        return false;
    }
    let shown = this.tick / settings.ticks;
    let is_over = shown >= this.icons.len() || shown > settings.one_by_one;
    let next = if is_over { this.icons.len() } else { shown };
    for icon in this.icons.extract(this.shown, next - this.shown) {
        if icon != () {
            icon.visible = true;
        }
    }
    this.shown = next;
    if is_over {
        let height = settings.first[1] + settings.step[1] * (this.last_row(settings) + 1);
        this.count.parts_move([0.0, (height - settings.number.place[1]) * this.stretch, 0.0]);
    }
    is_over
}

// The last row that has a borg, from 0.
fn last_row(settings) {
    max(this.icons.len() - 1, 0) / settings.columns
}
