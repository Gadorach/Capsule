use capsule_content::definition::common::DefinitionId;

use super::{FunctionOrigin, FunctionUse, ParameterHelp};
use crate::source::OutlinedFunction;

/// Name of a parameter that nobody named.
const UNNAMED: &str = "_";

/// A function a script can call, or a field it can use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionHelp {
    /// Its name.
    pub name: String,
    /// How it is written.
    pub written: FunctionUse,
    /// What it is given, the first one being able to come before its name.
    pub parameters: Vec<ParameterHelp>,
    /// Type of what it gives, which is empty when it gives nothing or anything.
    pub gives: String,
    /// What it does.
    pub comment: String,
    /// Who gives it.
    pub origin: FunctionOrigin,
}

impl FunctionHelp {
    /// A function of a script.
    #[must_use]
    pub fn scripted(function: &OutlinedFunction, shared: Option<&DefinitionId>) -> Self {
        let parameters = function.parameters.iter().map(|name| ParameterHelp {
            name: name.clone(),
            kind: String::new(),
        });
        Self {
            name: function.name.clone(),
            written: FunctionUse::Call,
            parameters: parameters.collect(),
            gives: String::new(),
            comment: function.comment.clone(),
            origin: shared.map_or(FunctionOrigin::Own, |shared| {
                FunctionOrigin::Shared(shared.clone())
            }),
        }
    }

    /// The type of the value it can be written after, which is empty when it can be anything.
    #[must_use]
    pub fn owner(&self) -> &str {
        self.parameters.first().map_or("", |first| &first.kind)
    }

    /// Whether the game gives it to a type of its own, whose functions are written after the value.
    #[must_use]
    pub fn is_of_value(&self) -> bool {
        let is_native = matches!(self.origin, FunctionOrigin::Game | FunctionOrigin::Language);
        is_native && !self.parameters.is_empty()
    }

    /// How it is called, with the names and the types of what it is given.
    ///
    /// The places of the parameters in the text come with it.
    #[must_use]
    pub fn signature(&self) -> (String, Vec<std::ops::Range<usize>>) {
        let mut text = String::new();
        let mut parameters = self.parameters.as_slice();
        let mut places = Vec::new();
        if self.is_of_value()
            && let [owner, others @ ..] = parameters
        {
            let named = if owner.kind.is_empty() {
                &owner.name
            } else {
                &owner.kind
            };
            text.push_str(named);
            places.push(0..text.len());
            text.push('.');
            parameters = others;
        }
        text.push_str(&self.name);
        if self.written == FunctionUse::Call {
            text.push('(');
            for (index, parameter) in parameters.iter().enumerate() {
                if index > 0 {
                    text.push_str(", ");
                }
                let start = text.len();
                text.push_str(if parameter.name.is_empty() {
                    UNNAMED
                } else {
                    &parameter.name
                });
                if !parameter.kind.is_empty() {
                    text.push_str(": ");
                    text.push_str(&parameter.kind);
                }
                places.push(start..text.len());
            }
            text.push(')');
        }
        if !self.gives.is_empty() {
            text.push_str(" -> ");
            text.push_str(&self.gives);
        }
        (text, places)
    }
}
