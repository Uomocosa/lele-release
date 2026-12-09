use std::fs::OpenOptions;
use std::path::Path;
use std::sync::Mutex;

use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::writer::BoxMakeWriter;
use tracing_subscriber::prelude::*;

use crate::logging::Logging;

pub fn init() -> bool {
    let path = Logging::log_file();
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file = std::fs::create_dir_all(parent)
        .and_then(|()| OpenOptions::new().create(true).append(true).open(&path))
        .ok();
    let has_file = file.is_some();
    let writer = file.map_or_else(
        || BoxMakeWriter::new(std::io::sink),
        |opened| BoxMakeWriter::new(Mutex::new(opened)),
    );
    let file_filter = EnvFilter::builder()
        .with_env_var("LELE_RELEASE_LOG")
        .with_default_directive(LevelFilter::INFO.into())
        .from_env_lossy();
    let stderr_filter = EnvFilter::builder()
        .with_env_var("LELE_RELEASE_LOG")
        .with_default_directive(LevelFilter::WARN.into())
        .from_env_lossy();
    let _ = tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(writer)
                .with_filter(file_filter),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(std::io::stderr)
                .with_filter(stderr_filter),
        )
        .try_init();
    has_file
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::init;
    use crate::logging::Logging;

    const CHILD_MARKER: &str = "LELE_RELEASE_TEST_LOG_INIT";

    #[test]
    fn test_usage() {
        let Ok(_marker) = std::env::var(CHILD_MARKER) else {
            let tmp = tempfile::tempdir().unwrap();
            let state = tmp.path().join("state");
            let child = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "mtds::logging::init::tests::test_usage"])
                .env(CHILD_MARKER, "1")
                .env("XDG_STATE_HOME", &state)
                .output()
                .unwrap();
            assert!(child.status.success(), "{child:?}");
            assert!(
                state.join("lele-release/lele-release.log").is_file(),
                "{child:?}"
            );
            return;
        };
        let has_file = init();
        assert!(has_file);
        assert!(Logging::log_file().is_file());
    }
}
