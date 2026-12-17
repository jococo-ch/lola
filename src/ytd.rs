use crate::budget::Budget;
use crate::close::close_xml::get_balances_from;
use polars::prelude::DataFrame;
use std::collections::HashMap;
use std::error::Error;

/// Account that is not part of the budget and is ignored
const IGNORED_ACCOUNT: &str = "8900";

/// Calculates the year-to-date net amount per post key up to and including `month` (`yyyymm`).
pub fn ytd_for_month(
    journal: &DataFrame,
    budget: &Budget,
    month: &str,
) -> Result<HashMap<String, f64>, Box<dyn Error>> {
    let balances = get_balances_from(journal, month)?;
    let accounts = balances.column("Account")?.str()?;
    let amounts = balances.column("Balance")?.f64()?;
    let mut ytd = HashMap::new();
    for (account, balance) in accounts.iter().zip(amounts.iter()) {
        let (Some(account), Some(balance)) = (account, balance) else {
            continue;
        };
        if account == IGNORED_ACCOUNT {
            continue;
        }
        let (key, post) = budget.get_post_entry_by_account(account).ok_or_else(|| {
            format!("Account {account} is not considered in the budget definition")
        })?;
        let factor = f64::from(i32::try_from(post.factor)?);
        *ytd.entry(key.clone()).or_insert(0.0) += balance * factor;
    }
    Ok(ytd)
}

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
