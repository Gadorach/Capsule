/// What the modelling programs call the things a scene is made of, in the order of the scene.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SceneNames {
    /// The pieces.
    pub pieces: Vec<String>,
    /// The joints of the whole skeleton.
    pub joints: Vec<String>,
    /// The surfaces.
    pub surfaces: Vec<String>,
    /// The materials.
    pub materials: Vec<String>,
    /// The images.
    pub textures: Vec<String>,
}
