use polars::df;
use polars::frame::DataFrame;
use rstest::fixture;

/// A journal with postings in January, May and July 2025
#[fixture]
pub fn journal_df_01() -> DataFrame {
    df!(
        "Date" => &["2025-01-01", "2025-05-16", "2025-07-20"],
        "Debit" => &["10100", "36000", "30100"],
        "Credit" => &["30100", "30700", "31000"],
        "Amount" => &[1000.0, 200.0, 100.0],
    )
    .expect("valid journal dataframe 01")
}
