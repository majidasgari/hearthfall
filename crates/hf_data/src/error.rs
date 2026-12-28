//! Load errors shared by the definition tables.

use std::fmt;

macro_rules! load_error {
    ($file:expr, $($arg:tt)*) => {
        LoadError::new($file, format!($($arg)*))
    };
}

/// Error returned when loading definitions fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError {
    pub file: String,
    pub messages: Vec<String>,
}

impl LoadError {
    pub(crate) fn new(file: &str, message: String) -> Self {
        Self {
            file: file.to_owned(),
            messages: vec![message],
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.messages.join("; "))
    }
}

impl std::error::Error for LoadError {}
