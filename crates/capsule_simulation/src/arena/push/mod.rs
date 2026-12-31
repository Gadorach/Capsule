//! How the stage keeps the bodies out of its walls and of its ceilings.

mod pushed_sphere;
mod stage_contact;
mod stage_sphere;

use pushed_sphere::PushedSphere;
pub(crate) use stage_contact::StageContact;
pub(crate) use stage_sphere::StageSphere;
