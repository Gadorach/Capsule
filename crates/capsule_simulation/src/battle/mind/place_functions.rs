use glam::{Vec3, Vec3Swizzles};
use rhai::{Engine, FLOAT};

use crate::angle::Heading;

/// Lets the scripts use places, which are also ways from a place to another.
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Vec3>("Place")
        .register_fn("place", |x: FLOAT, y: FLOAT, z: FLOAT| Vec3::new(x, y, z))
        .register_get_set("x", |place: &mut Vec3| place.x, |place: &mut Vec3, x| place.x = x)
        .register_get_set("y", |place: &mut Vec3| place.y, |place: &mut Vec3, y| place.y = y)
        .register_get_set("z", |place: &mut Vec3| place.z, |place: &mut Vec3, z| place.z = z)
        .register_fn("+", |first: Vec3, second: Vec3| first + second)
        .register_fn("-", |first: Vec3, second: Vec3| first - second)
        .register_fn("length", |way: &mut Vec3| way.length())
        .register_fn("raised", |place: &mut Vec3, height: FLOAT| {
            *place + Vec3::Y * height
        })
        .register_fn("beyond", beyond)
        .register_fn("towards", towards)
        .register_fn("distance", |from: &mut Vec3, to: Vec3| from.distance(to))
        .register_fn("flat_distance", |from: &mut Vec3, to: Vec3| {
            from.xz().distance(to.xz())
        })
        .register_fn("heading_to", |from: &mut Vec3, to: Vec3| {
            Heading::of(to.xz() - from.xz()).degrees()
        })
        .register_fn(
            "in_direction",
            |place: &mut Vec3, heading: FLOAT, distance: FLOAT| {
                *place + Heading::from_degrees(heading).vector() * distance
            },
        );
}

/// The place at `distance` on the way from a place to another, never beyond the end.
fn towards(from: &mut Vec3, to: Vec3, distance: FLOAT) -> Vec3 {
    beyond(from, to, distance.min(from.distance(to)))
}

/// The place at `distance` on the way from a place to another, even after the end.
fn beyond(from: &mut Vec3, to: Vec3, distance: FLOAT) -> Vec3 {
    *from + (to - *from).normalize_or_zero() * distance
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(script: &str) -> Vec3 {
        let mut engine = capsule_script::engine::portable_engine();
        register(&mut engine);
        engine.eval(script).expect("a valid script")
    }

    #[test]
    fn a_direction_leads_to_a_place() {
        let place = eval("place(10.0, 5.0, 0.0).in_direction(90.0, 100.0)");
        assert!(place.abs_diff_eq(Vec3::new(110.0, 5.0, 0.0), 1e-3), "{place}");
        let heading = eval("place(place(0.0, 0.0, 0.0).heading_to(place(-4.0, 9.0, 0.0)), 0.0, 0.0)");
        assert_eq!(heading.x, -90.0);
    }

    #[test]
    fn a_way_stops_at_its_end() {
        let start = "place(0.0, 0.0, 0.0)";
        let end = "place(0.0, 0.0, 50.0)";
        assert_eq!(eval(&format!("{start}.towards({end}, 20.0)")).z, 20.0);
        assert_eq!(eval(&format!("{start}.towards({end}, 80.0)")).z, 50.0);
        assert_eq!(eval(&format!("{start}.beyond({end}, 80.0)")).z, 80.0);
    }
}
