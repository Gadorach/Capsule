use std::path::{Component, Path};

/// Whether the name of a file that comes from another computer stays in the folder it is given for, on every system.
#[must_use]
pub fn is_inside(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    !name.is_empty() && !name.contains(['\\', ':']) && parts.all(|part| matches!(part, Component::Normal(_)))
}
