use crate::budget::{Budget, Post, PostGroup};
use crate::close::get_last_of_month_nd;
use crate::ytd::YtdFigures;
use rust_xlsxwriter::utility::row_col_to_cell;

/// Label of the operating result row
pub const OPERATING_RESULT: &str = "Betriebs-Gew./Verl.";
/// Label of the net result row
pub const NET_RESULT: &str = "Rein-Gew./-Verlust";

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

/// The kind of a column, determines its appearance
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColKind {
    Label,
    Budget,
    Month,
    Remaining,
}

/// The kind of a row, determines its appearance
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowKind {
    Title,
    #[default]
    Empty,
    Header,
    Post,
    /// the last post of a group with footer
    LastPost,
    Total,
    OperatingResult,
    NetResult,
}

/// The report as a plain model of cells, independent of the spreadsheet library
#[derive(Debug, Default)]
pub struct Sheet {
    pub name: String,
    pub cells: Vec<Cell>,
    /// the kind of every column, index = column
    pub col_kinds: Vec<ColKind>,
    /// the kind of every row, index = row
    pub row_kinds: Vec<RowKind>,
}

impl Sheet {
    /// The content of the cell at `row` and `col`, if any
    pub fn content_at(&self, row: u32, col: u16) -> Option<&Content> {
        self.cells
            .iter()
            .find(|c| c.row == row && c.col == col)
            .map(|c| &c.content)
    }

    /// The row with the given label in the first column, if any
    pub fn row_of(&self, label: &str) -> Option<u32> {
        self.cells
            .iter()
            .find(|c| c.col == 0 && c.content == Content::Text(label.to_string()))
            .map(|c| c.row)
    }
}

impl Sheet {
    fn text(&mut self, row: u32, col: u16, value: &str) {
        self.cells.push(Cell {
            row,
            col,
            content: Content::Text(value.to_string()),
        });
    }

    fn number(&mut self, row: u32, col: u16, value: f64) {
        self.cells.push(Cell {
            row,
            col,
            content: Content::Number(value),
        });
    }

    fn set_row_kind(&mut self, row: u32, kind: RowKind) {
        let index = row as usize;
        if self.row_kinds.len() <= index {
            self.row_kinds.resize(index + 1, RowKind::Empty);
        }
        self.row_kinds[index] = kind;
    }

    fn formula(&mut self, row: u32, col: u16, expr: String, result: f64) {
        self.cells.push(Cell {
            row,
            col,
            content: Content::Formula { expr, result },
        });
    }

    /// The numeric value of a cell (the result for formulas), 0 for empty or text cells
    pub fn value_at(&self, row: u32, col: u16) -> f64 {
        self.cells
            .iter()
            .find(|c| c.row == row && c.col == col)
            .map_or(0.0, |c| match c.content {
                Content::Number(value) | Content::Formula { result: value, .. } => value,
                Content::Text(_) => 0.0,
            })
    }
}

/// Builds the budget year-to-date report
pub fn build_report(budget: &Budget, ytd: &YtdFigures) -> Sheet {
    let mut sheet = Sheet {
        name: format!("{} Total", ytd.year),
        col_kinds: col_kinds(ytd),
        ..Sheet::default()
    };
    write_title_row(&mut sheet, ytd);
    let mut row = 2; // below the title row and an empty row
    let (operating, extraordinary): (Vec<&PostGroup>, Vec<&PostGroup>) = budget
        .ordered_groups()
        .into_iter()
        .partition(|g| g.footer.is_some());
    let mut group_totals = Vec::new();
    for group in operating {
        (row, _) = write_group(&mut sheet, row, group, budget, ytd);
        group_totals.push(Term {
            row: row - 1,
            factor: group_factor(group, budget),
        });
        row += 1; // empty row after each group
    }
    let operating_result = Term { row, factor: -1 };
    write_result_row(
        &mut sheet,
        row,
        (OPERATING_RESULT, RowKind::OperatingResult),
        &group_totals,
        ytd,
    );
    row += 2; // result row and an empty row
    let mut net_terms = vec![operating_result];
    for group in extraordinary {
        let posts;
        (row, posts) = write_group(&mut sheet, row, group, budget, ytd);
        net_terms.extend(posts);
        row += 1; // empty row after each group
    }
    write_result_row(
        &mut sheet,
        row,
        (NET_RESULT, RowKind::NetResult),
        &net_terms,
        ytd,
    );
    sheet
}

