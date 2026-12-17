#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::tests::read_budget_from_samples;
    use crate::test_fixtures::journal_df_01;
    use crate::ytd::YtdFigures;
    use polars::prelude::DataFrame;
    use rstest::rstest;

    fn report_for(journal: &DataFrame, month: &str) -> Sheet {
        let budget = read_budget_from_samples();
        let ytd = YtdFigures::compute(journal, &budget, month).expect("can compute ytd");
        build_report(&budget, &ytd)
    }

    fn text(value: &str) -> Option<Content> {
        Some(Content::Text(value.to_string()))
    }

    #[rstest]
    fn title_row_has_budget_months_and_remaining(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202502");
        let titles: Vec<Option<Content>> =
            (1..=4).map(|c| sheet.content_at(0, c).cloned()).collect();
        assert_eq!(
            titles,
            vec![
                text("Budget 2025"),
                text("1.1.-31.1.25"),
                text("1.1.-28.2.25"),
                text("Verbleibend"),
            ]
        );
    }
}
