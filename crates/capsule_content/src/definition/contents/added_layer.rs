use serde::{Deserialize, Serialize};

use super::LayerView;
use crate::asset::AssetReference;

/// A layer of a screen that its script does not make.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AddedLayer {
    /// Its rank among the layers of the script, which are at 0, 1 and so on, or nothing to be over all of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<f32>,
    /// Where it is seen from.
    pub view: LayerView,
    /// The scene its lights come from, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lights: Option<AssetReference>,
}
