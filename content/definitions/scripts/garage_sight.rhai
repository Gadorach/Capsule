// How the desk is seen: the box and the hand by a camera that comes nearer in a high picture, until the box goes from the
// title to the buttons, and the ring as the original shows it, at the bottom of the picture.
// In these functions, `this` is the garage, or what sees the desk for those named `sight`.

// Finds how the picture of now shows the desk, and brings the cameras there when it has changed.
fn desk_look(screen) {
    let desk = screen.values.desk;
    let spread = screen.spread;
    if "sight" in this && this.sight.spread == spread {
        return;
    }
    this.sight = new_desk_sight(desk, spread);
    // The ring as the original sees it, which is lower in a high picture and further to the right in a wide one.
    let half = tan((desk.field_of_view / 2.0).to_radians());
    this.ring_sight = #{ eye: desk.eye, zoom: 1.0, aside: half * desk.aspect_ratio * (spread[0] - 1.0), drop: half * (spread[1] - 1.0) };
    // The box is seen from the middle of a wide picture, where its left side stays next to the one of the picture.
    this.sight.shift = this.ring_sight.aside * this.view.view_depth(screen.values.hand.near.hand);
    this.sight.eye[0] += this.sight.shift;
    this.sight.focus[0] += this.sight.shift;
    this.room = this.desk_room(screen.values.ring.place[2]);
    if this.sight.is_near {
        this.box_z = screen.values.hand.back.box;
    }
    if "hand_layer" in this {
        for layer in [this.wall_layer, this.box_layer, this.hand_layer] {
            layer.look(this.sight.eye, this.sight.focus, this.sight.field_of_view);
        }
    }
}

// The camera of the box: the one of the original, or one that is as near as the box allows in a high picture.
fn new_desk_sight(desk, spread) {
    let near = desk.near;
    let view = new_view(desk);
    let height = desk.eye[1];
    let half = tan((desk.field_of_view / 2.0).to_radians()) * desk.aspect_ratio;
    let high = spread[1] / desk.aspect_ratio;
    let above = (high - near.title) * half;
    let below = (high - near.buttons) * half;
    // The share of the picture of the original for which the sides of the box are at both heights.
    let slope = -view.sine / view.cosine;
    let deep = (near.sides[1] - near.sides[0]) / height;
    let square = deep * above * below;
    let line = (above + below) * (1.0 + slope * slope) - deep * slope * (below - above);
    let share = (sqrt(line * line + 4.0 * square * deep * slope * slope) - line) / (2.0 * square);
    if share >= 1.0 {
        return #{ spread: spread, is_near: false, zoom: 1.0, aside: 0.0, drop: 0.0, eye: desk.eye, focus: desk.focus, field_of_view: desk.field_of_view };
    }
    let rise = above * share;
    let eye = [
        near.left * (1.0 - share),
        height,
        near.sides[0] + height * (1.0 + rise * slope) / (slope - rise),
    ];
    let way = [desk.focus[0] - desk.eye[0], desk.focus[1] - desk.eye[1], desk.focus[2] - desk.eye[2]];
    #{
        spread: spread,
        is_near: true,
        zoom: 1.0 / share,
        aside: 0.0,
        drop: 0.0,
        eye: eye,
        focus: [eye[0] + way[0], eye[1] + way[1], eye[2] + way[2]],
        field_of_view: 2.0 * atan(half / desk.aspect_ratio * share).to_degrees(),
    }
}

// A layer that shows the desk as the original does.
fn desk_layer(screen) {
    let desk = screen.values.desk;
    let layer = screen.layer();
    layer.look(desk.eye, desk.focus, desk.field_of_view);
    layer.light_with("deck");
    layer.has_haze = false;
    layer
}

// A layer that shows it as the box is seen.
fn desk_near_layer(screen) {
    let layer = desk_layer(screen);
    layer.look(this.sight.eye, this.sight.focus, this.sight.field_of_view);
    layer
}

// How far apart on the desk are the places the box and the ring show at the same place of a wide picture.
fn desk_room(z) {
    this.sight.shift + this.ring_sight.aside * this.view.view_depth(z)
}

// Where the camera of the box shows what the original has at some distance from the left side.
fn desk_across(screen, x) {
    let left = screen.values.desk.near.left;
    left + (x - left) / this.sight.zoom
}

// The place of the desk that one sees where another one, which is `this`, sees a place.
fn sight_goes_to(view, other, place) {
    let height = this.eye[1];
    let far = this.eye[2] - place[1];
    let depth = far * view.cosine - height * view.sine;
    let across = ((place[0] - this.eye[0]) / depth * this.zoom + this.aside - other.aside) / other.zoom;
    let up = ((far * -view.sine - height * view.cosine) / depth * this.zoom - this.drop + other.drop) / other.zoom;
    let height = other.eye[1];
    let far = height * (view.cosine - up * view.sine) / (-view.sine - up * view.cosine);
    [other.eye[0] + across * (far * view.cosine - height * view.sine), other.eye[2] - far]
}

// What puts things in front of the camera of the desk.
fn new_view(desk) {
    let pitch = atan(desk.focus[1] - desk.eye[1], desk.eye[2] - desk.focus[2]);
    #{ eye: desk.eye, pitch: pitch.to_degrees(), sine: sin(pitch), cosine: cos(pitch) }
}

// How deep in the picture the desk is at a place, `this` being the camera.
fn view_depth(z) {
    (this.eye[2] - z) * this.cosine - this.eye[1] * this.sine
}

// Puts a part of something at a place that is counted from the camera, which `this` tells.
fn place_before(actor, place, part) {
    let y = place[1] + part[1];
    let z = place[2] + part[2];
    actor.place(
        this.eye[0] + place[0] + part[0],
        this.eye[1] + y * this.cosine - z * this.sine,
        this.eye[2] + y * this.sine + z * this.cosine,
    );
    actor.turn_x = this.pitch;
}
