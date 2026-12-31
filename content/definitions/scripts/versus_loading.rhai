// The page of the versus where the players load their files.
// In these functions, `this` is the whole screen.

fn loading_update(screen, values) {
    let page = values.loading;
    switch this.step {
        "arriving" => {
            this.pages.loading.is_there = true;
            this.jumps = false;
            if this.room.room_goes_to(page.frames[0]) {
                this.page_opens("loading");
            }
        }
        "choosing" => this.loading_choose(screen, values),
        "reading" => {
            this.room.room_goes_to(this.loading_frame(page));
            if this.waited() {
                this.loading_read(screen, values);
            }
        }
        "read" => {
            this.room.room_goes_to(this.loading_frame(page));
            if this.waited() {
                this.step = "choosing";
            }
        }
        "leaving" => if this.waited() {
            this.page_goes("loading", "joining");
        },
    }
}

fn loading_choose(screen, values) {
    let page = values.loading;
    let sounds = values.sounds;
    if this.any_pressed("cancel") {
        screen.sound(sounds.cancel);
        this.ask_to_leave("choosing", this.ports);
    } else if this.any_pressed("confirm") {
        if this.loading_next(screen, values) == () {
            screen.sound(sounds.refuse);
            return;
        }
        screen.sound(sounds.accept);
        this.is_loading = true;
        this.card.versus_card_starts();
        this.waits("reading", page.before);
    } else if this.any_pressed("start") {
        screen.sound(sounds.accept);
        this.page_accepts("loading");
        this.waits("leaving", page.leaving);
    }
}

// The camera goes nearer to the room with the number of files.
fn loading_frame(page) {
    page.frames[min(this.files.len() / page.files_by_frame, page.frames.len() - 1)]
}

// The first file that is kept and not loaded yet, or nothing.
fn loading_next(screen, values) {
    let loaded = this.setup.files;
    values.files.find(|number| !(number in loaded) && brought_campaign(screen, number) != ())
}

fn loading_read(screen, values) {
    let page = values.loading;
    let number = this.loading_next(screen, values);
    let file = brought_file(screen, brought_campaign(screen, number));
    this.setup.files.push(number);
    this.files.push(file);
    if file.name != () {
        this.remember_name(file.name, values.most_names);
    }
    this.is_loading = false;
    if this.files.len() < values.most_files {
        this.waits("read", page.after);
    } else {
        this.page_accepts("loading");
        this.waits("leaving", page.after);
    }
}

// The newest names come first, each of them once.
fn remember_name(name, most) {
    let names = this.setup.names;
    if name in names {
        return;
    }
    names.insert(0, name);
    names.truncate(most);
    this.setup.names = names;
}

// The card that goes away while a file is loaded.
fn new_versus_card(layer, settings) {
    let actor = put_plain(layer, settings.scene, settings.piece, [0.0, 0.0, 0.0]);
    actor.release();
    actor.play(0);
    actor.speed = 0.0;
    actor.visible = false;
    #{ settings: settings, actor: actor, frame: () }
}

fn versus_card_starts() {
    this.frame = 0;
}

fn versus_card_draw(is_loading) {
    if this.frame != () {
        let end = if is_loading { this.settings.waiting } else { this.settings.end };
        this.frame = min(this.frame + 1, max(end, this.frame));
        if this.frame >= this.settings.end {
            this.frame = ();
        }
    }
    this.actor.visible = this.frame != ();
    if this.frame != () {
        this.actor.frame = this.frame;
    }
}
