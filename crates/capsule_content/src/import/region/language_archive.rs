use serde::Deserialize;

/// Archive that holds what changes with the language.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LanguageArchive {
    /// Code of the language, such as `fr`.
    pub language: String,
    /// The archive.
    pub archive: String,
}

impl LanguageArchive {
    /// The first language of a player that has an archive, or else the first archive.
    #[must_use]
    pub fn best<'a>(archives: &'a [Self], languages: &[String]) -> Option<&'a Self> {
        let known = |language: &String| archives.iter().find(|archive| archive.language == *language);
        languages.iter().find_map(known).or(archives.first())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archives() -> Vec<LanguageArchive> {
        let archive = |language: &str| LanguageArchive {
            language: language.to_owned(),
            archive: format!("{language}.afs"),
        };
        ["en", "de", "fr"].map(archive).to_vec()
    }

    fn best(languages: &[&str]) -> String {
        let languages: Vec<String> = languages.iter().map(|&language| language.to_owned()).collect();
        let archives = archives();
        let best = LanguageArchive::best(&archives, &languages);
        best.expect("a language").language.clone()
    }

    #[test]
    fn a_player_reads_the_first_language_there_is() {
        assert_eq!(best(&["es", "fr", "de"]), "fr");
        assert_eq!(best(&["de"]), "de");
    }

    #[test]
    fn a_player_who_reads_none_of_them_has_the_first_one() {
        assert_eq!(best(&["es"]), "en");
        assert_eq!(best(&[]), "en");
        assert_eq!(LanguageArchive::best(&[], &["fr".to_owned()]), None);
    }
}
