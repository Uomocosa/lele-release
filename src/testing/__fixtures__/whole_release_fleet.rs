use std::path::Path;
use std::process::Command;

use semver::Version;

use crate::Git;
use crate::Repo;
use crate::testing;

const PASSING_JUSTFILE: &str = "fmt:\n    @true\nlint:\n    @true\ntest:\n    @true\n";

pub fn whole_release_fleet(root: &Path, binary: &str) -> Vec<Repo> {
    std::fs::create_dir_all(root).unwrap();
    let a_dir = root.join("a");
    let b_dir = root.join("b");
    let a = testing::committed_repo(&a_dir, "a", Version::new(0, 0, 1), Some("v0.0.1"));
    let b = testing::committed_repo(&b_dir, "b", Version::new(0, 0, 1), Some("v0.0.1"));
    std::fs::write(
        a_dir.join("Cargo.toml"),
        "[package]\nname = \"a\"\nversion = \"0.0.1\"\n\n[dependencies]\nb = { path = \"../b\" }\n",
    )
    .unwrap();
    std::fs::write(
        a_dir.join(".gitattributes"),
        "Cargo.toml filter=lele-pins\nCargo.lock filter=lele-pins\n",
    )
    .unwrap();
    let clean = format!("\"{binary}\" pins clean %f");
    let smudge = format!("\"{binary}\" pins smudge %f");
    Git::run(&a_dir, &["config", "filter.lele-pins.clean", &clean]).unwrap();
    Git::run(&a_dir, &["config", "filter.lele-pins.smudge", &smudge]).unwrap();
    Git::run(&a_dir, &["config", "filter.lele-pins.required", "true"]).unwrap();
    for repo_dir in [&a_dir, &b_dir] {
        std::fs::create_dir_all(repo_dir.join("src")).unwrap();
        std::fs::write(repo_dir.join("src/lib.rs"), "").unwrap();
        std::fs::write(repo_dir.join("justfile"), PASSING_JUSTFILE).unwrap();
    }
    let generated = Command::new("cargo")
        .args(["generate-lockfile", "--offline", "-q"])
        .current_dir(&a_dir)
        .status()
        .unwrap();
    assert!(generated.success());
    let origin_a = testing::bare_origin(root, "a");
    let origin_b = testing::bare_origin(root, "b");
    for (repo, name, origin) in [(&a, "a", &origin_a), (&b, "b", &origin_b)] {
        let url = format!("https://example.com/{name}.git");
        let bare = origin.to_string_lossy();
        Git::run(&repo.dir, &["remote", "add", "origin", &url]).unwrap();
        Git::run(&repo.dir, &["config", "remote.origin.pushurl", &bare]).unwrap();
    }
    for repo_dir in [&a_dir, &b_dir] {
        testing::commit_all(repo_dir, "prepare release fixture");
    }
    for repo in [&a, &b] {
        Git::run(&repo.dir, &["push", "-q", "origin", "main", "--tags"]).unwrap();
    }
    vec![a, b]
}

#[cfg(test)]
mod tests {
    use super::whole_release_fleet;

    #[test]
    fn test_usage() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("fleet");
        let mut candidate = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let binary = loop {
            let probe = candidate.join("lele-release");
            if probe.is_file() {
                break probe;
            }
            assert!(candidate.pop());
        };

        let repos = whole_release_fleet(&root, &binary.to_string_lossy());

        assert_eq!(repos.len(), 2);
        assert!(root.join("a/Cargo.lock").exists());
    }
}
