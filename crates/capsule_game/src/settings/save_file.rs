use std::path::PathBuf;

use capsule_screen::saved::SavedData;

use super::SettingsError;
use super::text_file::{read_file, write_file};

/// JSON file of what the player keeps from the screens, whose scripts can keep nothing under a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFile {
    path: PathBuf,
}

impl SaveFile {
    /// The given file, which may not exist yet.
    pub(super) const fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Reads the data, which are empty before the first save.
    ///
    /// # Errors
    /// Fails when the file is unreadable or not valid.
    pub fn read(&self) -> Result<SavedData, SettingsError> {
        let Some(text) = read_file(&self.path)? else {
            return Ok(SavedData::default());
        };
        serde_json::from_str(&text).map_err(|source| SettingsError::InvalidSave {
            path: self.path.clone(),
            source,
        })
    }

    /// Writes the data.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn write(&self, data: &SavedData) -> Result<(), SettingsError> {
        let text = serde_json::to_string_pretty(data).map_err(SettingsError::SaveText)?;
        write_file(&self.path, &text)
    }
}

#[cfg(test)]
mod tests {
    use rhai::{Dynamic, Map};

    use super::*;

    #[test]
    fn what_has_no_value_is_kept() {
        let path = std::env::temp_dir().join(format!("capsule_save_{}.json", std::process::id()));
        let campaign: Map = [
            ("name", Dynamic::UNIT),
            ("battles", 3_i64.into()),
            ("share", 1.0_f32.into()),
        ]
        .map(|(name, value)| (name.into(), value))
        .into();
        let data = SavedData::default();
        data.set("campaign".to_owned(), campaign.into());
        let file = SaveFile::new(path.clone());
        file.write(&data).unwrap();
        let campaign = file.read().unwrap().get("campaign").unwrap().cast::<Map>();
        std::fs::remove_file(path).unwrap();
        assert!(campaign["name"].is_unit());
        assert_eq!(campaign["battles"].as_int(), Ok(3));
        assert_eq!(campaign["share"].as_float(), Ok(1.0));
    }
}
