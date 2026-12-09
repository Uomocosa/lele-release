use crate::Error;
use crate::basic;
use crate::fleet::Fleet;
use crate::git::Git;
use crate::repo::Repo;

pub fn readiness_refusals(repo: &Repo, fleet: &Fleet) -> Vec<basic::structs::ReadinessRefusal> {
    let mut refusals = Vec::new();
    tracing::debug!(repo = %repo.name, "preflight: cheap phase start");
    if let Err(error) = Git::output(&repo.dir, &["fetch", "--quiet", "origin"]) {
        tracing::debug!(repo = %repo.name, %error, "preflight: fetch failed, using local refs");
    }
    repo.collect_refusal(&mut refusals, "clean tree", repo.refuse_unclean_tree(fleet));

    match Git::output(&repo.dir, &["rev-parse", "--abbrev-ref", "HEAD"]) {
        Ok(branch) => {
            tracing::debug!(repo = %repo.name, branch = %branch, "preflight: branch check");
            let outcome = if branch == "main" {
                Ok(())
            } else {
                Err(Error::Refused(format!(
                    "on branch `{branch}`, expected `main`"
                )))
            };
            repo.collect_refusal(&mut refusals, "branch", outcome);
        }
        Err(error) => repo.collect_refusal(&mut refusals, "branch", Err(error)),
    }

    let counts = Git::output(
        &repo.dir,
        &["rev-list", "--left-right", "--count", "origin/main...HEAD"],
    );
    match counts {
        Ok(counts) => {
            let mut numbers = counts.split_whitespace();
            let behind = numbers.next().unwrap_or("?");
            let ahead = numbers.next().unwrap_or("?");
            tracing::debug!(repo = %repo.name, behind, ahead, "preflight: sync count check");
            let outcome = if behind == "0" && ahead == "0" {
                Ok(())
            } else {
                Err(Error::Refused(format!(
                    "not in sync with origin/main (behind {behind}, ahead {ahead})"
                )))
            };
            repo.collect_refusal(&mut refusals, "sync", outcome);
        }
        Err(error) => repo.collect_refusal(&mut refusals, "sync", Err(error)),
    }

    match repo.latest_tag() {
        Ok(latest) => {
            tracing::debug!(repo = %repo.name, version = %repo.version, ?latest, "preflight: tag/version check");
            let outcome = latest.map_or(Ok(()), |tag| {
                let tagged = tag.trim_start_matches('v');
                if tagged == repo.version.to_string() {
                    Ok(())
                } else {
                    Err(Error::Refused(format!(
                        "manifest version {} does not match tag {tag}",
                        repo.version
                    )))
                }
            });
            repo.collect_refusal(&mut refusals, "tag/version", outcome);
        }
        Err(error) => repo.collect_refusal(&mut refusals, "tag/version", Err(error)),
    }
    tracing::debug!(
        repo = %repo.name,
        refusals = refusals.len(),
        "preflight: cheap phase done"
    );
    refusals
}

#[cfg(test)]
mod tests {
    use semver::Version;

    use super::readiness_refusals;
    use crate::testing;

    #[test]
    fn test_usage() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = testing::committed_repo(
            &tmp.path().join("probe"),
            "probe",
            Version::new(0, 0, 1),
            None,
        );
        let fleet = testing::fleet(tmp.path(), vec![repo], Vec::new());
        let repo = fleet.repos.first().unwrap();

        let clean = readiness_refusals(repo, &fleet);
        std::fs::write(repo.dir.join("dirty.txt"), "x").unwrap();
        let dirty = readiness_refusals(repo, &fleet);

        assert!(
            clean.iter().all(|refusal| refusal.check == "sync"),
            "{clean:?}"
        );
        assert!(
            dirty.iter().any(|refusal| refusal.check == "clean tree"),
            "{dirty:?}"
        );
    }
}
