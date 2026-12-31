use std::error::Error;

use anyhow::Chain;

/// What an error says, followed by its causes.
pub fn causes(error: &(dyn Error + 'static)) -> String {
    Chain::new(error)
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::settings::SettingsError;

    #[test]
    fn an_error_is_told_with_its_causes() {
        let error = SettingsError::Unwritable {
            path: "save.json".into(),
            source: io::Error::other("the disk is full"),
        };
        let told = causes(&error);
        assert!(told.ends_with(": the disk is full"), "{told}");
        assert!(told.contains("save.json"), "{told}");
    }
}
