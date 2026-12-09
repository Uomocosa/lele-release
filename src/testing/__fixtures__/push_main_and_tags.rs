use std::path::Path;

use crate::Git;
use crate::Repo;

pub fn push_main_and_tags(repo: &Repo, origin: &Path) {
    let url = origin.to_string_lossy();
    Git::run(&repo.dir, &["remote", "add", "origin", &url]).unwrap();
    Git::run(&repo.dir, &["push", "-q", "origin", "main", "--tags"]).unwrap();
}

#[cfg(test)]
mod tests {
    use semver::Version;

    use super::push_main_and_tags;
    use crate::Git;
    use crate::testing;

    #[test]
    fn test_usage() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = testing::committed_repo(
            &tmp.path().join("probe"),
            "probe",
            Version::new(0, 0, 1),
            Some("v0.0.1"),
        );
        let origin = testing::bare_origin(tmp.path(), "probe");

        push_main_and_tags(&repo, &origin);

        let tags = Git::output(&origin, &["tag", "--list"]).unwrap();
        assert!(tags.contains("v0.0.1"), "{tags}");
    }
}
