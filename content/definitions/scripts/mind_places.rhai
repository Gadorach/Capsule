// Where a unit the machine plays goes, and what is on its way.
// In the functions that change it, `this` is the mind.

fn choose_destination() {
    let goal = if this.goal_id == () { () } else { this.world.unit(this.goal_id) };
    let engagement = this.engagement;
    if this.is_besieging() {
        this.go_to_siege();
        return;
    }
    if this.holds_its_place() || engagement == "wait" || engagement == "guard" && goal == () {
        this.destination = this.start_place;
    } else if engagement == "guard" {
        let place = this.beside(this.start_place, goal.position, this.values.places.guard);
        place.y = this.start_place.y;
        this.settle(place, goal);
    } else if engagement == "escort" {
        this.go_with_friend();
    } else if goal == () {
        this.wander();
    } else {
        this.go_around(goal);
    }
    this.destination = this.world.inside(this.destination);
    // Measure the route we just chose, after floor and boundary adjustments.
    // Timing the previous route gives a whole wave the same short timeout.
    this.time_walk();
}

// A place at the distance its borg fights from, in a direction drawn from the one it is in.
fn go_around(goal) {
    if this.is_riding || this.own("goes_straight", false) {
        this.settle(goal.position, goal);
        return;
    }
    let side = this.pick_direction(this.places);
    if this.goes_behind {
        side += this.pick_direction("places_behind");
    }
    let way = goal.position.heading_to(this.me.position) + side;
    this.settle(goal.position.in_direction(way, this.borg.tactics.distance), goal);
}

// A place near the marked unit of its team, on the side it is in.
fn go_with_friend() {
    let friend = ();
    for unit in this.world.units {
        if friend == () && unit.team == this.me.team && unit.is_marked {
            friend = unit;
        }
    }
    if friend == () {
        this.wander();
        return;
    }
    this.settle(this.beside(friend.position, this.me.position, this.values.places.escort), friend);
}

fn wander() {
    let places = this.values.places;
    let way = this.luck.draw(places.wander_directions) * 360.0 / places.wander_directions;
    this.settle(this.me.position.in_direction(way, places.wander), this.me);
}

// A place at a distance from another one, more or less on the side of a third one.
fn beside(place, other, distance) {
    let places = this.values.places;
    let side = places.side_first + this.luck.draw(places.side_count) * places.side_step;
    place.in_direction(place.heading_to(other) + side, distance)
}

// Goes to a place near a unit once it is put on the floor, on the same side of the walls as that unit.
fn settle(place, near) {
    let world = this.world;
    let ceiling = world.ceiling(place, place.y);
    let room = ceiling - (near.y + near.height);
    place.y = world.floor(place, room);
    if ceiling != world.top {
        let obstacle = world.crossing(place, near.position);
        if obstacle != () && obstacle.surface == "wall" {
            place = obstacle.place;
            place.y = world.floor(place, world.top);
        }
    }
    if this.me.y >= world.ceiling(place, place.y) {
        this.destination = place;
        this.find_clear_place(place);
        return;
    }
    if !world.is_inside(place) {
        place = world.inside(place);
        place.y = world.floor(place, room);
    }
    // If a unit or an obstacle stands there, the place is on top of it.
    let above = place.raised(this.values.places.above);
    for unit in world.units {
        if unit.id != this.me.id && unit.crosses(above, place) {
            place.y = max(place.y, unit.y + unit.height);
        }
    }
    place.y = world.top_over(place, this.values.places.above);
    this.destination = place;
}

// Ticks the unit walks before it chooses another place.
fn time_walk() {
    let places = this.values.places;
    let speed = this.borg.movement.run.speed;
    // The borgs that do not run are given the longest time.
    let ticks = if speed > 0.0 {
        (this.me.position.distance(this.destination) / speed).to_int() * 2
    } else {
        places.longest_walk
    };
    this.walk_ticks = min(max(ticks, places.shortest_walk), places.longest_walk);
}

