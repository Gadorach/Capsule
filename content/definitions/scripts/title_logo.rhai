// The logo that lies on the desk of the main menu.

// Adds one of its pieces where it lies.
fn put_logo(layer, logo, piece) {
    let actor = layer.actor(logo.scene, piece);
    actor.place(
        logo.place[0] + actor.x * logo.size,
        logo.place[1] + actor.y * logo.size,
        logo.place[2] + actor.z * logo.size
    );
    actor.size = logo.size;
    actor
}
