use std::fmt;

use capsule_content::definition::PathSubject;

use super::{AskedView, CameraLook, SeenSubject};

/// Finds something a camera shows, or nothing once it is not there any more.
type FindSubject<'a> = Box<dyn Fn(PathSubject, Option<&AskedView>) -> Option<SeenSubject> + 'a>;

/// What a camera that has left its unit knows of the battle.
pub struct PathSight<'a> {
    /// Where the camera would be if it followed its unit.
    pub follow: CameraLook,
    /// Usual angle of a camera above what it looks at, in degrees.
    pub pitch: f32,
    /// Finds what it shows.
    pub find: FindSubject<'a>,
}

impl PathSight<'_> {
    /// Something the camera shows.
    pub fn subject(&self, subject: PathSubject, asked: Option<&AskedView>) -> Option<SeenSubject> {
        (self.find)(subject, asked)
    }
}

impl fmt::Debug for PathSight<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PathSight")
            .field("follow", &self.follow)
            .field("pitch", &self.pitch)
            .finish_non_exhaustive()
    }
}
