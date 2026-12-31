// The first page of the records: the sums of the campaign.
// In the functions that change it, `this` is the page.

fn new_records_sums(layer, values, sums) {
    let rows = [];
    for row in values.sums.rows {
        let parts = [];
        for (part, index) in row.pieces {
            let around = if index == 0 {
                layer.opened(values.sums.seam)
            } else if part.place[0] < 0.0 {
                layer.held([-1.0, 0.0])
            } else {
                layer.held([1.0, 0.0])
            };
            parts.push(#{ actor: put(around, values.scene, part.piece, part.place), y: part.place[1], shows: true });
        }
        for number in row.numbers {
            number.place = values.sums.places[number.tells];
            let digits = page_digits(layer.held([1.0, 0.0]), values, number, values.sums.gap, values.sums.depth);
            page_number(digits, sums[number.tells]);
            for digit in digits {
                parts.push(#{ actor: digit, y: number.place[1], shows: digit.visible });
            }
        }
        rows.push(parts);
    }
    #{ layer: layer, rows: rows, state: "gone", tick: 0 }
}

// Goes on by a tick, and tells whether the page is gone.
fn sums_update(values) {
    this.tick += 1;
    this.sums_show(values);
    if this.tick < this.rows.len() * values.sums.step + values.slide {
        return false;
    }
    if this.state == "arriving" {
        this.state = "there";
    }
    this.state == "leaving"
}

fn sums_show(values) {
    let settings = values.sums;
    for (row, index) in this.rows {
        let share = page_share(this.state, this.tick, (index + 1) * settings.step, values.slide);
        // It goes outside a picture of any height.
        let far = settings.far * this.layer.spread[1];
        let way = if this.state == "arriving" { -far } else { far };
        for part in row {
            part.actor.visible = share != () && part.shows;
            if share != () {
                part.actor.y = part.y + way * share;
            }
        }
    }
}
