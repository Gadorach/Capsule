use crate::document::ModelDocument;
use crate::movement::KeyOwner;

/// Something a model is made of, with what it is seen under in its tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutlineNode {
    /// A part.
    Part(usize),
    /// A joint of a part.
    Joint {
        /// The part.
        part: usize,
        /// Its position in the part.
        joint: usize,
    },
    /// A surface.
    Surface(usize),
    /// The material of a surface.
    Material {
        /// The surface.
        surface: usize,
        /// The material.
        material: usize,
    },
    /// An image of the material of a surface.
    Texture {
        /// The surface.
        surface: usize,
        /// The first layer of the material that shows it.
        layer: usize,
        /// The image.
        texture: usize,
    },
}

impl OutlineNode {
    /// What the tree shows of something that a movement of a part changes, if the part has it.
    #[must_use]
    pub fn of_key_owner(owner: KeyOwner, document: &ModelDocument, part: usize) -> Option<Self> {
        match owner {
            KeyOwner::Joint(joint) => Some(Self::Joint { part, joint }),
            KeyOwner::Material(material) => {
                let mut surfaces = document.surfaces_of(part);
                let (surface, _) = surfaces.find(|(_, surface)| surface.material == material)?;
                Some(Self::Material { surface, material })
            }
        }
    }

    /// The part it is in, if the model has it.
    #[must_use]
    pub fn part(self, document: &ModelDocument) -> Option<usize> {
        match self {
            Self::Part(part) | Self::Joint { part, .. } => Some(part),
            Self::Surface(surface) | Self::Material { surface, .. } | Self::Texture { surface, .. } => {
                document.surfaces.get(surface).map(|surface| surface.part)
            }
        }
    }

    /// What it is once the materials have changed: the material that its surface has, or the image that it shows.
    ///
    /// An image that is not shown any more leaves its place to the material.
    pub(super) fn settled(self, document: &ModelDocument) -> Self {
        let (surface, wanted) = match self {
            Self::Material { surface, .. } => (surface, None),
            Self::Texture { surface, texture, .. } => (surface, Some(texture)),
            Self::Part(_) | Self::Joint { .. } | Self::Surface(_) => return self,
        };
        let Some(material) = document.surfaces.get(surface).map(|surface| surface.material) else {
            return self;
        };
        let mut images = document.images_of(material);
        let shown = images.find(|(_, texture)| Some(*texture) == wanted);
        shown.map_or(Self::Material { surface, material }, |(layer, texture)| {
            Self::Texture {
                surface,
                layer,
                texture,
            }
        })
    }

    /// What a movement of a part can change of it.
    #[must_use]
    pub fn key_owner(self, document: &ModelDocument, part: usize) -> Option<KeyOwner> {
        let (own, owner) = match self {
            Self::Joint { part, joint } => (part, KeyOwner::Joint(joint)),
            Self::Material { surface, .. } | Self::Texture { surface, .. } => {
                let surface = document.surfaces.get(surface)?;
                (surface.part, KeyOwner::Material(surface.material))
            }
            Self::Part(_) | Self::Surface(_) => return None,
        };
        (own == part).then_some(owner)
    }
}
