//! German log messages about the written budget ytd report.

use crate::report::Sheet;
use std::path::Path;

/// German message stating that the report `sheet` was written to `path`, naming its months.
pub fn written_message(_path: &Path, _sheet: &Sheet) -> String {
    String::new()
}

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
    use crate::budget::tests::read_budget_from_samples;
    use crate::report::build_report;
    use crate::test_fixtures::journal_df_01;
    use crate::ytd::YtdFigures;
    use rstest::rstest;

    fn sample_report(month: &str) -> Sheet {
        let budget = read_budget_from_samples();
        let ytd = YtdFigures::compute(&journal_df_01(), &budget, month).expect("can compute ytd");
        build_report(&budget, &ytd)
    }

    #[test]
    fn written_message_names_file_sheet_and_months() {
        let sheet = sample_report("202511");
        assert_eq!(
            written_message(
                Path::new("LoLa_BudgetYTD_2511_20251217_224536.xlsx"),
                &sheet
            ),
            "Bericht «LoLa_BudgetYTD» nach LoLa_BudgetYTD_2511_20251217_224536.xlsx geschrieben, \
             Blatt «2025 Total» mit 11 Monaten (1.1.-31.1.25 bis 1.1.-30.11.25)."
        );
    }

    #[test]
    fn written_message_uses_singular_for_january() {
        let sheet = sample_report("202501");
        assert_eq!(
            written_message(
                Path::new("LoLa_BudgetYTD_2501_20250210_120000.xlsx"),
                &sheet
            ),
            "Bericht «LoLa_BudgetYTD» nach LoLa_BudgetYTD_2501_20250210_120000.xlsx geschrieben, \
             Blatt «2025 Total» mit 1 Monat (1.1.-31.1.25)."
        );
    }

    #[rstest]
    #[case(19_255.36, "19'255.36")]
    #[case(-446.0, "-446.00")]
    #[case(1_234_567.891, "1'234'567.89")]
    #[case(-0.004, "0.00")]
    fn amounts_have_swiss_thousands_separators(#[case] amount: f64, #[case] expected: &str) {
        assert_eq!(format_amount(amount), expected);
    }
}
