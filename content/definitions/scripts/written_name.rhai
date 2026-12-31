// The name of something the disc has no picture of. It goes where the picture of a name would be.
// In the functions that change it, `this` is the name.

// The settings give the `lettering`, the `size` of its letters and where the name starts from the picture.
fn new_written_name(layer, settings) {
    #{ layer: layer, settings: settings, text: "", actor: () }
}

// Writes another name. An empty one shows nothing.
fn name_write(text) {
    if text == this.text {
        return;
    }
    this.name_remove();
    this.text = text;
    if text != "" {
        this.actor = this.layer.letter(this.settings.lettering, text);
        this.actor.size = this.settings.size;
    }
}

fn name_remove() {
    if this.actor != () {
        this.layer.remove(this.actor);
    }
    this.actor = ();
    this.text = "";
}

// Takes the place of a picture, which is then hidden.
fn name_replace(picture) {
    let actor = this.actor;
    actor.place(picture.x + this.settings.start, picture.y, picture.z);
    actor.hold = picture.hold;
    actor.red = picture.red;
    actor.green = picture.green;
    actor.blue = picture.blue;
    actor.opacity = picture.opacity;
    actor.visible = picture.visible;
    picture.visible = false;
}
