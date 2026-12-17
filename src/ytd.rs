#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::tests::read_budget_from_samples;
    use crate::test_fixtures::journal_df_01;
    use polars::prelude::DataFrame;
    use rstest::rstest;
    use std::collections::HashMap;

    #[rstest]
    fn ytd_for_month_aggregates_net_balances_per_post(journal_df_01: DataFrame) {
        let budget = read_budget_from_samples();
        let actual = ytd_for_month(&journal_df_01, &budget, "202505").expect("can compute ytd");
        let expected = HashMap::from([("E30".to_string(), 1200.0), ("E360".to_string(), -200.0)]);
        assert_eq!(actual, expected);
    }
}
