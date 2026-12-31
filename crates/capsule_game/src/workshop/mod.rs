//! The window of the editors, which are kept while the player goes from one to another.

mod departure;
mod editor_place;
mod editor_strip;
mod editor_tab;
#[expect(clippy::module_inception, reason = "the type the module is about")]
mod workshop;
mod workshop_request;
mod workshop_view;

use departure::Departure;
pub use editor_place::EditorPlace;
use editor_strip::{EditorStrip, StripRequest};
pub use editor_tab::EditorTab;
pub use workshop::Workshop;
pub use workshop_request::WorkshopRequest;
pub use workshop_view::WorkshopView;
