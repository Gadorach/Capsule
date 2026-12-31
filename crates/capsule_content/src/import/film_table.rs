use capsule_disc::executable::{Address, DolExecutable};

use super::ImportError;
use super::audio::recording_name;
use crate::definition::FilmDefinition;
use crate::definition::common::DefinitionId;

const FILM_SIZE: u32 = 0x1c;
const FILM_RECORDING: u32 = 0x08;

/// Reads the films of the disc, which are among the recordings of an archive.
///
/// They have the names they are given, in the order of the disc.
pub(super) fn read_films(
    executable: &DolExecutable,
    table: Address,
    archive: &str,
    names: &[DefinitionId],
) -> Result<Vec<(DefinitionId, FilmDefinition)>, ImportError> {
    (0..)
        .zip(names)
        .map(|(position, name)| {
            let film = table.offset(position * FILM_SIZE);
            let recording = executable.u32(film.offset(FILM_RECORDING))?;
            let file = recording_name(archive, recording)?;
            Ok((name.clone(), FilmDefinition { file }))
        })
        .collect()
}
