//! What is around the view of the model.

mod bar_room;
mod bar_width;
mod image_panel;
mod movement_label;
mod node_labels;
mod operation_panel;
mod outline_panel;
mod properties;
mod timeline;
mod tool_bar;
mod tool_bar_request;
mod weights_panel;
mod work_bar;

use bar_room::BarRoom;
use bar_width::BarWidth;
pub use image_panel::ImagePanel;
pub use movement_label::MovementLabel;
pub use node_labels::NodeLabels;
pub use operation_panel::OperationPanel;
pub use outline_panel::OutlinePanel;
pub use properties::PropertiesPanel;
pub use timeline::TimelinePanel;
pub use tool_bar::ToolBar;
pub use tool_bar_request::ToolBarRequest;
pub use weights_panel::WeightsPanel;
pub use work_bar::WorkBar;
