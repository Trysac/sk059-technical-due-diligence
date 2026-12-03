#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

mod cli;
mod cost;
mod git;
mod json;
mod patterns;
mod report;
mod rules;
mod scan;

use std::fmt;

pub use cli::{Outcome, execute, run};

/// Typed error of the crate; every variant has a stable machine readable code.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Bad command line usage.
    Usage(String),
    /// The path is not a git repository.
    NotGit(String),
    /// A file could not be read.
    Io(String),
    /// The git executable failed or is missing.
    Git(String),
    /// The assumptions file is invalid.
    Assumptions(String),
    /// A size or depth limit was exceeded.
    Limit(String),
    /// Built-in data is malformed.
    Data(String),
}

impl Error {
    /// Stable machine readable code of the error.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Usage(_) => "usage",
            Self::NotGit(_) => "not_git",
            Self::Io(_) => "io",
            Self::Git(_) => "git",
            Self::Assumptions(_) => "assumptions",
            Self::Limit(_) => "limit_exceeded",
            Self::Data(_) => "data",
        }
    }

    fn message(&self) -> &str {
        match self {
            Self::Usage(m)
            | Self::NotGit(m)
            | Self::Io(m)
            | Self::Git(m)
            | Self::Assumptions(m)
            | Self::Limit(m)
            | Self::Data(m) => m,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg: String = self.message().chars().take(200).collect();
        write!(f, "{}: {}", self.code(), msg)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn codes_are_stable_and_messages_clipped() {
        let all = [
            (Error::Usage(String::new()), "usage"),
            (Error::NotGit(String::new()), "not_git"),
            (Error::Io(String::new()), "io"),
            (Error::Git(String::new()), "git"),
            (Error::Assumptions(String::new()), "assumptions"),
            (Error::Limit(String::new()), "limit_exceeded"),
            (Error::Data(String::new()), "data"),
        ];
        for (e, code) in all {
            assert_eq!(e.code(), code);
        }
        let long = Error::Usage("x".repeat(500)).to_string();
        assert_eq!(long.chars().count(), "usage: ".len() + 200);
    }
}
