use std::path::Path;

use toml_edit::{DocumentMut, Item};

use crate::Error;
use crate::basic;
use crate::fleet::Fleet;

pub fn clean_manifest_section(
    fleet: &Fleet,
    document: &mut DocumentMut,
    section: &str,
    base: &Path,
    current: &str,
) -> Result<bool, Error> {
    let Some(table) = Fleet::dependency_table_mut(document, section) else {
        return Ok(false);
    };
    let keys: Vec<String> = table.iter().map(|(key, _)| key.to_string()).collect();
    let mut touched = false;
    for key in keys {
        let Some(entry) = table.get_mut(&key).and_then(Item::as_table_like_mut) else {
            continue;
        };
        let form = Fleet::pin_form(entry);
        tracing::debug!(dependency = %key, form = ?form, "clean: dependency form");
        let Some(path) = entry.get("path").and_then(Item::as_str).map(str::to_string) else {
            continue;
        };
        let Some(dependency) = Fleet::resolve_repo(&fleet.repos, base, &path) else {
            tracing::debug!(dependency = %key, path = %path, "clean: no sibling found, pass through");
            continue;
        };
        if dependency.name == current {
            tracing::debug!(dependency = %key, path = %path, "clean: same repo, pass through");
            continue;
        }
        let (is_tag, value) = dependency.tag_or_pushed_rev()?;
        let url = dependency.url.trim_end_matches(".git").to_string();
        let output_form = if is_tag {
            Fleet::form_label(&basic::enums::PinForm::Tag(value.clone()))
        } else {
            Fleet::form_label(&basic::enums::PinForm::Rev(value.clone()))
        };
        tracing::debug!(
            repo = %current,
            dependency = %dependency.name,
            key = %key,
            from = %path,
            to = %output_form,
            sibling = %dependency.dir.display(),
            sibling_exists = dependency.dir.exists(),
            "clean dependency"
        );
        entry.remove("path");
        entry.insert("git", toml_edit::value(url));
        if is_tag {
            entry.insert("tag", toml_edit::value(value));
        } else {
            entry.insert("rev", toml_edit::value(value));
        }
        touched = true;
    }
    Ok(touched)
}

#[cfg(test)]
mod tests {
    use semver::Version;
    use toml_edit::DocumentMut;

    use super::clean_manifest_section;
    use crate::testing;

    #[test]
    fn test_usage() {
        let tmp = tempfile::tempdir().unwrap();
        let dependent_dir = tmp.path().join("dependent");
        let dependent = testing::committed_repo(
            &dependent_dir,
            "dependent",
            Version::new(0, 0, 1),
            Some("v0.0.1"),
        );
        let dependency = testing::committed_repo(
            &tmp.path().join("dep"),
            "dep",
            Version::new(0, 0, 2),
            Some("v0.0.2"),
        );
        let fleet = testing::fleet(tmp.path(), vec![dependent, dependency], Vec::new());
        let mut document: DocumentMut = "[dependencies]\ndep = { path = \"../dep\" }\n"
            .parse()
            .unwrap();

        let touched = clean_manifest_section(
            &fleet,
            &mut document,
            "dependencies",
            &dependent_dir,
            "dependent",
        )
        .unwrap();

        assert!(touched);
        let text = document.to_string();
        assert!(text.contains("tag = \"v0.0.2\""), "{text}");
        assert!(!text.contains("path ="), "{text}");
    }
}
