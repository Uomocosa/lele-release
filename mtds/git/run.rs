use std::path::Path;
use std::time::Instant;

use crate::Error;
use crate::git::Git;

pub fn run(dir: &Path, args: &[&str]) -> Result<(), Error> {
    let started = Instant::now();
    let command = Git::command_without_repo_environment(dir, args)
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
        exit_code = ?command.status.code(),
        elapsed_secs,
        "git command"
    );
    if command.status.success() {
        return Ok(());
    }
    let stderr_tail = Git::stderr_tail(&command.stderr);
    tracing::warn!(
        cwd = %dir.display(),
        ?args,
        exit_code = ?command.status.code(),
        elapsed_secs,
        stderr_tail = %stderr_tail,
        "git command failed"
    );
    Err(Error::Git {
        repo: dir.display().to_string(),
        command: args.join(" "),
        stderr: String::from_utf8_lossy(&command.stderr).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn test_usage() {
        let dir = tempfile::tempdir().unwrap();

        let initialised = run(dir.path(), &["init", "-q", "-b", "main"]);
        let missing_head = run(dir.path(), &["rev-parse", "HEAD"]);

        assert!(initialised.is_ok());
        assert!(missing_head.is_err());
    }
}
