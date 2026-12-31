//! Where each version of the game keeps what is read.

mod language_archive;
mod name_source;
mod phrase_source;
mod region_profile;
mod region_tables;
mod text_list_source;

pub use language_archive::LanguageArchive;
pub use name_source::NameSource;
pub use phrase_source::PhraseSource;
pub use region_profile::RegionProfile;
pub use region_tables::RegionTables;
pub use text_list_source::TextListSource;
