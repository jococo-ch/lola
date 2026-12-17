use crate::budget::Budget;
use crate::close::close_xml::get_balances_from;
use polars::prelude::DataFrame;
use std::collections::HashMap;
use std::error::Error;

/// Account that is not part of the budget and is ignored
const IGNORED_ACCOUNT: &str = "8900";

/// Year-to-date net amounts per post for every month of a year up to the closing month.
pub struct YtdFigures {
    /// the year as `yyyy`
    pub year: String,
    /// number of months, i.e. the closing month (1 = January)
    pub months: u32,
    /// the amounts per post key, one map per month (index 0 = January)
    values: Vec<HashMap<String, f64>>,
}

impl YtdFigures {
    /// Computes the figures for every month from January up to and including `month` (`yyyymm`).
    pub fn compute(
        journal: &DataFrame,
        budget: &Budget,
        month: &str,
    ) -> Result<YtdFigures, Box<dyn Error>> {
        let year = month[0..4].to_string();
        let months: u32 = month[4..6].parse()?;
        let values = (1..=months)
            .map(|m| ytd_for_month(journal, budget, &format!("{year}{m:02}")))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(YtdFigures {
            year,
            months,
            values,
        })
    }

    /// The year-to-date amount of the post with key `post` at the end of `month` (1 = January).
    pub fn value(&self, post: &str, month: u32) -> f64 {
        month
            .checked_sub(1)
            .and_then(|i| self.values.get(i as usize))
            .and_then(|amounts| amounts.get(post))
            .copied()
            .unwrap_or(0.0)
    }
}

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
    // the order of summing up varies, rounding makes the figures reproducible
    for amount in ytd.values_mut() {
        *amount = round_to_cents(*amount);
    }
    Ok(ytd)
}

/// Rounds `amount` to cents
fn round_to_cents(amount: f64) -> f64 {
    (amount * 100.0).round() / 100.0
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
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

    #[rstest]
    fn ytd_figures_are_rounded_to_cents() {
        let journal = polars::df!(
            "Date" => ["2025-01-02", "2025-01-03"],
            "Description" => ["Posting 1", "Posting 2"],
            "Debit" => ["10100", "10100"],
            "Credit" => ["30100", "30100"],
            "Amount" => [0.1, 0.2],
        )
        .expect("valid journal");
        let budget = read_budget_from_samples();
        let ytd = YtdFigures::compute(&journal, &budget, "202501").expect("can compute ytd");
        assert_eq!(ytd.value("E30", 1), 0.3);
    }
    #[rstest]
    fn ytd_figures_contain_every_month_up_to_the_closing_month(journal_df_01: DataFrame) {
        let budget = read_budget_from_samples();
        let ytd = YtdFigures::compute(&journal_df_01, &budget, "202507").expect("can compute ytd");
        assert_eq!(ytd.year, "2025");
        assert_eq!(ytd.months, 7);
        assert_eq!(ytd.value("E30", 1), 1000.0);
        assert_eq!(ytd.value("E30", 5), 1200.0);
        assert_eq!(ytd.value("E30", 7), 1100.0);
        assert_eq!(ytd.value("E31", 5), 0.0);
        assert_eq!(ytd.value("E31", 7), 100.0);
    }
}
