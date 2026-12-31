use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{EndView, RoleView};

/// How the camera follows a borg.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorgCamera {
    /// Height of the point the camera looks at.
    pub height: f32,
    /// Nearest the camera comes.
    pub minimum_distance: f32,
    /// Farthest the camera stays.
    pub maximum_distance: f32,
    /// Lowest place of the target above the middle of the view, in degrees.
    pub lowest_target: f32,
    /// Highest place of the target above the middle of the view, in degrees.
    pub highest_target: f32,
    /// How the borg is shown once the battle is over.
    #[serde(default)]
    pub end: EndView,
}

impl BorgCamera {
    /// How it follows the borg during a role, `views` being those of some roles by what these begin with.
    #[must_use]
    pub fn during(self, role: &str, views: &BTreeMap<String, RoleView>) -> Self {
        let view = views.iter().find(|(roles, _)| role.starts_with(roles.as_str()));
        view.map_or(self, |(_, view)| Self {
            height: view.height,
            minimum_distance: view.minimum_distance,
            maximum_distance: view.maximum_distance,
            ..self
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_roles_are_seen_from_another_place() {
        let camera = BorgCamera {
            height: 600.0,
            minimum_distance: 1400.0,
            maximum_distance: 1500.0,
            lowest_target: 5.0,
            highest_target: 12.0,
            end: EndView::default(),
        };
        let far = RoleView {
            height: 1000.0,
            minimum_distance: 2800.0,
            maximum_distance: 3000.0,
        };
        let views = BTreeMap::from([("special".to_owned(), far)]);
        let seen = camera.during("special_in_air", &views);
        assert_eq!((seen.height, seen.maximum_distance), (1000.0, 3000.0));
        assert_eq!(seen.lowest_target, camera.lowest_target);
        assert_eq!(camera.during("shot", &views), camera);
    }
}
