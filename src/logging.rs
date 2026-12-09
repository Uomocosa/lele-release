use std::path::PathBuf;

use atomic_delegate_macros::atomic_delegates;

pub struct Logging;

#[atomic_delegates]
impl Logging {
    pub fn init() -> bool {}
}

#[atomic_delegates]
impl Logging {
    pub(crate) fn log_file() -> PathBuf {}
}

#[cfg(test)]
mod tests {
    use super::Logging;

    #[test]
    fn test_usage() {
        let path = Logging::log_file();
        assert!(path.ends_with("lele-release/lele-release.log"), "{path:?}");
    }
}