// Goes to a place around it without any ceiling, that can be seen from a place, the nearest to where it goes.
fn find_clear_place(from) {
    let world = this.world;
    let places = this.values.places;
    let me = this.me;
    let floor = world.floor(from, me.height);
    let eyes = from.raised(places.clear_height);
    let found = ();
    let least = 0.0;
    for circle in 1..=places.clear_circles {
        for side in directions() {
            let place = me.position.in_direction(me.facing + side, places.clear_step * circle);
            place.y = floor;
            if this.has_ceiling(place) {
                continue;
            }
            floor = world.floor(place, me.height);
            place.y = floor;
            if world.wall_between(eyes, place.raised(places.clear_height)) != () || !world.is_inside(place) {
                continue;
            }
            let distance = this.destination.distance(place);
            if found == () || distance < least {
                found = place;
                least = distance;
            }
        }
        if found != () {
            this.destination = found;
            this.time_walk();
            return;
        }
    }
}

// Goes to the highest place around the top of a climb that has failed, on the side of its destination.
fn find_landing_place() {
    let world = this.world;
    let places = this.values.places;
    let top = this.climb.top;
    let wanted = top.heading_to(this.destination);
    let found = ();
    let least = places.landing_drop;
    let sides = directions();
    for circle in 1..=places.landing_circles {
        let left = [];
        for side in sides {
            let place = top.in_direction(this.me.facing + side, places.landing_step * circle);
            place.y = world.top - places.landing_under_top;
            place.y = world.floor(place, 0.0);
            let drop = top.y - place.y;
            if drop <= 0.0 || drop >= least {
                left.push(side);
            } else if world.is_inside(place) && abs(angle_between(wanted, top.heading_to(place))) <= places.landing_side {
                left.push(side);
                found = place;
                least = drop;
            }
        }
        sides = left;
    }
    if found == () {
        this.walk_ticks = 0;
        return;
    }
    this.destination = found;
    this.time_walk();
    this.landing_ticks = min(places.landing_ticks, this.walk_ticks);
}

// What is on the way to its destination: "nothing", an "obstacle" to jump over, or one under a "ceiling".
fn way_ahead() {
    let world = this.world;
    let me = this.me;
    let to = this.destination;
    let centre = me.centre;
    to.y = centre.y;
    let obstacle = world.crossing(centre, centre.towards(to, me.height));
    if obstacle != () && obstacle.surface != "ceiling" {
        return if this.has_ceiling(me.position) { "ceiling" } else { "obstacle" };
    }
    let is_small = me.height < this.values.walk.path_small;
    let rays = if is_small { this.values.walk.path_small_rays } else { this.values.walk.path_rays };
    let rise = if is_small { this.values.walk.path_small } else { me.height } / rays;
    let from = me.position;
    to.y = from.y;
    to = from.towards(to, me.height);
    if world.has_wall_over(from.raised(rise), to.raised(rise), rise, rays) { "obstacle" } else { "nothing" }
}

// Whether there is a ceiling over a place, or close to it.
fn has_ceiling(place) {
    let world = this.world;
    let distance = this.me.height / 2.0;
    for way in [0.0, 90.0, 180.0, 270.0] {
        if world.ceiling(place.in_direction(way, distance), place.y) != world.top {
            return true;
        }
    }
    false
}

// Whether the unit has enough room above it to leave the ground.
fn has_room() {
    let me = this.me;
    me.y + this.values.walk.room * me.height <= this.world.ceiling(me.position, me.y + me.height)
}

fn is_near_destination(distance) {
    this.me.position.flat_distance(this.destination) <= distance
}

// Height of the feet over the floor.
fn height_over_floor() {
    let me = this.me;
    me.feet.y - this.world.floor(me.position, me.height)
}

// Directions a search goes through, from the back.
fn directions() {
    [-180.0, 135.0, -135.0, 90.0, -90.0, 45.0, -45.0, 0.0]
}
