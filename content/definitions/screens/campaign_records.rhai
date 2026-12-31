// The records of the campaign the player has finished: two pages, then a last picture.

fn start(screen) {
    let values = screen.values;
    let layer = screen.layer();
    layer.look([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], values.field_of_view);
    layer.light_with(values.scene);
    layer.sorted = true;
    this.layer = layer;
    let campaign = screen.saved("campaign");
    this.records = if campaign == () { new_records() } else { campaign.records };
    this.clouds = new_story_clouds(screen, layer, values.scene);
    for part in values.backdrop.pieces {
        put(layer.held(values.backdrop.hold), values.scene, part.piece, part.place);
    }
    this.button = [];
    for piece in values.backdrop.button.pieces {
        this.button.push(put(layer.held(values.backdrop.button.hold), values.scene, piece, values.backdrop.button.place));
    }
    this.sums = new_records_sums(layer, values, this.records.records_sums(values.minute));
    this.list = new_records_list(layer, values, this.records, this.records.records_companion(values));
    this.sums.sums_show(values);
    this.list.list_show(values);
    this.tick = 0;
    this.state = "arriving";
    screen.fade_in([0.0, 0.0, 0.0], values.fade);
    screen.music(values.music);
}

fn update(screen) {
    let values = screen.values;
    this.show_backdrop(screen, values.backdrop);
    let accepts = screen.pressed("confirm") || screen.pressed("start");
    switch this.state {
        "arriving" => if !screen.is_fading {
            this.sums.page_go("arriving");
            this.state = "sums";
        },
        "sums" => if this.sums.sums_update(values) {
            this.list.list_open();
            this.state = "list";
        } else if this.sums.state == "there" && accepts {
            screen.sound(values.sounds.accept);
            this.sums.page_go("leaving");
        },
        "list" => this.update_list(screen, values, accepts),
        "end" => if this.end.end_update(screen, values) {
            end_campaign(screen, values);
            screen.fade_out([0.0, 0.0, 0.0], values.fade);
            this.state = "leaving";
        },
        "leaving" => if !screen.is_fading {
            screen.open(values.next, #{ skips_logos: true });
        },
    }
}

// Ends the campaign of the player, and saves it.
fn end_campaign(screen, values) {
    let campaign = screen.saved("campaign");
    if campaign == () {
        return;
    }
    campaign.campaign_end(screen.definitions("screens")[values.campaign].values.rules);
    screen.keep("campaign", campaign);
    screen.save();
}

fn show_backdrop(screen, settings) {
    this.tick += 1;
    this.clouds.clouds_update(screen);
    let look = this.tick / settings.button.ticks % this.button.len();
    for (button, index) in this.button {
        button.visible = index == look;
    }
}

fn update_list(screen, values, accepts) {
    if this.list.list_update(values) {
        this.sums.page_go("arriving");
        this.state = "sums";
        return;
    }
    if !this.list.list_is_still() {
        return;
    }
    if accepts {
        screen.sound(values.sounds.accept);
        this.list.page_go("gone");
        this.list.list_show(values);
        this.end = new_records_end(this.layer, values);
        this.state = "end";
    } else if screen.pressed("cancel") {
        screen.sound(values.sounds.cancel);
        this.list.page_go("leaving");
    } else if this.list.list_move(screen, values) {
        screen.sound(values.sounds.move);
    }
}
