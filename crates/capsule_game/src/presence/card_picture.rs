use capsule_content::definition::common::LocalisedText;
use discord_rich_presence::activity::Assets;

/// A picture that Discord shows beside what it is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CardPicture {
    /// Its name among those of the application.
    pub(crate) name: String,
    /// What it is, for those who point at it.
    pub(crate) text: Option<String>,
}

impl CardPicture {
    /// A picture whose text is in the first of `languages` it exists in.
    pub(super) fn told(name: String, text: &LocalisedText, languages: &[String]) -> Self {
        let text = text.in_languages(languages.iter().map(String::as_str));
        Self {
            name,
            text: text.map(str::to_owned),
        }
    }

    /// The pictures of an activity with this one as the large one.
    pub(super) fn large<'a>(&'a self, assets: Assets<'a>) -> Assets<'a> {
        let assets = assets.large_image(&self.name);
        match &self.text {
            Some(text) => assets.large_text(text),
            None => assets,
        }
    }

    /// The pictures of an activity with this one in the corner of the large one.
    pub(super) fn small<'a>(&'a self, assets: Assets<'a>) -> Assets<'a> {
        let assets = assets.small_image(&self.name);
        match &self.text {
            Some(text) => assets.small_text(text),
            None => assets,
        }
    }
}
