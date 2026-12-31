// The shadows of the feet of a figure on something flat, as in the battles.
// In the functions that change them, `this` is the list of the shadows.

// `settings` says which rules they follow, how high the floor is, its first and last corners along X and Z, and which way
// the light goes, as an angle around Y.
fn new_figure_shadows(screen, layer, borg, settings) {
    let rules = screen.definitions("rules")[settings.rules].shadows;
    let borg = screen.definitions("borgs")[borg];
    let shadows = [];
    for shadow in borg.shadows {
        let shape = rules.shapes[shadow.shape];
        let corner = shape.part.corner;
        let pixels = shape.part.size;
        let actor = layer.picture(#{ scene: rules.picture, piece: 0 }, [corner[0], corner[1], pixels[0], pixels[1]]);
        actor.visible = false;
        let size = borg.body.bulk * shadow.size;
        shadows.push(#{
            actor: actor,
            joint: shadow.joint,
            floor: settings.floor,
            first: settings.corners[0],
            last: settings.corners[1],
            turn: settings.turn,
            opacity: rules.opacity,
            // How high above the floor its joint is when it goes away.
            height: rules.height * borg.body.bulk,
            lift: rules.lift * borg.body.bulk,
            // Where the upper left corner of the picture is, along the way of the light then across it.
            corner: [shape.low[0] * size, shape.high[1] * size],
            stretch: [
                (shape.high[0] - shape.low[0]) * size / pixels[0],
                (shape.high[1] - shape.low[1]) * size / pixels[1],
            ],
        });
    }
    shadows
}

fn figure_shadows_follow(figure) {
    for shadow in this {
        let actor = shadow.actor;
        actor.follow(figure, figure.joint_in_slot(shadow.joint));
        let share = (actor.y - shadow.floor) / shadow.height;
        actor.opacity = shadow.opacity * (1.0 - share * share);
        let is_over = actor.x >= shadow.first[0] && actor.x <= shadow.last[0]
            && actor.z >= shadow.first[1] && actor.z <= shadow.last[1];
        actor.visible = figure.visible && is_over && actor.opacity > 0.0;
        let turn = shadow.turn * PI() / 180.0;
        let along = shadow.corner[0];
        let across = shadow.corner[1];
        actor.x += cos(turn) * along - sin(turn) * across;
        actor.y = shadow.floor + shadow.lift;
        actor.z -= sin(turn) * along + cos(turn) * across;
        actor.turn_x = -90.0;
        actor.turn_y = shadow.turn;
        actor.turn_z = 0.0;
        actor.width = shadow.stretch[0];
        actor.height = shadow.stretch[1];
        actor.depth = 1.0;
    }
}
