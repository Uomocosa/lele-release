use std::io::Read;
use std::path::Path;

use crate::Error;
use crate::basic;
use crate::fleet::Fleet;
use crate::logging::Logging;

pub fn filter_stdin_or_pass_through(
    mode: basic::enums::PinsMode,
    path: Option<&Path>,
    root: &Path,
) -> Result<(), Error> {
    let _ = Logging::init();
    let span = tracing::info_span!(
        "lele-release",
        pid = std::process::id(),
        subcommand = "pins"
    );
    span.in_scope(|| {
        tracing::debug!(?mode, ?path, root = %root.display(), "filter entry");
        let mut input = String::new();
        std::io::stdin()
            .read_to_string(&mut input)
            .map_err(|error| Error::Io {
                context: String::from("stdin"),
                source: error,
            })?;
        let Some(path) = path else {
            tracing::debug!(
                ?mode,
                input_bytes = input.len(),
                "filter: no path, pass through"
            );
            print!("{input}");
            return Ok(());
        };
        let Ok(cwd) = std::env::current_dir() else {
            tracing::warn!(?mode, ?path, "filter: no current dir, pass through");
            print!("{input}");
            return Ok(());
        };
        let manifest = cwd.join(path);
        let fleet = match Fleet::try_from(root) {
            Ok(fleet) => fleet,
            Err(error) => {
                tracing::warn!(?mode, ?path, root = %root.display(), error = %error.with_causes(), "filter: no fleet, pass through");
                print!("{input}");
                return Ok(());
            }
        };
        let is_lock = path.file_name().and_then(|name| name.to_str()) == Some("Cargo.lock");
        let output = match (mode, is_lock) {
            (basic::enums::PinsMode::Clean, true) => fleet.clean_lock(&manifest, &input),
            (basic::enums::PinsMode::Smudge, true) => Ok(fleet.smudge_lock(&manifest, &input)),
            (basic::enums::PinsMode::Clean, false) => fleet.clean_manifest(&manifest, &input),
            (basic::enums::PinsMode::Smudge, false) => fleet.smudge_manifest(&manifest, &input),
        };
        match output {
            Ok(text) => {
                tracing::debug!(
                    ?mode,
                    ?path,
                    input_bytes = input.len(),
                    output_bytes = text.len(),
                    "filter output"
                );
                print!("{text}");
            }
            Err(error) => {
                tracing::warn!(?mode, ?path, %error, "filter: transformation failed, pass through");
                print!("{input}");
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::process::Command;
    use std::process::Stdio;

    use super::filter_stdin_or_pass_through;
    use crate::PinsMode;

    const CHILD_MARKER: &str = "LELE_RELEASE_TEST_FILTER_STDIN";
    const STDOUT_MARKER: &str = "LELE_RELEASE_FILTER_STDOUT";
    const INPUT: &str = "[package]\nname = \"probe\"\nversion = \"0.0.1\"\n";

    #[test]
    fn test_usage() {
        let Ok(_marker) = std::env::var(CHILD_MARKER) else {
            let tmp = tempfile::tempdir().unwrap();
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "mtds::fleet::filter_stdin_or_pass_through::tests::test_usage",
                    "--nocapture",
                ])
                .env(CHILD_MARKER, "1")
                .env("HOME", tmp.path())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .as_mut()
                .unwrap()
                .write_all(INPUT.as_bytes())
                .unwrap();
            let output = child.wait_with_output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success(), "{stdout}");
            assert!(stdout.contains("name = \"probe\""), "{stdout}");
            return;
        };
        let root = tempfile::tempdir().unwrap();

        let result = filter_stdin_or_pass_through(PinsMode::Smudge, None, root.path());

        assert!(result.is_ok());
    }

    #[test]
    fn filter_stdout_is_byte_identical_at_trace() {
        let Ok(_marker) = std::env::var("LELE_RELEASE_TEST_FILTER_STDOUT") else {
            let tmp = tempfile::tempdir().unwrap();
            let state = tmp.path().join("state");
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "mtds::fleet::filter_stdin_or_pass_through::tests::filter_stdout_is_byte_identical_at_trace",
                    "--nocapture",
                ])
                .env("LELE_RELEASE_TEST_FILTER_STDOUT", "1")
                .env("XDG_STATE_HOME", &state)
                .env("LELE_RELEASE_LOG", "trace")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .as_mut()
                .unwrap()
                .write_all(INPUT.as_bytes())
                .unwrap();
            let output = child.wait_with_output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success(), "{stdout}");
            let begin = format!("{STDOUT_MARKER}_BEGIN");
            let end = format!("{STDOUT_MARKER}_END");
            let start = stdout.find(&begin).unwrap() + begin.len();
            let stop = stdout.find(&end).unwrap();
            assert_eq!(
                &stdout.as_bytes()[start..stop],
                INPUT.as_bytes(),
                "{stdout}"
            );
            let log = std::fs::read_to_string(state.join("lele-release/lele-release.log")).unwrap();
            assert!(log.contains("filter entry"), "{log}");
            return;
        };
        let root = tempfile::tempdir().unwrap();
        print!("{STDOUT_MARKER}_BEGIN");
        let result = filter_stdin_or_pass_through(PinsMode::Smudge, None, root.path());
        assert!(result.is_ok());
        print!("{STDOUT_MARKER}_END");
    }
}
