use rhai::Dynamic;
use rhai::serde::from_dynamic;
use serde::Deserialize;

const EXPECTED: &str = "a table with the list of a music and the ticks of its fade";

/// Another music that a unit asks for.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicCall {
    /// Name of the list of music it is taken from.
    pub list: String,
    /// Ticks the current one takes to fade, then the new one to be fully heard.
    pub fade_ticks: u32,
}

impl MusicCall {
    /// The music a script asks for, if it asks for one.
    pub(crate) fn asked(value: &Dynamic) -> Result<Option<Self>, &'static str> {
        if value.is_unit() {
            return Ok(None);
        }
        from_dynamic(value).map(Some).map_err(|_| EXPECTED)
    }
}
