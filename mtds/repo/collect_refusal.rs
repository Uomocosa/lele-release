use crate::Error;
use crate::basic;
use crate::repo::Repo;

pub fn collect_refusal(
    repo: &Repo,
    refusals: &mut Vec<basic::structs::ReadinessRefusal>,
    check: &str,
    outcome: Result<(), Error>,
) {
    match outcome {
        Ok(()) => tracing::debug!(repo = %repo.name, check, "preflight: check passed"),
        Err(error) => {
            let detail = error.with_causes();
            tracing::warn!(repo = %repo.name, check, detail = %detail, "preflight: check refused");
            refusals.push(basic::structs::ReadinessRefusal {
                repo: repo.name.clone(),
                check: check.to_string(),
                detail,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use semver::Version;

    use crate::Error;
    use crate::basic;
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
        let mut refusals = Vec::new();

        repo.collect_refusal(&mut refusals, "branch", Ok(()));
        repo.collect_refusal(
            &mut refusals,
            "clean tree",
            Err(Error::Refused(String::from("dirty.txt"))),
        );

        assert_eq!(refusals.len(), 1);
        assert_eq!(
            refusals.first(),
            Some(&basic::structs::ReadinessRefusal {
                repo: String::from("probe"),
                check: String::from("clean tree"),
                detail: String::from("dirty.txt"),
            })
        );
    }
}
