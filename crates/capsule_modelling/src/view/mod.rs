//! Where a model is seen from, and where its places are on the screen.

mod bounds;
mod camera_place;
mod covered_area;
mod orbit_camera;
mod screen_place;
mod sight_ray;
mod silhouette;
mod view_side;
mod view_space;

pub use bounds::Bounds;
pub use camera_place::CameraPlace;
pub use orbit_camera::OrbitCamera;
pub use screen_place::ScreenPlace;
pub use sight_ray::SightRay;
pub use silhouette::silhouette;
pub use view_side::ViewSide;
pub use view_space::ViewSpace;
