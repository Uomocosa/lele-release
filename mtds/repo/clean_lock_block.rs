use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::BuildHasher;

use crate::repo::Repo;

#[must_use]
pub fn clean_lock_block<S: BuildHasher>(
    current: &Repo,
    block: &str,
    sources: &HashMap<String, (String, String), S>,
) -> String {
    let Some(name) = block
        .lines()
        .find_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"'))
    else {
        return block.to_string();
    };
    let current_version = current.version.to_string();
    let is_name_in_current_repo = current.packages.iter().any(|package| package.name == name);
    let foreign = sources.get(name);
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
        Some((current_version, None))
    } else {
        foreign.map(|(version, source)| (version.clone(), Some(source.clone())))
    };
    let Some((version, source)) = desired else {
        tracing::debug!(repo = %current.name, dependency = name, "lock clean: no sibling, pass through");
        return block.to_string();
    };
    tracing::debug!(
        repo = %current.name,
        dependency = name,
        version = %version,
        source = ?source,
        is_current,
        sibling_found = true,
        "lock clean dependency"
    );
    let mut out = String::new();
    for line in block.lines() {
        if line.starts_with("source = ") {
            continue;
        }
        if line.starts_with("version = ") {
            let _ = writeln!(out, "version = \"{version}\"");
            if let Some(source) = &source {
                let _ = writeln!(out, "source = \"{source}\"");
            }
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

    use super::clean_lock_block;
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

        let cleaned = clean_lock_block(&repo, BLOCK, &testing::fleet_lock_sources());

        assert!(cleaned.contains("version = \"0.0.2\""), "{cleaned}");
        assert!(!cleaned.contains("source = "), "{cleaned}");

        let sources = testing::fleet_lock_sources();
        let snake_case = testing::repo(
            "lele-snake-case",
            Path::new("/nonexistent/lele-snake-case"),
            "",
            "lele-snake-case",
            Version::new(0, 0, 2),
        );

        let foreign = clean_lock_block(&snake_case, FOREIGN_BLOCK, &sources);
        let (foreign_version, foreign_source) = &sources["lele-snake-case"];
        assert!(
            foreign.contains(&format!("version = \"{foreign_version}\"")),
            "{foreign}"
        );
        assert!(
            foreign.contains(&format!("source = \"{foreign_source}\"")),
            "{foreign}"
        );

        let current = clean_lock_block(&snake_case, CURRENT_BLOCK, &sources);
        assert!(current.contains("version = \"0.0.2\""), "{current}");
        assert!(!current.contains("source = "), "{current}");
    }
}
