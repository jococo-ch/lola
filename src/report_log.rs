//! German log messages about the written budget ytd report.

/// Formats `amount` with two decimals and apostrophes as thousands separators, e.g. `19'255.36`
fn format_amount(amount: f64) -> String {
    let formatted = format!("{:.2}", amount.abs());
    let (integer, decimals) = formatted.split_once('.').unwrap_or((&formatted, "00"));
    let mut grouped = String::new();
    for (i, digit) in integer.chars().enumerate() {
        if i > 0 && (integer.len() - i) % 3 == 0 {
            grouped.push('\'');
        }
        grouped.push(digit);
    }
    let sign = if formatted.trim_start_matches(['0', '.']).is_empty() || amount >= 0.0 {
        ""
    } else {
        "-"
    };
    format!("{sign}{grouped}.{decimals}")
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
