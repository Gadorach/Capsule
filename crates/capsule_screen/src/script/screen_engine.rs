use capsule_script::engine::portable_engine;
use capsule_script::run::ScriptFunctions;
use rhai::{Dynamic, Engine, EvalAltResult};

use super::{
    PrintedLines, ScreenState, actor_functions, button_functions, computer_functions, content_functions,
    contents_functions, definition_functions, easing_functions, film_functions, layer_functions,
    letter_functions, network_functions, save_functions, screen_functions, sound_functions, text_functions,
    typing_functions,
};
use crate::board::Shared;

/// Compiles and runs the scripts of the screens.
#[derive(Debug)]
pub(crate) struct ScreenEngine {
    engine: Engine,
}

impl ScreenEngine {
    /// An engine with the functions of the screens, whose scripts write on some lines.
    pub(crate) fn new(printed: &PrintedLines) -> Self {
        let mut engine = portable_engine();
        printed.follow(&mut engine);
        // The names of the types have to be known before the functions that are given them.
        screen_functions::register(&mut engine);
        actor_functions::register(&mut engine);
        button_functions::register(&mut engine);
        computer_functions::register(&mut engine);
        content_functions::register(&mut engine);
        contents_functions::register(&mut engine);
        definition_functions::register(&mut engine);
        easing_functions::register(&mut engine);
        film_functions::register(&mut engine);
        layer_functions::register(&mut engine);
        letter_functions::register(&mut engine);
        network_functions::register(&mut engine);
        typing_functions::register(&mut engine);
        save_functions::register(&mut engine);
        sound_functions::register(&mut engine);
        text_functions::register(&mut engine);
        Self { engine }
    }

    /// What compiles the scripts.
    pub(crate) const fn compiler(&self) -> &Engine {
        &self.engine
    }

    /// Calls a function of a script with the screen, `this` being what the script remembers.
    pub(crate) fn call(
        &self,
        script: &mut ScriptFunctions,
        function: &str,
        screen: &Shared<ScreenState>,
        memory: &mut Dynamic,
    ) -> Result<(), Box<EvalAltResult>> {
        let screen = Dynamic::from(screen.clone());
        script.call(&self.engine, memory, function, [screen]).map(|_| ())
    }
}
