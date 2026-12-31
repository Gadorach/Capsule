use serde::de::{DeserializeOwned, Error as _};
use thiserror::Error;
use toml::{Table, Value};

/// A table has a missing, unknown or wrong field.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("at `{field}`")]
pub struct FieldError {
    /// Path of the field.
    pub field: String,
    /// The failure.
    #[source]
    pub source: toml::de::Error,
}

impl From<FieldError> for toml::de::Error {
    fn from(error: FieldError) -> Self {
        Self::custom(format!("{error}: {}", error.source))
    }
}

/// Reads what a table describes.
///
/// Every file is read through this, so that the many types of the definitions are only compiled for one kind of reader.
///
/// # Errors
/// Fails when the table has a missing, unknown or wrong field.
pub fn typed_table<T: DeserializeOwned>(table: Table) -> Result<T, FieldError> {
    serde_path_to_error::deserialize(Value::Table(table)).map_err(|error| FieldError {
        field: error.path().to_string(),
        source: error.into_inner(),
    })
}

/// Reads what the text of a table describes.
///
/// # Errors
/// Fails when the text is not a table, or when it has a missing, unknown or wrong field.
pub fn typed_text<T: DeserializeOwned>(text: &str) -> Result<T, toml::de::Error> {
    Ok(typed_table(toml::from_str(text)?)?)
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(untagged)]
    enum Speed {
        Usual(f32),
        Named(String),
    }

    #[derive(Debug, PartialEq, Deserialize)]
    struct Wheel {
        size: f32,
        speed: Option<Speed>,
    }

    #[derive(Debug, PartialEq, Deserialize)]
    struct Machine {
        wheels: Vec<Wheel>,
        #[serde(flatten)]
        spare: Wheel,
    }

    #[test]
    fn every_kind_of_field_is_read() {
        let text = "size = 3\nspeed = 'fast'\nwheels = [{ size = 1.5, speed = 2 }, { size = 2 }]";
        let wheel = |size, speed| Wheel { size, speed };
        let expected = Machine {
            wheels: vec![wheel(1.5, Some(Speed::Usual(2.0))), wheel(2.0, None)],
            spare: wheel(3.0, Some(Speed::Named("fast".to_owned()))),
        };
        assert_eq!(typed_text(text), Ok(expected));
    }

    #[test]
    fn a_wrong_field_is_named() {
        let table =
            toml::from_str("size = 1.0\nwheels = [{ size = 1.0 }, { size = 'big' }]").expect("a table");
        let error = typed_table::<Machine>(table).expect_err("a wrong field");
        assert_eq!(error.field, "wheels[1].size");
        let error = typed_text::<Machine>("size = 1.0\nwheels = [{}]").expect_err("a missing field");
        assert!(error.to_string().contains("wheels[0]") && error.to_string().contains("size"));
    }
}
