use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;

use crate::fault::FaultStep;
use crate::help::FunctionHelp;
use crate::source::{OutlinedFunction, ScriptOutline};

/// A script and those it uses, as they are written.
#[derive(Debug, Clone, Default)]
pub struct ScriptFamily {
    /// The script.
    pub own: Arc<ScriptOutline>,
    /// Those it uses, each one replacing the functions of the ones before.
    pub shared: Vec<(DefinitionId, Arc<ScriptOutline>)>,
}

impl ScriptFamily {
    /// The functions the script can call, with the shared script they come from.
    ///
    /// Those that are replaced are not told.
    pub fn functions(&self) -> impl Iterator<Item = (Option<&DefinitionId>, &OutlinedFunction)> {
        let all = self.scripts();
        let all: Vec<_> = all
            .flat_map(|(script, outline)| outline.functions.iter().map(move |function| (script, function)))
            .collect();
        let mut known = std::collections::BTreeSet::new();
        all.into_iter()
            .filter(move |(_, function)| known.insert((&function.name, function.parameters.len())))
    }

    /// What to know about the functions the script can call.
    #[must_use]
    pub fn helps(&self) -> Vec<FunctionHelp> {
        self.functions()
            .map(|(script, function)| FunctionHelp::scripted(function, script))
            .collect()
    }

    /// What to know about the functions that use the value they are written after.
    pub fn methods(&self) -> impl Iterator<Item = FunctionHelp> {
        let methods = self.functions().filter(|(_, function)| function.uses_this);
        methods.map(|(script, function)| FunctionHelp::scripted(function, script))
    }

    /// The functions of a name that the script can call, with the shared script they come from.
    pub fn named<'a>(
        &'a self,
        name: &'a str,
    ) -> impl Iterator<Item = (Option<&'a DefinitionId>, &'a OutlinedFunction)> {
        self.functions()
            .filter(move |(_, function)| function.name == name)
    }

    /// Tells in which script each step of a failure is, nothing being the script itself.
    #[must_use]
    pub fn places<'a>(&'a self, steps: &[FaultStep]) -> Vec<Option<&'a DefinitionId>> {
        let mut last = None;
        let places = steps.iter().map(|step| {
            if let Some(name) = &step.function {
                last = self.script_of(name, step.line);
            }
            last
        });
        places.collect()
    }

    /// The scripts, from the first one asked for a function to the last one.
    fn scripts(&self) -> impl Iterator<Item = (Option<&DefinitionId>, &ScriptOutline)> {
        let shared = self.shared.iter().rev();
        let shared = shared.map(|(name, outline)| (Some(name), outline.as_ref()));
        std::iter::once((None, self.own.as_ref())).chain(shared)
    }

    /// The script that has a function on a line, or the first one that has a function of this name.
    fn script_of(&self, function: &str, line: usize) -> Option<&DefinitionId> {
        let named = || {
            let functions = self.scripts().flat_map(|(script, outline)| {
                outline.functions.iter().map(move |function| (script, function))
            });
            functions.filter(|(_, known)| known.name == function)
        };
        let mut on_line = named().filter(|(_, known)| known.lines.contains(&line));
        on_line.next().or_else(|| named().next())?.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family() -> ScriptFamily {
        let shared = [
            ("first", "fn half(a) {\n a / 2 }\nfn hide() {}"),
            ("second", "\n\n\nfn hide() {\n}"),
        ];
        ScriptFamily {
            own: Arc::new(ScriptOutline::new("fn start() {}\nfn half(a, b) { a }")),
            shared: shared
                .map(|(name, script)| {
                    (
                        name.parse().expect("a name"),
                        Arc::new(ScriptOutline::new(script)),
                    )
                })
                .into(),
        }
    }

    #[test]
    fn the_last_script_replaces_the_functions_of_the_others() {
        let family = family();
        let functions = family.functions().map(|(script, function)| {
            let script = script.map_or("own", DefinitionId::as_str);
            format!("{script} {} {}", function.name, function.parameters.len())
        });
        let functions: Vec<_> = functions.collect();
        assert_eq!(
            functions,
            ["own start 0", "own half 2", "second hide 0", "first half 1"]
        );
    }

    #[test]
    fn a_failure_is_in_the_script_that_has_the_function() {
        let step = |function: Option<&str>, line| FaultStep {
            function: function.map(str::to_owned),
            line,
            column: 0,
        };
        let steps = [
            step(Some("start"), 0),
            step(Some("half"), 1),
            step(None, 1),
            step(Some("hide"), 3),
            step(Some("gone"), 3),
        ];
        let family = family();
        let places = family.places(&steps);
        let places: Vec<_> = places
            .into_iter()
            .map(|script| script.map(DefinitionId::as_str))
            .collect();
        assert_eq!(places, [None, None, None, Some("second"), None]);
        let places = family.places(&[step(Some("half"), 0)]);
        assert_eq!(places[0].map(DefinitionId::as_str), Some("first"));
    }
}
