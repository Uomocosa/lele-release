use std::path::PathBuf;

pub fn log_file() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".local/state"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("lele-release/lele-release.log")
}

#[cfg(test)]
mod tests {
    use super::log_file;

    #[test]
    fn test_usage() {
        let path = log_file();
        assert!(path.ends_with("lele-release/lele-release.log"), "{path:?}");
    }
}
