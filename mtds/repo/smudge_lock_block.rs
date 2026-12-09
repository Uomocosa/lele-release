use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::BuildHasher;

use crate::repo::Repo;

#[must_use]
pub fn smudge_lock_block<S: BuildHasher>(
    current: &Repo,
    block: &str,
    versions: &HashMap<String, String, S>,
) -> String {
    let Some(name) = block
        .lines()
        .find_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"'))
    else {
        return block.to_string();
    };
    let current_version = current.version.to_string();
    let is_name_in_current_repo = current.packages.iter().any(|package| package.name == name);
    let foreign = versions.get(name);
    let is_ambiguous = is_name_in_current_repo && foreign.is_some();
    let is_current = if is_ambiguous {
        let has_no_source = !block.lines().any(|line| line.starts_with("source = "));
        let block_version = block
            .lines()
            .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'));
        has_no_source && block_version == Some(current_version.as_str())
    } else {
        is_name_in_current_repo
    };
    let desired = if is_current {
        Some(current_version)
    } else {
        foreign.cloned()
    };
    let Some(version) = desired else {
        tracing::debug!(repo = %current.name, dependency = name, "lock smudge: no sibling, pass through");
        return block.to_string();
    };
    tracing::debug!(
        repo = %current.name,
        dependency = name,
        version = %version,
        is_current,
        sibling_found = true,
        "lock smudge dependency"
    );
    let mut out = String::new();
    for line in block.lines() {
        if line.starts_with("source = ") {
            continue;
        }
        if line.starts_with("version = ") {
            let _ = writeln!(out, "version = \"{version}\"");
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use semver::Version;

    use super::smudge_lock_block;
    use crate::testing;

    const BLOCK: &str = "[[package]]\nname = \"probe\"\nversion = \"0.0.1\"\nsource = \"git+https://example.com/probe\"\n";
    const FOREIGN_BLOCK: &str = "[[package]]\nname = \"lele-snake-case\"\nversion = \"0.1.0\"\n";
    const CURRENT_BLOCK: &str = "[[package]]\nname = \"lele-snake-case\"\nversion = \"0.0.2\"\n";

    #[test]
    fn test_usage() {
        let repo = testing::repo(
            "probe",
            Path::new("/nonexistent/probe"),
            "",
            "probe",
            Version::new(0, 0, 2),
        );

        let smudged = smudge_lock_block(&repo, BLOCK, &testing::fleet_lock_versions());

        assert!(smudged.contains("version = \"0.0.2\""), "{smudged}");
        assert!(!smudged.contains("source = "), "{smudged}");

        let versions = testing::fleet_lock_versions();
        let snake_case = testing::repo(
            "lele-snake-case",
            Path::new("/nonexistent/lele-snake-case"),
            "",
            "lele-snake-case",
            Version::new(0, 0, 2),
        );

        let foreign = smudge_lock_block(&snake_case, FOREIGN_BLOCK, &versions);
        let foreign_version = &versions["lele-snake-case"];
        assert!(
            foreign.contains(&format!("version = \"{foreign_version}\"")),
            "{foreign}"
        );

        let current = smudge_lock_block(&snake_case, CURRENT_BLOCK, &versions);
        assert!(current.contains("version = \"0.0.2\""), "{current}");
    }
}