/// The kinds of the columns: label, budget, one per month and remaining
fn col_kinds(ytd: &YtdFigures) -> Vec<ColKind> {
    let mut kinds = vec![ColKind::Label, ColKind::Budget];
    kinds.extend((1..=ytd.months).map(|_| ColKind::Month));
    kinds.push(ColKind::Remaining);
    kinds
}

/// Writes the rows of a group (header, posts, footer) starting at `row`,
/// returns the next free row and the rows of the posts
fn write_group(
    sheet: &mut Sheet,
    mut row: u32,
    group: &PostGroup,
    budget: &Budget,
    ytd: &YtdFigures,
) -> (u32, Vec<Term>) {
    if let Some(header) = &group.header {
        write_header_row(sheet, row, header, ytd);
        row += 1;
    }
    let first_post_row = row;
    let mut posts = Vec::new();
    for key in &group.posts {
        if let Some(post) = budget.post(key) {
            write_post_row(sheet, row, key, post, budget, ytd);
            posts.push(Term {
                row,
                factor: post.factor,
            });
            row += 1;
        }
    }
    if let Some(footer) = &group.footer {
        write_footer_row(sheet, row, footer, first_post_row, ytd);
        row += 1;
    }
    (row, posts)
}

/// The factor of a group, i.e. the factor of its first post
fn group_factor(group: &PostGroup, budget: &Budget) -> i64 {
    group
        .posts
        .first()
        .and_then(|key| budget.post(key))
        .map_or(1, |p| p.factor)
}

/// A row that is added (revenues, `factor` < 0) or subtracted (costs) in a result row
struct Term {
    row: u32,
    factor: i64,
}

/// Writes a result row combining the `terms`: revenues are added and costs subtracted,
/// the remaining amounts are always added as they are already signed as better/worse than budgeted.
fn write_result_row(
    sheet: &mut Sheet,
    row: u32,
    (label, kind): (&str, RowKind),
    terms: &[Term],
    ytd: &YtdFigures,
) {
    sheet.set_row_kind(row, kind);
    sheet.text(row, 0, label);
    for col in 1..remaining_col(ytd) {
        let mut expr = String::from("=");
        let mut result = 0.0;
        for (i, term) in terms.iter().enumerate() {
            let value = sheet.value_at(term.row, col);
            if term.factor < 0 {
                if i > 0 {
                    expr.push('+');
                }
                result += value;
            } else {
                expr.push('-');
                result -= value;
            }
            expr.push_str(&cell_ref(term.row, col));
        }
        sheet.formula(row, col, expr, result);
    }
    let col = remaining_col(ytd);
    let refs: Vec<String> = terms.iter().map(|t| cell_ref(t.row, col)).collect();
    let result = terms.iter().map(|t| sheet.value_at(t.row, col)).sum();
    sheet.formula(row, col, format!("={}", refs.join("+")), result);
}

/// Writes the header row of a group with the currency above the amount columns
fn write_header_row(sheet: &mut Sheet, row: u32, header: &str, ytd: &YtdFigures) {
    sheet.set_row_kind(row, RowKind::Header);
    sheet.text(row, 0, header);
    for col in month_col(1)..=remaining_col(ytd) {
        sheet.text(row, col, "CHF");
    }
}

