use std::time::Instant;

use crate::Error;
use crate::git::Git;
use crate::repo::Repo;

pub fn run_just_gate(repo: &Repo) -> Result<(), Error> {
    tracing::debug!(repo = %repo.name, recipes = ?["fmt", "lint", "test"], "preflight: gate run");
    for recipe in ["fmt", "lint", "test"] {
        let started = Instant::now();
        let output = std::process::Command::new("just")
            .arg(recipe)
            .current_dir(&repo.dir)
            .output()
            .map_err(|error| {
                tracing::warn!(repo = %repo.name, recipe, cwd = %repo.dir.display(), error = %error, "just spawn failed");
                Error::Io {
                    context: format!("{}: cannot run `just {recipe}`", repo.name),
                    source: error,
                }
            })?;
        let elapsed_secs = started.elapsed().as_secs_f64();
        tracing::debug!(
            repo = %repo.name,
            recipe,
            cwd = %repo.dir.display(),
            exit_code = ?output.status.code(),
            elapsed_secs,
            "just command"
        );
        if !output.status.success() {
            let stderr_tail = Git::stderr_tail(&output.stderr);
            tracing::warn!(
                repo = %repo.name,
                recipe,
                exit_code = ?output.status.code(),
                elapsed_secs,
                stderr_tail = %stderr_tail,
                "preflight: gate refused"
            );
            return Err(Error::Refused(format!(
                "{}: `just {recipe}` failed\n{}",
                repo.name,
                String::from_utf8_lossy(&output.stderr)
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use semver::Version;

    use super::run_just_gate;
    use crate::testing;

    const CHILD_MARKER: &str = "LELE_RELEASE_TEST_RUN_JUST_GATE";

    #[test]
    fn test_usage() {
        let Ok(dir) = std::env::var(CHILD_MARKER) else {
            let tmp = tempfile::tempdir().unwrap();
            let dir = tmp.path().join("probe");
            let child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "mtds::repo::run_just_gate::tests::test_usage",
                    "--nocapture",
                ])
                .env(CHILD_MARKER, &dir)
                .env("HOME", tmp.path())
                .env("XDG_CONFIG_HOME", tmp.path().join(".config"))
                .env("GIT_CONFIG_GLOBAL", tmp.path().join(".gitconfig"))
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            assert!(child.status.success(), "{stdout}");
            return;
        };
        let repo = testing::committed_repo(Path::new(&dir), "probe", Version::new(0, 0, 1), None);

        let result = run_just_gate(&repo);

        assert!(result.is_err(), "a temp checkout has no justfile to gate");
    }
}
