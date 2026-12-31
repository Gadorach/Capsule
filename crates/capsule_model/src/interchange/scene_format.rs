use std::path::Path;

/// A format that a scene is written in, as one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SceneFormat {
    /// glTF, in one piece when it is written, which keeps the most of what the game shows.
    #[default]
    Glb,
    /// FBX, which is binary when it is written, and has no mirrored image nor surface that is seen from behind.
    Fbx,
    /// The one of the game, which is written without the camera nor the lights.
    Arc,
}

impl SceneFormat {
    /// End of the names of the files.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Glb => "glb",
            Self::Fbx => "fbx",
            Self::Arc => "arc",
        }
    }

    /// Whether the colour of a material is told when an image gives it too.
    #[must_use]
    pub const fn has_colours_under_images(self) -> bool {
        match self {
            Self::Glb | Self::Arc => true,
            Self::Fbx => false,
        }
    }

    /// Whether all that the game knows of a material is told, and not only what the modelling programs show of it.
    #[must_use]
    pub const fn tells_whole_materials(self) -> bool {
        match self {
            Self::Arc => true,
            Self::Glb | Self::Fbx => false,
        }
    }

    /// The format of the file that has a path, whose name can say nothing of it.
    #[must_use]
    pub fn of_path(path: &Path) -> Self {
        let is = |format: Self| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(format.extension()))
        };
        let mut others = [Self::Fbx, Self::Arc].into_iter();
        others.find(|format| is(*format)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_the_format() {
        let format = |name: &str| SceneFormat::of_path(Path::new(name));
        assert_eq!(format("fox.FBX"), SceneFormat::Fbx);
        assert_eq!(format("fox.arc"), SceneFormat::Arc);
        assert_eq!(format("fox.glb"), SceneFormat::Glb);
        assert_eq!(format("fox"), SceneFormat::Glb);
    }
}
