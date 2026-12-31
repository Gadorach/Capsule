use std::collections::BTreeMap;

use capsule_content::definition::ScriptDefinition;
use capsule_content::definition::common::DefinitionId;
use rhai::{AST, Engine};

use super::LinkError;

/// Joins scripts with the ones they use.
#[derive(Debug, Clone, Copy)]
pub struct Linker<'a> {
    /// The engine that runs them.
    pub engine: &'a Engine,
    /// Every script that can be used, by name.
    pub scripts: &'a BTreeMap<DefinitionId, ScriptDefinition>,
    /// Texts that replace those of some of them.
    pub edited: &'a BTreeMap<DefinitionId, String>,
}

impl Linker<'_> {
    /// Compiles a script after the ones it uses, whose functions it can replace.
    ///
    /// # Errors
    /// Fails when one of the scripts does not exist or is not valid.
    pub fn link(&self, uses: &[DefinitionId], script: &str) -> Result<AST, LinkError> {
        let mut linked = AST::empty();
        for name in uses {
            let shared = self.edited.get(name);
            let shared = shared.or_else(|| self.scripts.get(name).map(|shared| &shared.script));
            let shared = shared.ok_or_else(|| LinkError::UnknownScript { script: name.clone() })?;
            let functions = self
                .engine
                .compile(shared)
                .map_err(|source| LinkError::InvalidSharedScript {
                    script: name.clone(),
                    source,
                })?;
            linked.combine(functions);
        }
        let own = self
            .engine
            .compile(script)
            .map_err(|source| LinkError::InvalidScript { source })?;
        linked.combine(own);
        Ok(linked)
    }
}

#[cfg(test)]
mod tests {
    use rhai::{INT, Scope};

    use super::*;
    use crate::engine::portable_engine;

    fn link(uses: &str, script: &str) -> Result<INT, LinkError> {
        link_edited(uses, script, &BTreeMap::new())
    }

    fn link_edited(
        uses: &str,
        script: &str,
        edited: &BTreeMap<DefinitionId, String>,
    ) -> Result<INT, LinkError> {
        let engine = portable_engine();
        let scripts = BTreeMap::from([
            ("shared", "fn double(number) { number * 2 }"),
            ("broken", "fn double("),
        ]);
        let scripts = scripts
            .into_iter()
            .map(|(name, script)| {
                let script = script.to_owned();
                (name.parse().expect("a valid name"), ScriptDefinition { script })
            })
            .collect();
        let linker = Linker {
            engine: &engine,
            scripts: &scripts,
            edited,
        };
        let linked = linker.link(&[uses.parse().expect("a valid name")], script)?;
        Ok(engine
            .call_fn(&mut Scope::new(), &linked, "start", ())
            .expect("a script that runs"))
    }

    #[test]
    fn a_script_calls_the_ones_it_uses() {
        assert!(matches!(link("shared", "fn start() { double(4) }"), Ok(8)));
    }

    #[test]
    fn a_script_replaces_the_functions_it_uses() {
        let script = "fn double(number) { number } fn start() { double(4) }";
        assert!(matches!(link("shared", script), Ok(4)));
    }

    #[test]
    fn an_edited_script_replaces_the_one_of_the_game() {
        let edited = ["shared", "new"].map(|name| {
            let script = "fn double(number) { number * 20 }".to_owned();
            (name.parse().expect("a valid name"), script)
        });
        let edited = BTreeMap::from(edited);
        for name in ["shared", "new"] {
            let result = link_edited(name, "fn start() { double(4) }", &edited);
            assert!(matches!(result, Ok(80)), "{result:?}");
        }
    }

    #[test]
    fn a_failure_tells_which_script_is_wrong() {
        let start = "fn start() { 0 }";
        assert!(matches!(
            link("other", start),
            Err(LinkError::UnknownScript { .. })
        ));
        assert!(matches!(
            link("broken", start),
            Err(LinkError::InvalidSharedScript { .. })
        ));
        assert!(matches!(
            link("shared", "fn start("),
            Err(LinkError::InvalidScript { .. })
        ));
    }
}
