use crate::basic;

pub fn print_refusals(refusals: &[basic::structs::ReadinessRefusal]) {
    if refusals.is_empty() {
        return;
    }
    tracing::warn!(count = refusals.len(), "preflight: printing refusals");
    println!();
    println!(
        "NOT READY ({}): every selected repo was checked",
        refusals.len()
    );
    println!("{:<28} {:<16} DETAIL", "REPO", "CHECK");
    for refusal in refusals {
        println!(
            "{:<28} {:<16} {}",
            refusal.repo, refusal.check, refusal.detail
        );
        tracing::warn!(
            repo = %refusal.repo,
            check = %refusal.check,
            detail = %refusal.detail,
            "preflight refusal"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::print_refusals;
    use crate::basic;

    #[test]
    fn test_usage() {
        let refusal = basic::structs::ReadinessRefusal {
            repo: String::from("probe"),
            check: String::from("branch"),
            detail: String::from("expected main"),
        };

        let refusals = vec![refusal];
        print_refusals(&[]);
        print_refusals(&refusals);
        assert_eq!(
            refusals.first().map(|refusal| refusal.check.as_str()),
            Some("branch")
        );
    }
}
