use serde::{Deserialize, Serialize};

use super::{FormField, FormPage, FormPreview, FormSorts, FormStart, FormTrial, PositionSource};
use crate::definition::DefinitionKind;
use crate::definition::common::DefinitionId;
use crate::place::FieldPlace;

/// How the editor shows the definitions of a kind, or a table that they have inside them.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormDefinition {
    /// The kind it shows, or nothing when it is for tables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<DefinitionKind>,
    /// Position of the kind in the list of the editor.
    #[serde(default)]
    pub order: u32,
    /// The pages of a definition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<FormPage>,
    /// The fields of a table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FormField>,
    /// What a table can be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sorts: Option<FormSorts>,
    /// The fields that tell what a table has while it is closed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shows: Vec<FieldPlace>,
    /// The list that names the definitions which do not name themselves, by their positions among those of the kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called: Option<PositionSource>,
    /// What makes a new definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<FormStart>,
    /// What tries a definition, if it can be tried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial: Option<FormTrial>,
    /// What shows a definition beside its fields, if something does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<FormPreview>,
}

impl FormDefinition {
    /// What tries a definition from the page that has a position.
    pub fn trial_from(&self, page: usize) -> Option<&FormTrial> {
        let own = self.pages.get(page).and_then(|page| page.trial.as_ref());
        own.or(self.trial.as_ref())
    }

    /// What shows a definition beside the page that has a position.
    pub fn preview_beside(&self, page: usize) -> Option<&FormPreview> {
        let own = self.pages.get(page).and_then(|page| page.preview.as_ref());
        own.or(self.preview.as_ref())
    }

    /// The screens that show the definitions.
    pub fn screens(&self) -> impl Iterator<Item = &DefinitionId> {
        let trials = self
            .pages
            .iter()
            .filter_map(|page| page.trial.as_ref())
            .chain(&self.trial);
        let previews = self
            .pages
            .iter()
            .filter_map(|page| page.preview.as_ref())
            .chain(&self.preview);
        let trials = trials.map(|trial| &trial.screen);
        trials.chain(previews.map(|preview| &preview.screen))
    }

    /// Every field, whatever shows it.
    pub fn every_field(&self) -> impl Iterator<Item = &FormField> {
        let pages = self.pages.iter().flat_map(|page| &page.fields);
        let sorts = self.sorts.iter().flat_map(|sorts| &sorts.each);
        pages
            .chain(&self.fields)
            .chain(sorts.flat_map(|sort| &sort.fields))
    }

    /// The forms that its fields need.
    pub fn forms(&self) -> impl Iterator<Item = &DefinitionId> {
        self.every_field().filter_map(|field| field.form.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::typed_text;

    #[test]
    fn a_form_tells_what_it_needs() {
        let form: FormDefinition = typed_text(
            r#"
            kind = "missions"
            shows = ["title"]
            [[pages]]
            name = "scenes"
            fields = [{ at = "before", form = "step" }]
            [sorts]
            field = "act"
            each = [{ value = "send", fields = [{ at = "start", form = "start" }], new = { delay = 0 } }]
            "#,
        )
        .expect("a form");
        assert_eq!(form.kind, Some(DefinitionKind::Mission));
        let forms = form.forms().map(DefinitionId::as_str);
        assert_eq!(forms.collect::<Vec<_>>(), ["step", "start"]);
    }

    #[test]
    fn a_page_has_its_own_screens_before_those_of_the_form() {
        let form: FormDefinition = typed_text(
            r#"
            kind = "missions"
            trial = { screen = "map" }
            preview = { screen = "panel", arguments = { mission = "{id}" } }
            [[pages]]
            name = "mission"
            fields = []
            [[pages]]
            name = "battle"
            fields = []
            trial = { screen = "battle" }
            "#,
        )
        .expect("a form");
        let tried = |page| form.trial_from(page).map(|trial| trial.screen.as_str());
        assert_eq!([0, 1, 2].map(tried), [Some("map"), Some("battle"), Some("map")]);
        let shown = form.preview_beside(1).map(|preview| preview.screen.as_str());
        assert_eq!(shown, Some("panel"));
        assert_eq!(form.screens().count(), 3);
    }
}
