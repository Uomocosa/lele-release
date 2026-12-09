use std::path::{Path, PathBuf};

use crate::Git;

pub fn bare_origin(root: &Path, name: &str) -> PathBuf {
    let dir = root.join("origins").join(format!("{name}.git"));
    std::fs::create_dir_all(dir.parent().unwrap_or(root)).unwrap();
    let origin = dir.to_string_lossy();
    Git::run(root, &["init", "--bare", "-q", &origin]).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::bare_origin;

    #[test]
    fn test_usage() {
        let tmp = tempfile::tempdir().unwrap();

        let origin = bare_origin(tmp.path(), "probe");

        assert!(origin.join("HEAD").exists());
    }
}
