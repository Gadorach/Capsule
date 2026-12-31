use capsule_content::library::ContentLibrary;
use serde::de::DeserializeOwned;
use tracing::warn;

/// The rows of a free table that can be read, the others being told apart.
pub(super) fn table_rows<Row: DeserializeOwned>(library: &ContentLibrary, name: &str) -> Vec<Row> {
    let tables = library.free_tables.iter();
    let rows = tables
        .filter(|(id, _)| id.as_str() == name)
        .flat_map(|(_, table)| &table.rows);
    let rows = rows.filter_map(|row| match row.clone().try_into::<Row>() {
        Ok(row) => Some(row),
        Err(error) => {
            warn!("a row of `{name}` cannot be read: {error}");
            None
        }
    });
    rows.collect()
}
