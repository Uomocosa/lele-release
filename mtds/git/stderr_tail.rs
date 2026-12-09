use crate::constants;

pub fn stderr_tail(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .rev()
        .take(constants::STDERR_TAIL_LINES)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::stderr_tail;

    #[test]
    fn test_usage() {
        let tail = stderr_tail(b"first\nsecond\nthird\nfourth\nfifth\nsixth\nseventh\n");
        assert_eq!(tail, "third\nfourth\nfifth\nsixth\nseventh");
    }
}