/// Writes the footer row of a group summing up the posts from `first_post_row` to the row above
fn write_footer_row(
    sheet: &mut Sheet,
    row: u32,
    footer: &str,
    first_post_row: u32,
    ytd: &YtdFigures,
) {
    sheet.set_row_kind(row - 1, RowKind::LastPost);
    sheet.set_row_kind(row, RowKind::Total);
    sheet.text(row, 0, footer);
    let last_post_row = row - 1;
    for col in 1..=remaining_col(ytd) {
        let expr = format!(
            "=SUM({}:{})",
            cell_ref(first_post_row, col),
            cell_ref(last_post_row, col)
        );
        let result = (first_post_row..=last_post_row)
            .map(|r| sheet.value_at(r, col))
            .sum();
        sheet.formula(row, col, expr, result);
    }
}

/// Writes the row of a single post: name, budget and the ytd amount per month
fn write_post_row(
    sheet: &mut Sheet,
    row: u32,
    key: &str,
    post: &Post,
    budget: &Budget,
    ytd: &YtdFigures,
) {
    sheet.set_row_kind(row, RowKind::Post);
    sheet.text(row, 0, &post.name);
    let amount = budget.amount(key, &ytd.year);
    if amount != 0.0 {
        sheet.number(row, 1, amount);
    }
    for month in 1..=ytd.months {
        sheet.number(row, month_col(month), ytd.value(key, month));
    }
    write_remaining(sheet, row, post.factor, ytd);
}

/// Writes the remaining amount of a post: positive values are better than budgeted,
/// i.e. latest month minus budget for revenues (`factor` < 0) and budget minus latest month for costs.
fn write_remaining(sheet: &mut Sheet, row: u32, factor: i64, ytd: &YtdFigures) {
    let latest_col = month_col(ytd.months);
    let budget_ref = cell_ref(row, 1);
    let latest_ref = cell_ref(row, latest_col);
    let budget = sheet.value_at(row, 1);
    let latest = sheet.value_at(row, latest_col);
    let (expr, result) = if factor < 0 {
        (format!("={latest_ref}-{budget_ref}"), latest - budget)
    } else {
        (format!("={budget_ref}-{latest_ref}"), budget - latest)
    };
    sheet.formula(row, remaining_col(ytd), expr, result);
}

/// Writes the column titles: budget, one column per month and the remaining column
fn write_title_row(sheet: &mut Sheet, ytd: &YtdFigures) {
    sheet.set_row_kind(0, RowKind::Title);
    let year = &ytd.year;
    sheet.text(0, 1, &format!("Budget {year}"));
    for month in 1..=ytd.months {
        let col = month_col(month);
        sheet.text(0, col, &month_title(year, month));
    }
    sheet.text(0, remaining_col(ytd), "Verbleibend");
}

/// The title of a month column, e.g. `1.1.-28.2.25`
fn month_title(year: &str, month: u32) -> String {
    let last_of_month = get_last_of_month_nd(&format!("{year}{month:02}"))
        .map(|d| d.format("%-d.%-m.%y").to_string())
        .unwrap_or_default();
    format!("1.1.-{last_of_month}")
}

/// The A1 style reference of a cell, e.g. `B4`
fn cell_ref(row: u32, col: u16) -> String {
    row_col_to_cell(row, col)
}

/// The column of the given month (1 = January)
fn month_col(month: u32) -> u16 {
    u16::try_from(month + 1).unwrap_or(u16::MAX)
}

