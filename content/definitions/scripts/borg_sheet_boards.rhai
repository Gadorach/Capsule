// How the pages of a sheet share a picture of another shape: where there is room, several of them are there at once.
// Each view is what is there at once: its pages, with how far they are from the place of the original, how much further
// each of their rows is from the one before it, and their size.

// The views of the pages, in the order the player reads them, `rows` being how many attacks there are.
fn new_sheet_boards(settings, spread, pages, rows) {
    let room = [settings.sight[0] * (spread[0] - 1.0), settings.sight[1] * (spread[1] - 1.0)];
    // `first` tells the page each view starts with.
    let boards = #{ views: [], first: [], view: 0, hold: [1.0, 0.0], borg_hold: settings.borg_hold, is_wide: false };
    boards.views = views_below(settings, room[1], pages, rows);
    if !boards.views.is_empty() {
        boards.first = if boards.views.len() > 1 { [pages[0], pages[-1]] } else { [pages[0]] };
        boards.hold[1] = 1.0;
        return boards;
    }
    let beside = min(((room[0] + settings.spare) / settings.width).floor().to_int(), pages.len() - 1);
    if beside > 0 {
        // The borg stays in the middle of what the pages leave.
        boards.borg_hold = -settings.width * beside / room[0];
        boards.is_wide = true;
    }
    // Every page has a view it is the first one of, unless they are all seen at once.
    for start in 0..if beside + 1 < pages.len() { pages.len() } else { 1 } {
        let view = #{};
        for place in 0..=beside {
            let page = pages[(start + place) % pages.len()];
            let at = if beside > 0 && page == settings.rows.page { rows_apart(settings, rows) } else { new_board_place() };
            // The last one is where the original has its only one.
            at.x = settings.width * (place - beside);
            view[page] = at;
        }
        boards.views.push(view);
        boards.first.push(pages[start]);
    }
    boards
}

fn new_board_place() {
    #{ x: 0.0, y: 0.0, row: 0.0, size: 1.0 }
}

// The rows of the attacks beside another page: the first one is at the top, the last one at the bottom and the others
// between them, a row that is alone being in the middle.
fn rows_apart(settings, rows) {
    let at = new_board_place();
    let size = settings.pages[settings.rows.page];
    let column = settings.column;
    if rows > 1 {
        at.y = column.top - size.top;
        at.row = (column.bottom - column.top + size.top - size.bottom) / (rows - 1) - settings.rows.step;
    } else {
        at.y = (column.top + column.bottom - size.top - size.bottom) / 2.0;
    }
    at
}

// The views of a high picture, where the pages are one under the other, or none when there is no room for two of them.
// The last page has a view of its own, and is larger, when the others leave it no room.
fn views_below(settings, room, pages, rows) {
    let whole = pages_below(settings, room, pages, rows);
    if whole != () || pages.len() < 3 {
        return if whole == () { [] } else { [whole] };
    }
    let last = pages.pop();
    let first = pages_below(settings, room, pages, rows);
    if first == () {
        return [];
    }
    let alone = #{};
    alone[last] = new_board_place();
    alone[last].size = settings.large;
    alone[last].y = -(room + settings.pages[last].top + settings.pages[last].bottom) / 2.0;
    [first, alone]
}

// The pages one under the other, as far from each other as the first one is from the name of the borg, or nearer when
// there is less room. Nothing when they would touch.
fn pages_below(settings, room, pages, rows) {
    let lowest = -settings.sight[1] / 2.0 - room;
    let left = settings.pages[pages[0]].top - lowest;
    for page in pages {
        left -= page_height(settings, page, rows);
    }
    let margin = min(left / pages.len(), settings.margin.usual);
    if margin < settings.margin.least {
        return;
    }
    let view = #{};
    let top = settings.pages[pages[0]].top;
    for page in pages {
        view[page] = new_board_place();
        view[page].y = top - settings.pages[page].top;
        top -= page_height(settings, page, rows) + margin;
    }
    view
}

fn page_height(settings, page, rows) {
    let size = settings.pages[page];
    size.top - size.bottom - if page == settings.rows.page { settings.rows.step * (rows - 1) } else { 0.0 }
}

// Goes on by some views, and tells whether there is another one.
fn boards_turn(step) {
    let count = this.views.len();
    if count > 1 {
        this.view = (this.view + step + count) % count;
    }
    count > 1
}

// Goes to the view that starts with a page, or to one that has it.
fn boards_show(page) {
    let view = this.first.index_of(page);
    for (pages, index) in this.views {
        if view < 0 && page in pages {
            view = index;
        }
    }
    this.view = view;
}

// Where something of a row of a page goes in the view, the right side of the page and its middle staying where they are
// when it is larger. `unit` is how much of the original picture a unit of the place is.
fn boards_place(settings, name, at, place, row, unit) {
    let size = settings.pages[name];
    let steady = [settings.right / unit[0], (size.top + size.bottom) / 2.0 / unit[1]];
    [
        steady[0] + (place[0] - steady[0]) * at.size + at.x / unit[0],
        steady[1] + (place[1] - steady[1]) * at.size + (at.y + at.row * row) / unit[1],
    ]
}
