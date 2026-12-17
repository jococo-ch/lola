//! German log messages about the written budget ytd report.

/// Formats `amount` with two decimals and apostrophes as thousands separators, e.g. `19'255.36`
fn format_amount(_amount: f64) -> String {
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(19_255.36, "19'255.36")]
    #[case(-446.0, "-446.00")]
    #[case(1_234_567.891, "1'234'567.89")]
    #[case(-0.004, "0.00")]
    fn amounts_have_swiss_thousands_separators(#[case] amount: f64, #[case] expected: &str) {
        assert_eq!(format_amount(amount), expected);
    }
}
