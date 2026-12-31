//! What the editor shows beside a definition, and what it starts to try it.

use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::form::{FormDefinition, FormNames};
use capsule_content::library::ContentLibrary;
use capsule_screen::input::ScreenPorts;
use capsule_screen::player::{PlayerError, ScreenOpening, ScreenPlayer};
use capsule_screen::shelf::SceneShelf;
use rayon::prelude::*;
use rhai::{Dynamic, Map};
use toml::Table;

use super::screen_run::shelves;

/// Ticks each of them is seen for.
const TICKS: usize = 30;

/// A screen that a form starts, before its marks are replaced.
struct Started<'a> {
    screen: &'a DefinitionId,
    arguments: &'a Table,
    parts: Vec<&'a str>,
}

/// Everything a form starts.
fn started(form: &FormDefinition) -> Vec<Started<'_>> {
    let pages = form.pages.iter();
    let previews = pages.clone().filter_map(|page| page.preview.as_ref());
    let previews = previews.chain(&form.preview);
    let previews = previews
        .filter(|preview| !preview.is_only_heard)
        .map(|preview| Started {
            screen: &preview.screen,
            arguments: &preview.arguments,
            parts: preview.parts.iter().map(String::as_str).collect(),
        });
    let trials = pages.filter_map(|page| page.trial.as_ref());
    let trials = trials.chain(&form.trial).map(|trial| Started {
        screen: &trial.screen,
        arguments: &trial.arguments,
        parts: Vec::new(),
    });
    previews.chain(trials).collect()
}

/// The definitions of a kind that something shows.
fn shown(library: &ContentLibrary, kind: DefinitionKind) -> Vec<&DefinitionId> {
    match kind {
        DefinitionKind::Borg => library.borgs.keys().collect(),
        DefinitionKind::Commander => library.commanders.keys().collect(),
        DefinitionKind::Mission => library.missions.keys().collect(),
        DefinitionKind::Event => library.events.keys().collect(),
        DefinitionKind::Stage => library.stages.keys().collect(),
        _ => Vec::new(),
    }
}

/// Opens a screen and runs it until it asks for something else.
fn run(shelf: &SceneShelf, screen: &DefinitionId, arguments: &Table) -> Result<(), PlayerError> {
    let arguments = rhai::serde::to_dynamic(arguments).expect("values of a script");
    let mut player = ScreenPlayer::open(
        shelf,
        ScreenOpening {
            arguments: Dynamic::cast::<Map>(arguments),
            ..ScreenOpening::new(screen.clone(), 1)
        },
    )?;
    for _ in 0..TICKS {
        if player.advance(ScreenPorts::default())?.is_some() {
            break;
        }
    }
    Ok(())
}

#[test]
fn everything_that_the_editor_changes_can_be_shown_and_tried() {
    for shelf in shelves() {
        let library = shelf.library();
        let mut runs = Vec::new();
        for form in library.forms.values() {
            let all = started(form);
            let ids = form.kind.map(|kind| shown(library, kind)).unwrap_or_default();
            assert!(ids.is_empty() == all.is_empty(), "{:?}", form.kind);
            for id in ids {
                for started in &all {
                    let parts = if started.parts.is_empty() {
                        &[""][..]
                    } else {
                        &started.parts
                    };
                    runs.extend(parts.iter().map(|part| {
                        let names = FormNames {
                            part,
                            ..FormNames::of(id)
                        };
                        (started.screen, names.table(started.arguments))
                    }));
                }
            }
        }
        let failures = runs.into_par_iter().filter_map(|(screen, arguments)| {
            let failure = run(shelf, screen, &arguments).err()?;
            Some(format!("{screen} {arguments}: {failure:?}"))
        });
        let failures: Vec<_> = failures.collect();
        assert!(failures.is_empty(), "{}: {failures:#?}", failures.len());
    }
}