/// The column of the remaining amount, right of the last month
fn remaining_col(ytd: &YtdFigures) -> u16 {
    month_col(ytd.months + 1)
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

    fn text(value: &str) -> Content {
        Content::Text(value.to_string())
    }

    #[rstest]
    fn title_row_has_budget_months_and_remaining(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202502");
        let titles: Vec<Option<Content>> =
            (1..=4).map(|c| sheet.content_at(0, c).cloned()).collect();
        assert_eq!(
            titles,
            vec![
                Some(text("Budget 2025")),
                Some(text("1.1.-31.1.25")),
                Some(text("1.1.-28.2.25")),
                Some(text("Verbleibend")),
            ]
        );
    }

    #[rstest]
    fn group_header_row_precedes_the_posts_and_shows_the_currency(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202502");
        let row = sheet.row_of("Ertrag").expect("header row");
        assert_eq!(sheet.row_of("Ertrag Restauration"), Some(row + 1));
        let currency: Vec<Option<Content>> =
            (1..=4).map(|c| sheet.content_at(row, c).cloned()).collect();
        assert_eq!(
            currency,
            vec![
                None,
                Some(text("CHF")),
                Some(text("CHF")),
                Some(text("CHF"))
            ]
        );
    }

    fn assert_formula(actual: Option<&Content>, expected_expr: &str, expected_result: f64) {
        let Some(Content::Formula { expr, result }) = actual else {
            panic!("expected formula {expected_expr}, but was {actual:?}");
        };
        assert_eq!(expr, expected_expr);
        assert!(
            (result - expected_result).abs() < 1e-9,
            "result of {expr}: expected {expected_result}, but was {result}"
        );
    }

    #[rstest]
    fn group_footer_row_sums_budget_and_months_of_the_group(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202505");
        let first = sheet.row_of("Ertrag Restauration").expect("first post") + 1;
        let last = sheet.row_of("Subventionen").expect("last post") + 1;
        let row = sheet.row_of("Total Ertrag").expect("footer row");
        assert_eq!(row, last, "footer row follows the last post");
        assert_formula(
            sheet.content_at(row, 1),
            &format!("=SUM(B{first}:B{last})"),
            1501.08,
        );
        assert_formula(
            sheet.content_at(row, 6),
            &format!("=SUM(G{first}:G{last})"),
            1000.0,
        );
    }

    #[rstest]
    fn group_footer_row_sums_remaining_of_the_group(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202505");
        let first = sheet.row_of("Ertrag Restauration").expect("first post") + 1;
        let last = sheet.row_of("Subventionen").expect("last post") + 1;
        let row = sheet.row_of("Total Ertrag").expect("footer row");
        assert_formula(
            sheet.content_at(row, 7),
            &format!("=SUM(H{first}:H{last})"),
            -501.08,
        );
    }

    #[rstest]
    fn remaining_of_revenue_post_is_latest_month_minus_budget(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202505");
        let row = sheet.row_of("Ertrag Restauration").expect("post row");
        let r = row + 1;
        assert_formula(sheet.content_at(row, 7), &format!("=G{r}-B{r}"), 1169.99);
    }

    #[rstest]
    fn remaining_of_cost_post_is_budget_minus_latest_month(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202505");
        let row = sheet.row_of("Restaurationsaufwand").expect("post row");
        let r = row + 1;
        assert_formula(sheet.content_at(row, 7), &format!("=B{r}-G{r}"), 40.01);
    }

    fn excel_rows_of(sheet: &Sheet, labels: &[&str]) -> Vec<u32> {
        labels
            .iter()
            .map(|l| sheet.row_of(l).expect("row of label") + 1)
            .collect()
    }

    #[rstest]
    fn operating_result_row_combines_the_group_totals(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202505");
        let t = excel_rows_of(
            &sheet,
            &[
                "Total Ertrag",
                "Total direkter Aufwand",
                "Total Personalaufwand",
                "Total übriger Aufwand",
            ],
        );
        let row = sheet
            .row_of("Betriebs-Gew./Verl.")
            .expect("operating result row");
        assert_eq!(row, t[3] + 1, "follows the last group and an empty row");
        assert_formula(
            sheet.content_at(row, 1),
            &format!("=B{}-B{}-B{}-B{}", t[0], t[1], t[2], t[3]),
            -1516.37,
        );
        assert_formula(
            sheet.content_at(row, 6),
            &format!("=G{}-G{}-G{}-G{}", t[0], t[1], t[2], t[3]),
            1000.0,
        );
        assert_formula(
            sheet.content_at(row, 7),
            &format!("=H{}+H{}+H{}+H{}", t[0], t[1], t[2], t[3]),
            2516.37,
        );
    }

    #[rstest]
    fn net_result_row_adds_the_extraordinary_posts(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202505");
        let t = excel_rows_of(
            &sheet,
            &[
                "Betriebs-Gew./Verl.",
                "Ausserord. Ertrag",
                "Ausserord. Aufwand",
            ],
        );
        let row = sheet.row_of("Rein-Gew./-Verlust").expect("net result row");
        assert_eq!(row, t[2] + 1, "follows the last post and an empty row");
        assert_formula(
            sheet.content_at(row, 1),
            &format!("=B{}+B{}-B{}", t[0], t[1], t[2]),
            -1517.37,
        );
        assert_formula(
            sheet.content_at(row, 6),
            &format!("=G{}+G{}-G{}", t[0], t[1], t[2]),
            1000.0,
        );
        assert_formula(
            sheet.content_at(row, 7),
            &format!("=H{}+H{}+H{}", t[0], t[1], t[2]),
            2517.37,
        );
    }

    #[rstest]
    fn title_and_groups_are_followed_by_an_empty_row(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202502");
        assert_eq!(sheet.row_of("Ertrag"), Some(2));
        let footer = sheet.row_of("Total Ertrag").expect("footer row");
        assert_eq!(sheet.row_of("Aufwand"), Some(footer + 2));
        assert!(
            sheet
                .cells
                .iter()
                .all(|c| c.row != 1 && c.row != footer + 1)
        );
    }

    #[rstest]
    fn budget_cell_is_empty_when_there_is_no_budget(journal_df_01: DataFrame) {
        // the sample budget has no amounts for 2023
        let sheet = report_for(&journal_df_01, "202302");
        let row = sheet.row_of("Ertrag Restauration").expect("row of post");
        assert_eq!(sheet.content_at(row, 1), None);
    }

    #[rstest]
    fn columns_have_a_kind(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202502");
        assert_eq!(
            sheet.col_kinds,
            vec![
                ColKind::Label,
                ColKind::Budget,
                ColKind::Month,
                ColKind::Month,
                ColKind::Remaining
            ]
        );
    }

    #[rstest]
    fn rows_have_a_kind(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202502");
        let kind_of = |label: &str| sheet.row_kinds[sheet.row_of(label).expect("row") as usize];
        let footer = sheet.row_of("Total Ertrag").expect("footer row") as usize;
        let net_result = sheet.row_of("Rein-Gew./-Verlust").expect("net result row") as usize;
        assert_eq!(sheet.row_kinds[0], RowKind::Title);
        assert_eq!(sheet.row_kinds[1], RowKind::Empty);
        assert_eq!(kind_of("Ertrag"), RowKind::Header);
        assert_eq!(kind_of("Ertrag Restauration"), RowKind::Post);
        assert_eq!(kind_of("Subventionen"), RowKind::LastPost);
        assert_eq!(kind_of("Total Ertrag"), RowKind::Total);
        assert_eq!(sheet.row_kinds[footer + 1], RowKind::Empty);
        assert_eq!(kind_of("Betriebs-Gew./Verl."), RowKind::OperatingResult);
        assert_eq!(kind_of("Ausserord. Aufwand"), RowKind::Post);
        assert_eq!(kind_of("Rein-Gew./-Verlust"), RowKind::NetResult);
        assert_eq!(sheet.row_kinds.len(), net_result + 1);
    }

    #[rstest]
    fn sheet_is_named_after_the_year(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202502");
        assert_eq!(sheet.name, "2025 Total");
    }

    #[rstest]
    fn post_row_has_name_budget_and_ytd_per_month(journal_df_01: DataFrame) {
        let sheet = report_for(&journal_df_01, "202505");
        let row = sheet.row_of("Ertrag Restauration").expect("row of post");
        assert_eq!(sheet.content_at(row, 1), Some(&Content::Number(30.01)));
        let months: Vec<Option<Content>> =
            (2..=6).map(|c| sheet.content_at(row, c).cloned()).collect();
        let expected: Vec<Option<Content>> = [1000.0, 1000.0, 1000.0, 1000.0, 1200.0]
            .map(|v| Some(Content::Number(v)))
            .to_vec();
        assert_eq!(months, expected);
    }
}
