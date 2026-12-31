use super::{OutlinedFunction, TextLines, Word, WordKind, matching_pair, words};

const FUNCTION: &str = "fn";
/// What the language calls the value a function is written after.
pub const THIS: &str = "this";
/// What the language puts before a function that only its script calls.
const PRIVATE: &str = "private";
/// Words from the one that begins a function to its first bracket, its name being between them.
const TO_BRACKET: usize = 2;
/// What a comment is written with.
const COMMENT_MARKS: [char; 3] = ['/', '*', '!'];

/// The functions of a script, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScriptOutline {
    /// The functions.
    pub functions: Vec<OutlinedFunction>,
}

impl ScriptOutline {
    /// Reads a script, which can be wrong.
    #[must_use]
    pub fn new(script: &str) -> Self {
        Self::of_words(script, &words(script))
    }

    /// Reads a script whose words are known.
    #[must_use]
    pub fn of_words(script: &str, words: &[Word]) -> Self {
        let starts = words.iter().enumerate();
        let starts =
            starts.filter(|(_, word)| word.kind == WordKind::Keyword && word.text(script) == FUNCTION);
        let lines = TextLines::new(script);
        let functions = starts.filter_map(|(index, _)| function(script, words, &lines, index));
        Self {
            functions: functions.collect(),
        }
    }

    /// The function around a position, in bytes.
    #[must_use]
    pub fn around(&self, position: usize) -> Option<&OutlinedFunction> {
        let mut functions = self.functions.iter();
        functions.find(|function| function.range.contains(&position) || function.range.end == position)
    }
}

/// The function whose word that tells one begins has a position among the words.
fn function(script: &str, words: &[Word], lines: &TextLines, index: usize) -> Option<OutlinedFunction> {
    let name = words.get(index + 1).filter(|word| word.kind == WordKind::Name)?;
    let opening = words
        .get(index + TO_BRACKET)
        .filter(|word| word.is_symbol(script, '('))?;
    let given = words[index + TO_BRACKET..].iter();
    let given = given.take_while(|word| !word.is_symbol(script, ')'));
    let given = given.filter(|word| word.kind == WordKind::Name);
    let parameters: Vec<_> = given.map(|word| word.text(script).to_owned()).collect();
    let closing = matching_pair(script, words, opening.start).map(|[_, closing]| closing);
    let end = closing.map_or(opening.end, |closing| {
        let next = words[index..].iter().find(|word| word.start >= closing.end);
        let body = next.filter(|word| word.is_symbol(script, '{'));
        let body = body.and_then(|body| matching_pair(script, words, body.end));
        // The function that is being written goes to the end.
        body.map_or(script.len(), |[_, closing]| closing.end)
    });
    let before = words[..index]
        .iter()
        .rposition(|word| word.text(script) != PRIVATE);
    let first = before.map_or(0, |before| before + 1);
    let start = words[first].start;
    let mut inside = words[index..].iter().take_while(|word| word.start < end);
    Some(OutlinedFunction {
        uses_this: inside.any(|word| word.text(script) == THIS),
        name: name.text(script).to_owned(),
        parameters,
        comment: comment_before(script, &words[..first], lines, start),
        range: start..end,
        lines: lines.line_of(start)..lines.line_of(end) + 1,
    })
}

/// What is written on the lines just before a position, without any empty one between.
fn comment_before(script: &str, words: &[Word], lines: &TextLines, start: usize) -> String {
    let mut line = lines.line_of(start);
    let mut written = Vec::new();
    for word in words.iter().rev() {
        let is_alone = script[lines.range(lines.line_of(word.start)).start..word.start]
            .trim()
            .is_empty();
        if word.kind != WordKind::Comment || !is_alone || lines.line_of(word.end) + 1 != line {
            break;
        }
        line = lines.line_of(word.start);
        written.push(word.text(script));
    }
    let lines = written.iter().rev().flat_map(|comment| comment.lines());
    let lines = lines.map(|line| line.trim().trim_matches(COMMENT_MARKS).trim());
    lines.collect::<Vec<_>>().join("\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "// The file.

// Moves something.
// It never goes back.
fn move_on(actor, way) {
    actor.x += way; // here
}
let a = 1; // not this one
fn rest() { 0 }
/// Only here.
private fn hide(this_one) {
";

    #[test]
    fn a_function_has_its_comment_and_its_parameters() {
        let functions = ScriptOutline::new(SCRIPT).functions;
        let names: Vec<_> = functions.iter().map(|function| function.name.as_str()).collect();
        assert_eq!(names, ["move_on", "rest", "hide"]);
        assert_eq!(functions[0].comment, "Moves something.\nIt never goes back.");
        assert_eq!(functions[0].parameters, ["actor", "way"]);
        assert_eq!(functions[0].lines, 4..7);
        assert_eq!(functions[1].comment, "");
        assert_eq!(functions[2].comment, "Only here.");
        assert!(!functions[2].uses_this);
        assert!(ScriptOutline::new("fn hide() { this.x = 0; }").functions[0].uses_this);
    }

    #[test]
    fn a_position_is_in_a_function() {
        let outline = ScriptOutline::new(SCRIPT);
        let around = |text: &str| {
            let position = SCRIPT.find(text).expect("a part of the script");
            outline.around(position).map(|function| function.name.as_str())
        };
        assert_eq!(around("way;"), Some("move_on"));
        assert_eq!(around("let a"), None);
        assert_eq!(around("private"), Some("hide"));
        assert_eq!(
            outline
                .around(SCRIPT.len())
                .map(|function| function.name.as_str()),
            Some("hide")
        );
    }

    #[test]
    fn a_function_without_any_name_is_not_one() {
        assert_eq!(ScriptOutline::new("fn").functions, []);
        assert_eq!(ScriptOutline::new("fn (").functions, []);
        let functions = ScriptOutline::new("fn half(a, ").functions;
        assert_eq!(functions[0].parameters, ["a"]);
    }
}
