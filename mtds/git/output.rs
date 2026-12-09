use std::path::Path;
use std::time::Instant;

use crate::Error;
use crate::git::Git;

pub fn output(dir: &Path, args: &[&str]) -> Result<String, Error> {
    let started = Instant::now();
    let output = Git::command_without_repo_environment(dir, args)
        .output()
        .map_err(|error| {
            tracing::warn!(cwd = %dir.display(), ?args, error = %error, "git spawn failed");
            Error::Io {
                context: format!("cannot run git in {}", dir.display()),
                source: error,
            }
        })?;
    let elapsed_secs = started.elapsed().as_secs_f64();
    tracing::debug!(
        cwd = %dir.display(),
        ?args,
        exit_code = ?output.status.code(),
        elapsed_secs,
        "git command"
    );
    if !output.status.success() {
        let stderr_tail = Git::stderr_tail(&output.stderr);
        tracing::warn!(
            cwd = %dir.display(),
            ?args,
            exit_code = ?output.status.code(),
            elapsed_secs,
            stderr_tail = %stderr_tail,
            "git command failed"
        );
        return Err(Error::Git {
            repo: dir.display().to_string(),
            command: args.join(" "),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::output;
    use crate::Git;

    #[test]
    fn test_usage() {
        let dir = tempfile::tempdir().unwrap();
        Git::run(dir.path(), &["init", "-q", "-b", "main"]).unwrap();

        let inside = output(dir.path(), &["rev-parse", "--is-inside-work-tree"]);

        assert_eq!(inside.unwrap(), "true");
        assert!(output(dir.path(), &["rev-parse", "HEAD"]).is_err());
    }
}
