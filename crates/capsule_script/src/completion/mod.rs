//! What can be written at a place of a script, and what is already there.

mod call_help;
mod closeness;
mod completer;
mod dictionary;
mod known_value;
mod path_part;
mod script_path;
mod spot;
mod suggestion;

pub use call_help::CallHelp;
use closeness::Closeness;
pub use completer::Completer;
pub use dictionary::Dictionary;
use known_value::KnownValue;
use path_part::PathPart;
use script_path::ScriptPath;
pub use spot::{Spot, SpotPlace};
pub use suggestion::{Suggestion, SuggestionKind};
