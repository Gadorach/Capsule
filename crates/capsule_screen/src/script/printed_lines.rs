use std::collections::VecDeque;

use rhai::Engine;
use tracing::info;

use super::PrintedLine;
use crate::board::Shared;

/// Lines that are kept until somebody reads them, the first ones being forgotten.
const KEPT: usize = 1000;

/// What the scripts of several screens write for whoever makes them, every copy being the same lines.
#[derive(Debug, Clone, Default)]
pub struct PrintedLines(Shared<VecDeque<PrintedLine>>);

impl PrintedLines {
    /// Takes the lines written since the last call.
    #[must_use]
    pub fn take(&self) -> Vec<PrintedLine> {
        std::mem::take(&mut *self.0.lock()).into()
    }

    /// Keeps what the scripts of an engine write.
    pub(super) fn follow(&self, engine: &mut Engine) {
        let lines = self.clone();
        engine.on_print(move |text| lines.add(text, None));
        let lines = self.clone();
        engine.on_debug(move |text, _, position| {
            lines.add(text, position.line().map(|line| line.saturating_sub(1)));
        });
    }

    fn add(&self, text: &str, line: Option<usize>) {
        info!(target: "script", "{text}");
        let mut lines = self.0.lock();
        if lines.len() == KEPT {
            lines.pop_front();
        }
        lines.push_back(PrintedLine {
            text: text.to_owned(),
            line,
        });
    }
}

#[cfg(test)]
mod tests {
    use capsule_script::engine::portable_engine;

    use super::*;

    #[test]
    fn what_a_script_writes_is_kept_until_it_is_read() {
        let lines = PrintedLines::default();
        let mut engine = portable_engine();
        lines.follow(&mut engine);
        engine
            .run("print(\"a\" + 1);\ndebug([2]);")
            .expect("a valid script");
        let line = |text: &str, line| PrintedLine {
            text: text.to_owned(),
            line,
        };
        assert_eq!(lines.take(), [line("a1", None), line("[2]", Some(1))]);
        assert!(lines.take().is_empty());
        engine
            .run("for number in 0..1010 { print(number); }")
            .expect("a valid script");
        let kept = lines.take();
        assert_eq!((kept.len(), kept[0].text.as_str()), (KEPT, "10"));
    }
}
