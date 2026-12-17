//! German log messages about the written budget ytd report.

use crate::report::{ColKind, Content, NET_RESULT, OPERATING_RESULT, Sheet};
use std::path::Path;

/// German message stating that the report `sheet` was written to `path`, naming its months.
pub fn written_message(path: &Path, sheet: &Sheet) -> String {
    let titles = month_titles(sheet);
    let months = match titles.as_slice() {
        [] => String::new(),
        [single] => format!(" mit 1 Monat ({single})"),
        [first, .., last] => format!(" mit {} Monaten ({first} bis {last})", titles.len()),
    };
    format!(
        "Bericht «LoLa_BudgetYTD» nach {} geschrieben, Blatt «{}»{months}.",
        path.display(),
        sheet.name
    )
}

/// German message stating that the PDF was exported to `path`.
pub fn pdf_written_message(path: &Path) -> String {
    format!("PDF nach {} exportiert.", path.display())
}

/// German warning stating that the PDF could not be exported because of `reason`.
pub fn pdf_failed_message(reason: &str) -> String {
    format!("Warnung: PDF konnte nicht exportiert werden ({reason}).")
}

/// German message with the operating and net result of the latest month.
pub fn result_message(sheet: &Sheet) -> String {
    let latest_col = sheet
        .col_kinds
        .iter()
        .rposition(|kind| *kind == ColKind::Month)
        .and_then(|col| u16::try_from(col).ok())
        .unwrap_or_default();
    let latest_title = match sheet.content_at(0, latest_col) {
        Some(Content::Text(title)) => title.as_str(),
        _ => "",
    };
    let value = |label: &str, col: u16| {
        sheet
            .row_of(label)
            .map_or(0.0, |row| sheet.value_at(row, col))
    };
    format!(
        "Stand {latest_title}: {OPERATING_RESULT} {} (Budget {}), {NET_RESULT} {}.",
        format_amount(value(OPERATING_RESULT, latest_col)),
        format_amount(value(OPERATING_RESULT, 1)),
        format_amount(value(NET_RESULT, latest_col)),
    )
}

/// The titles of the month columns, e.g. `1.1.-31.1.25`
fn month_titles(sheet: &Sheet) -> Vec<String> {
    sheet
        .col_kinds
        .iter()
        .enumerate()
        .filter(|(_, kind)| **kind == ColKind::Month)
        .filter_map(
            |(col, _)| match sheet.content_at(0, u16::try_from(col).ok()?) {
                Some(Content::Text(title)) => Some(title.clone()),
                _ => None,
            },
        )
        .collect()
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

    #[test]
    fn result_message_shows_operating_and_net_result_of_the_latest_month() {
        let sheet = sample_report("202511");
        assert_eq!(
            result_message(&sheet),
            "Stand 1.1.-30.11.25: Betriebs-Gew./Verl. 1'000.00 (Budget -1'516.37), \
             Rein-Gew./-Verlust 1'000.00."
        );
    }

    #[test]
    fn pdf_written_message_names_the_file() {
        assert_eq!(
            pdf_written_message(Path::new("LoLa_BudgetYTD_2611_20261217_230217.pdf")),
            "PDF nach LoLa_BudgetYTD_2611_20261217_230217.pdf exportiert."
        );
    }

    #[test]
    fn pdf_failed_message_is_a_warning_with_the_reason() {
        assert_eq!(
            pdf_failed_message("soffice konnte nicht gestartet werden"),
            "Warnung: PDF konnte nicht exportiert werden (soffice konnte nicht gestartet werden)."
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
