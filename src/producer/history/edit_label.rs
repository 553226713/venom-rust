use std::fmt;

use crate::localization::message;

/// A localizable description of one undoable edit.
///
/// The key is the English source string used by the shared message catalog.
/// User data such as object names is passed as named arguments and is not
/// translated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditLabel {
    key: &'static str,
    arguments: Vec<(&'static str, String)>,
}

impl EditLabel {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            arguments: Vec::new(),
        }
    }

    pub fn arg(mut self, key: &'static str, value: impl ToString) -> Self {
        self.arguments.push((key, value.to_string()));
        self
    }

    pub fn key(&self) -> &'static str {
        self.key
    }

    pub fn render(&self) -> String {
        let arguments: Vec<(&str, &dyn fmt::Display)> = self
            .arguments
            .iter()
            .map(|(key, value)| (*key, value as &dyn fmt::Display))
            .collect();
        message(self.key, &arguments)
    }
}

impl fmt::Display for EditLabel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.render())
    }
}
