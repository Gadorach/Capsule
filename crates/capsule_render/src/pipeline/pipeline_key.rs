use capsule_model::material::{BlendMode, DepthTest, Material};
use capsule_model::mesh::FaceCulling;

/// What makes two surfaces need different pipelines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PipelineKey {
    pub(crate) blend: BlendMode,
    pub(crate) culling: FaceCulling,
    pub(crate) depth_test: DepthTest,
    pub(crate) writes_depth: bool,
}

/// How the depths are used. A surface that is drawn whatever they are, or behind them, leaves them as they are.
const DEPTH_USES: [(DepthTest, bool); 4] = [
    (DepthTest::InFront, true),
    (DepthTest::InFront, false),
    (DepthTest::Behind, false),
    (DepthTest::Anywhere, false),
];

impl PipelineKey {
    /// The way to draw a surface of a material, whose meshes leave a side out unless the material says otherwise.
    pub(crate) fn new(material: &Material, culling: FaceCulling) -> Self {
        Self {
            blend: material.blend,
            culling: material.culling.unwrap_or(culling),
            depth_test: material.depth_test,
            writes_depth: material.writes_depth && material.depth_test == DepthTest::InFront,
        }
    }

    /// Every combination.
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        let cullings = [FaceCulling::None, FaceCulling::Front, FaceCulling::Back];
        BlendMode::ALL.into_iter().flat_map(move |blend| {
            cullings.into_iter().flat_map(move |culling| {
                DEPTH_USES.map(|(depth_test, writes_depth)| Self {
                    blend,
                    culling,
                    depth_test,
                    writes_depth,
                })
            })
        })
    }
}
