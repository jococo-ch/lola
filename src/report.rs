use crate::budget::Budget;
use crate::ytd::YtdFigures;

/// The content of a single cell
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Text(String),
    Number(f64),
    /// a formula with its pre-calculated result
    Formula {
        expr: String,
        result: f64,
    },
}

/// A cell of the report, row and column are zero-based
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub row: u32,
    pub col: u16,
    pub content: Content,
}

/// The report as a plain model of cells, independent of the spreadsheet library
#[derive(Debug, Default)]
pub struct Sheet {
    pub name: String,
    pub cells: Vec<Cell>,
}

impl Sheet {
    /// The content of the cell at `row` and `col`, if any
    pub fn content_at(&self, row: u32, col: u16) -> Option<&Content> {
        self.cells
            .iter()
            .find(|c| c.row == row && c.col == col)
            .map(|c| &c.content)
    }
}

/// Builds the budget year-to-date report
pub fn build_report(_budget: &Budget, _ytd: &YtdFigures) -> Sheet {
    Sheet::default()
}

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
