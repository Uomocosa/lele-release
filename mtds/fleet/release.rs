use crate::Error;
use crate::Logging;
use crate::basic;
use crate::fleet::Fleet;

pub fn release(
    fleet: &Fleet,
    level: basic::enums::Bump,
    selection: &basic::enums::Selection,
    dry_run: bool,
    no_install: bool,
) -> Result<(), Error> {
    let steps = fleet.select_steps(fleet.plan(level)?, selection)?;
    if steps.is_empty() {
        println!("nothing to release — every repo matches its tag and every pin is current");
        return Ok(());
    }
    let mut refusals: Vec<basic::structs::ReadinessRefusal> = Vec::new();
    for step in &steps {
        let repo = fleet.repo_named(&step.repo)?;
        refusals.extend(repo.readiness_refusals(fleet));
    }
    Fleet::print_refusals(&refusals);
    if !refusals.is_empty() {
        return Err(Error::NotReady { refusals });
    }
    tracing::debug!(
        repos = steps.len(),
        "preflight: cheap phase passed, starting gates"
    );
    for step in &steps {
        let repo = fleet.repo_named(&step.repo)?;
        repo.run_just_gate().map_err(|error| {
            tracing::warn!(repo = %repo.name, %error, "preflight: gate refused");
            eprintln!(
                "gate failed in {}; see {} (filter: repo={})",
                repo.name,
                Logging::log_file().display(),
                repo.name
            );
            error
        })?;
        println!("preflight ✓ {:<28} clean · main · in sync", repo.name);
    }
    println!();
    println!("AFFECTED ({})", steps.len());
    for step in &steps {
        println!(
            "  {:<28} {} -> {}   ({})",
            step.repo, step.current, step.next, step.reason
        );
    }
    if dry_run {
        println!();
        for step in &steps {
            let repo = fleet.repo_named(&step.repo)?;
            Fleet::print_relinked_pins(&fleet.relink_tag_pins(repo, true)?);
        }
        println!("dry run: nothing written");
        if steps.iter().any(|step| step.repo == "lele-release") {
            if no_install {
                println!("install: skipped (--no-install)");
            } else {
                println!("install: lele-release via just install (after all repos)");
            }
        }
        return Ok(());
    }
    println!();
    let (completed, loop_error) = fleet.run_release_loop(&steps);
    let mut pending_error: Option<Error> = None;
    if loop_error.is_none() {
        match Fleet::try_from(fleet.root.as_path()) {
            Ok(fresh) => match fresh.plan(level) {
                Ok(remaining) => {
                    if remaining.is_empty() {
                        match fresh.refuse_dirty_after_release(&completed) {
                            Ok(()) => println!("done: nothing left behind"),
                            Err(error) => pending_error = Some(error),
                        }
                    } else {
                        let names: Vec<String> =
                            remaining.iter().map(|step| step.repo.clone()).collect();
                        println!(
                            "note: {} repo(s) still pending: {}",
                            remaining.len(),
                            names.join(", ")
                        );
                    }
                }
                Err(error) => pending_error = Some(error),
            },
            Err(error) => pending_error = Some(error),
        }
    }
    let (installed, install_error) = fleet.install_self(&completed, no_install);
    if !installed {
        fleet.warn_if_behind();
    }
    if let Some(error) = loop_error {
        return Err(error);
    }
    if let Some(error) = pending_error {
        return Err(error);
    }
    if let Some(error) = install_error {
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use semver::Version;

    use super::release;
    use crate::Error;
    use crate::Fleet;
    use crate::Git;
    use crate::Logging;
    use crate::basic;
    use crate::testing;

    const REFUSAL_MARKER: &str = "LELE_RELEASE_TEST_ALL_REFUSALS";
    const MARKER_JUSTFILE: &str =
        "fmt:\n    @touch gate-ran\nlint:\n    @touch gate-ran\ntest:\n    @touch gate-ran\n";
    const RELEASE_MARKER: &str = "LELE_RELEASE_TEST_WHOLE_RELEASE";
    const RELEASE_BINARY: &str = "LELE_RELEASE_TEST_BINARY";

    #[test]
    fn reports_every_refusal_before_running_gates() {
        let Ok(dir) = std::env::var(REFUSAL_MARKER) else {
            let tmp = tempfile::tempdir().unwrap();
            let fleet_dir = tmp.path().join("fleet");
            let state = tmp.path().join("state");
            let child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "mtds::fleet::release::tests::reports_every_refusal_before_running_gates",
                    "--nocapture",
                ])
                .env(REFUSAL_MARKER, &fleet_dir)
                .env("HOME", tmp.path())
                .env("XDG_CONFIG_HOME", tmp.path().join(".config"))
                .env("XDG_STATE_HOME", &state)
                .env("GIT_CONFIG_GLOBAL", tmp.path().join(".gitconfig"))
                .env("LELE_RELEASE_LOG", "trace")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            let log = std::fs::read_to_string(state.join("lele-release/lele-release.log"))
                .unwrap_or_default();
            assert!(child.status.success(), "{stdout}\n{stderr}\n{log}");
            assert!(stdout.contains("NOT READY"), "{stdout}\n{log}");
            assert!(stdout.contains("dirty-repo"), "{stdout}\n{log}");
            assert!(stdout.contains("clean tree"), "{stdout}\n{log}");
            assert!(stdout.contains("other-branch"), "{stdout}\n{log}");
            assert!(stdout.contains("branch"), "{stdout}\n{log}");
            for name in ["dirty-repo", "other-branch"] {
                assert!(
                    !fleet_dir.join(name).join("gate-ran").exists(),
                    "gate ran in {name}\n{log}"
                );
            }
            assert!(!log.contains("preflight: gate run"), "{log}");
            return;
        };

        let _ = Logging::init();
        let root = Path::new(&dir);
        std::fs::create_dir_all(root).unwrap();
        let mut repos = Vec::new();
        for name in ["dirty-repo", "other-branch"] {
            let repo_dir = root.join(name);
            let repo = testing::committed_repo(&repo_dir, name, Version::new(0, 0, 1), None);
            std::fs::write(repo_dir.join("justfile"), MARKER_JUSTFILE).unwrap();
            let origin = testing::bare_origin(root, name);
            testing::push_main_and_tags(&repo, &origin);
            repos.push(repo);
        }
        std::fs::write(root.join("dirty-repo/untracked.txt"), "untracked\n").unwrap();
        Git::run(
            &root.join("other-branch"),
            &["checkout", "-q", "-b", "feature/test"],
        )
        .unwrap();
        let fleet = testing::fleet(root, repos, Vec::new());

        let result = release(
            &fleet,
            basic::enums::Bump::Patch,
            &basic::enums::Selection::All,
            true,
            true,
        );

        assert!(matches!(result, Err(Error::NotReady { .. })), "{result:?}");
    }

    #[test]
    fn whole_release_bumps_commits_tags_and_pushes_both_repos() {
        let Ok(dir) = std::env::var(RELEASE_MARKER) else {
            let tmp = tempfile::tempdir().unwrap();
            let fleet_dir = tmp.path().join("fleet");
            let state = tmp.path().join("state");
            let binary = std::iter::successors(std::env::current_exe().unwrap().parent(), |dir| {
                dir.parent()
            })
            .map(|dir| dir.join("lele-release"))
            .find(|probe| probe.is_file())
            .unwrap();
            let child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "mtds::fleet::release::tests::whole_release_bumps_commits_tags_and_pushes_both_repos",
                    "--nocapture",
                ])
                .env(RELEASE_MARKER, &fleet_dir)
                .env(RELEASE_BINARY, &binary)
                .env("HOME", tmp.path())
                .env("XDG_CONFIG_HOME", tmp.path().join(".config"))
                .env("XDG_STATE_HOME", &state)
                .env("GIT_CONFIG_GLOBAL", tmp.path().join(".gitconfig"))
                .env("LELE_RELEASE_LOG", "debug")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            let log = std::fs::read_to_string(state.join("lele-release/lele-release.log"))
                .unwrap_or_default();
            assert!(child.status.success(), "{stdout}\n{stderr}\n{log}");
            for name in ["a", "b"] {
                assert!(
                    log.contains(&format!("repo={name}")),
                    "no log lines for {name}: {log}"
                );
            }
            assert!(log.contains("release: push"), "{log}");
            return;
        };

        let _ = Logging::init();
        let binary = std::env::var(RELEASE_BINARY).unwrap();
        let root = Path::new(&dir);
        let repos = testing::whole_release_fleet(root, &binary);
        let a_dir = &repos[0].dir;
        let b_dir = &repos[1].dir;
        let origin_a = root.join("origins/a.git");
        let origin_b = root.join("origins/b.git");

        let committed = Git::output(a_dir, &["show", "HEAD:Cargo.toml"]).unwrap();
        assert!(
            committed.contains("git = \"https://example.com/b\""),
            "{committed}"
        );
        assert!(committed.contains("tag = \"v0.0.1\""), "{committed}");
        assert!(!committed.contains("path ="), "{committed}");

        let fleet = <Fleet as TryFrom<&Path>>::try_from(root).unwrap();
        let result = release(
            &fleet,
            basic::enums::Bump::Patch,
            &basic::enums::Selection::All,
            false,
            true,
        );

        assert!(result.is_ok(), "{result:?}");
        for (name, dir, origin) in [("a", a_dir, &origin_a), ("b", b_dir, &origin_b)] {
            let manifest = Git::output(dir, &["show", "HEAD:Cargo.toml"]).unwrap();
            assert!(manifest.contains("version = \"0.0.2\""), "{manifest}");
            let tags = Git::output(dir, &["tag", "--list"]).unwrap();
            assert!(tags.contains("v0.0.2"), "{name}: {tags}");
            let pushed = Git::output(origin, &["tag", "--list"]).unwrap();
            assert!(pushed.contains("v0.0.2"), "{name}: {pushed}");
            let head = Git::output(dir, &["rev-parse", "HEAD"]).unwrap();
            let origin_head = Git::output(origin, &["rev-parse", "main"]).unwrap();
            assert_eq!(head, origin_head, "{name}");
        }
        let pinned = Git::output(a_dir, &["show", "HEAD:Cargo.toml"]).unwrap();
        assert!(
            pinned.contains("git = \"https://example.com/b\""),
            "{pinned}"
        );
        assert!(pinned.contains("tag = \"v0.0.2\""), "{pinned}");
        assert!(!pinned.contains("path ="), "{pinned}");
        let sha = Git::output(b_dir, &["rev-parse", "v0.0.2^{commit}"]).unwrap();
        let lock = Git::output(a_dir, &["show", "HEAD:Cargo.lock"]).unwrap();
        assert!(
            lock.contains(&format!("git+https://example.com/b?tag=v0.0.2#{sha}")),
            "{lock}"
        );
        let working = std::fs::read_to_string(a_dir.join("Cargo.toml")).unwrap();
        assert!(working.contains("path = \"../b\""), "{working}");
        assert!(!working.contains("tag ="), "{working}");
        std::fs::remove_file(a_dir.join("Cargo.toml")).unwrap();
        Git::run(a_dir, &["checkout", "-q", "--", "Cargo.toml"]).unwrap();
        let smudged = std::fs::read_to_string(a_dir.join("Cargo.toml")).unwrap();
        assert!(smudged.contains("path = \"../b\""), "{smudged}");
        let status = Git::output(a_dir, &["status", "--porcelain"]).unwrap();
        assert!(status.is_empty(), "{status}");
    }

    #[test]
    fn test_usage() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = testing::committed_repo(
            &tmp.path().join("probe"),
            "probe",
            Version::new(0, 0, 2),
            Some("v0.0.2"),
        );
        let fleet = testing::fleet(tmp.path(), vec![repo], Vec::new());

        let result = release(
            &fleet,
            basic::enums::Bump::Patch,
            &basic::enums::Selection::All,
            true,
            true,
        );

        assert!(result.is_ok());
    }
}
