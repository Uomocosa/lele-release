use std::path::Path;

use crate::Git;

pub fn commit_all(dir: &Path, message: &str) {
    Git::run(dir, &["add", "-A"]).unwrap();
    Git::run(dir, &["commit", "-qm", message]).unwrap();
}

#[cfg(test)]
mod tests {
    use super::commit_all;
    use crate::Git;

    #[test]
    fn test_usage() {
        let tmp = tempfile::tempdir().unwrap();
        Git::run(tmp.path(), &["init", "-q", "-b", "main"]).unwrap();
        Git::run(tmp.path(), &["config", "user.name", "t"]).unwrap();
        Git::run(tmp.path(), &["config", "user.email", "t@t"]).unwrap();
        std::fs::write(tmp.path().join("note.txt"), "one\n").unwrap();

        commit_all(tmp.path(), "add note");

        let dirty = Git::output(tmp.path(), &["status", "--porcelain"]).unwrap();
        assert!(dirty.is_empty(), "{dirty}");
    }
}
