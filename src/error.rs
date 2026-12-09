use std::path::PathBuf;

use atomic_delegate_macros::atomic_delegates;
use thiserror::Error;

use crate::basic;

#[derive(Debug, Error)]
pub enum Error {
    #[error("git failed in {repo}: {command}\n{stderr}")]
    Git {
        repo: String,
        command: String,
        stderr: String,
    },

    #[error("{context}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },

    #[error("cannot parse {}", path.display())]
    Toml {
        path: PathBuf,
        #[source]
        source: toml_edit::TomlError,
    },

    #[error("{context}")]
    CommitCount {
        context: String,
        #[source]
        source: std::num::ParseIntError,
    },

    #[error("{context}")]
    Semver {
        context: String,
        #[source]
        source: semver::Error,
    },

    #[error("{0}")]
    Refused(String),

    #[error("{} repo(s) not ready (see the table above)", refusals.len())]
    NotReady {
        refusals: Vec<basic::structs::ReadinessRefusal>,
    },
}

#[atomic_delegates]
impl Error {
    #[must_use]
    pub fn with_causes(&self) -> String {}
}

#[cfg(test)]
mod tests {
    use crate::basic;

    use super::Error;

    #[test]
    fn test_usage() {
        let error = Error::Refused(String::from("no"));
        assert_eq!(error.with_causes(), "no");
        let not_ready = Error::NotReady {
            refusals: vec![basic::structs::ReadinessRefusal {
                repo: String::from("probe"),
                check: String::from("branch"),
                detail: String::from("expected main"),
            }],
        };
        assert!(not_ready.to_string().contains("1 repo(s) not ready"));
    }
}
