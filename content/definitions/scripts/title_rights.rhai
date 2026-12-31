// The words around the logo of the title: a line in front of the camera, and a mark in the room.

fn add_rights(screen, room, rights) {
    let front = screen.layer();
    front.look([0, 0, 0], [0, 0, -1], rights.field_of_view);
    front.light_with("title");
    let line = front.actor("room", rights.line);
    line.place(rights.place[0], rights.place[1], rights.place[2]);
    line.turn_x = rights.turn;
    line.turn_y = 0;
    line.turn_z = 0;
    [line, room.actor("room", rights.mark)]
}
