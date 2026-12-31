use super::catalogue::ListRequest;
use super::code::CodeOutcome;
use super::document::ScriptPlace;
use super::panels::{BottomRequest, TabRequest, ToolBarRequest};

/// What the player asks in one of the parts of the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum EditorAction {
    /// Over the scripts.
    Bar(ToolBarRequest),
    /// In the list of the scripts.
    List(ListRequest),
    /// Among the scripts that are open.
    Tab(TabRequest),
    /// In the text.
    Code(CodeOutcome),
    /// Under the text.
    Bottom(BottomRequest),
    /// Write everything into the mod.
    SaveAll,
    /// Go to a place.
    Go(ScriptPlace),
}
