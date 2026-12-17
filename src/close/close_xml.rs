use chrono::NaiveDate;
use polars::prelude::*;
use quick_xml::escape::unescape;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};
use quick_xml::reader::Reader;
use std::collections::HashMap;
use std::error::Error;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

/// reads the Excel XML format, extracting columns from sheet Journal:
/// Date, Description, Debit, Credit, Amount.
pub(crate) fn read_xml(input_path: &Path) -> Result<DataFrame, Box<dyn Error>> {
    let mut reader = Reader::from_reader(BufReader::new(File::open(input_path)?));
    reader.config_mut().trim_text(true);
    let mut parser = JournalParser::new()?;
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(ref e) => parser.on_start(e)?,
            Event::End(ref e) => parser.on_end(e)?,
            Event::Text(e) => parser.on_text(&e),
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(parser.journal)
}

/// The state while parsing the Excel XML file, collecting the postings of the sheet Journal
struct JournalParser {
    in_sheet: bool,
    in_cell: bool,
    cell_value: String,
    index: Option<u32>,
    row: HashMap<u32, String>,
    journal: DataFrame,
}

impl JournalParser {
    fn new() -> Result<Self, Box<dyn Error>> {
        Ok(JournalParser {
            in_sheet: false,
            in_cell: false,
            cell_value: String::new(),
            index: None,
            row: HashMap::new(),
            journal: new_empty_frame()?,
        })
    }

    fn on_start(&mut self, e: &BytesStart) -> Result<(), Box<dyn Error>> {
        match e.name().as_ref() {
            "Worksheet" => {
                if attribute(e, "ss:Name")?.as_deref() == Some(Sheet::Journal.name()) {
                    self.in_sheet = true;
                }
            }
            "Cell" => {
                if let Some(index) = attribute(e, "ss:Index")? {
                    self.index = Some(index.parse::<u32>()?);
                    self.in_cell = self.in_sheet;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn on_end(&mut self, e: &BytesEnd) -> Result<(), Box<dyn Error>> {
        match e.name().as_ref() {
            "Worksheet" => {
                self.cell_value.clear();
                self.in_sheet = false;
                self.in_cell = false;
                self.row.clear();
            }
            "Cell" if self.in_cell => {
                if let Some(i) = self.index {
                    self.row.insert(i, self.cell_value.clone());
                }
                self.in_cell = false;
            }
            "Row" if self.in_sheet => self.end_row()?,
            _ => {}
        }
        Ok(())
    }

    fn on_text(&mut self, e: &BytesText) {
        if self.in_sheet && self.in_cell {
            self.cell_value = e.as_ref().into();
        }
    }

    /// Adds the collected row to the journal if it is a posting, i.e. has a valid date
    fn end_row(&mut self) -> Result<(), Box<dyn Error>> {
        let mut take = |column: JournalColumn, default: &str| {
            self.row
                .remove(&(column as u32))
                .unwrap_or_else(|| default.to_string())
        };
        let date = take(JournalColumn::Date, "1/1/2100");
        let description = take(JournalColumn::Description, "description missing");
        let debit = take(JournalColumn::Debit, "debit missing");
        let credit = take(JournalColumn::Credit, "credit missing");
        let amount = take(JournalColumn::Amount, "0.0");
        self.row.clear();
        if is_iso_date(date.get(..10).unwrap_or(&date)) {
            let posting = new_row(&date, description, &debit, &credit, &amount)?;
            self.journal = self.journal.vstack(&posting)?;
        }
        Ok(())
    }
}

/// The unescaped value of the attribute `key` of element `e`, if present
fn attribute(e: &BytesStart, key: &str) -> Result<Option<String>, Box<dyn Error>> {
    for attr in e.attributes().flatten() {
        if attr.key.as_ref() == key {
            return Ok(Some(unescape(attr.value.as_ref())?.into_owned()));
        }
    }
    Ok(None)
}

/// Whether `value` is a date in the format `yyyy-mm-dd`
fn is_iso_date(value: &str) -> bool {
    value.len() == 10
        && value.char_indices().all(|(i, c)| match i {
            4 | 7 => c == '-',
            _ => c.is_ascii_digit(),
        })
}

/// calculates the first day to be ignored, e.g.
/// returns 2025-08-01 for month 202507
fn cut_off_date(last_valid_month: &str) -> String {
    let year: i32 = last_valid_month[0..4].parse().unwrap();
    let month: u32 = last_valid_month[4..6].parse().unwrap();
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1).map_or("2000-01-01".to_string(), |d| {
        d.format("%Y-%m-%d").to_string()
    })
}

fn new_row(
    date: &str,
    description: String,
    debit: &str,
    credit: &str,
    amount: &str,
) -> Result<DataFrame, Box<dyn Error>> {
    let date_trunc = &date[..10.min(date.len())];
    let amount_numeric: f64 = amount.parse().unwrap_or(0.0);
    new_row_with_vecs(
        vec![date_trunc.to_string()],
        vec![description],
        vec![debit.into()],
        vec![credit.into()],
        vec![amount_numeric],
    )
}

fn new_empty_frame() -> Result<DataFrame, Box<dyn Error>> {
    new_row_with_vecs(
        Vec::<String>::new(),
        Vec::<String>::new(),
        Vec::<String>::new(),
        Vec::<String>::new(),
        Vec::<f64>::new(),
    )
}

fn new_row_with_vecs(
    date: Vec<String>,
    description: Vec<String>,
    debit: Vec<String>,
    credit: Vec<String>,
    amount: Vec<f64>,
) -> Result<DataFrame, Box<dyn Error>> {
    let df = DataFrame::new(
        date.len(),
        vec![
            Column::new(
                JournalColumn::Date.name().into(),
                Series::new(JournalColumn::Date.name().into(), date),
            ),
            Column::new(
                JournalColumn::Description.name().into(),
                Series::new(JournalColumn::Description.name().into(), description),
            ),
            Column::new(
                JournalColumn::Debit.name().into(),
                Series::new(JournalColumn::Debit.name().into(), debit),
            ),
            Column::new(
                JournalColumn::Credit.name().into(),
                Series::new(JournalColumn::Credit.name().into(), credit),
            ),
            Column::new(
                JournalColumn::Amount.name().into(),
                Series::new(JournalColumn::Amount.name().into(), amount),
            ),
        ],
    )?;
    Ok(df)
}

/// Transforms the journal into balances for the relevant accounts up to and including the month specified.
pub(crate) fn get_balances_from(
    journal: &DataFrame,
    month: &str,
) -> Result<DataFrame, Box<dyn Error>> {
    let debits = journal
        .clone()
        .lazy()
        .select([col("Debit").alias("Account"), col("Amount"), col("Date")])
        .collect()?;
    let credits = journal
        .clone()
        .lazy()
        .select([col("Credit").alias("Account"), -col("Amount"), col("Date")])
        .collect()?;
    let debits_and_credits = debits.vstack(&credits)?;

    let cut_off_date = cut_off_date(month);
    let balances = debits_and_credits
        .clone()
        .lazy()
        .filter(
            col("Account")
                .str()
                .contains(lit(r"^[3456789]\d{3,4}$"), false)
                .and(col("Date").lt(lit(cut_off_date.clone()))),
        )
        .group_by(["Account"])
        .agg(&[col("Amount").sum().alias("Balance")])
        .collect()?;
    Ok(balances)
}

/// The worksheets in the workbook
#[derive(Debug, Clone, Copy)]
enum Sheet {
    _Accounts = 0,
    _Totals = 1,
    Journal = 2,
    _FileInfo = 3,
}

impl Sheet {
    fn name(self) -> &'static str {
        match self {
            Sheet::_Accounts => "Accounts",
            Sheet::_Totals => "Totals",
            Sheet::Journal => "Journal",
            Sheet::_FileInfo => "FileInfo",
        }
    }
}

/// The columns in the worksheet Journal, index is one-based
#[derive(Debug, Clone, Copy)]
enum JournalColumn {
    Date = 8,
    Description = 20,
    Debit = 22,
    Credit = 24,
    Amount = 29,
}

impl JournalColumn {
    fn name(self) -> &'static str {
        match self {
            JournalColumn::Date => "Date",
            JournalColumn::Description => "Description",
            JournalColumn::Debit => "Debit",
            JournalColumn::Credit => "Credit",
            JournalColumn::Amount => "Amount",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn cell(index: u32, value: &str) -> String {
        format!(r#"<Cell ss:Index="{index}"><Data ss:Type="String">{value}</Data></Cell>"#)
    }

    fn row(cells: &[(u32, &str)]) -> String {
        let cells: String = cells.iter().map(|(i, v)| cell(*i, v)).collect();
        format!("<Row>{cells}</Row>")
    }

    #[test]
    fn read_xml_extracts_the_postings_of_the_journal_sheet() {
        let posting = [
            (8, "2026-01-05T00:00:00.000"),
            (20, "Kaffee und Kuchen"),
            (22, "10000"),
            (24, "30100"),
            (29, "12.5"),
        ];
        let xml = format!(
            r#"<?xml version="1.0"?>
<Workbook xmlns:ss="urn:schemas-microsoft-com:office:spreadsheet">
<Worksheet ss:Name="Accounts"><Table>{}</Table></Worksheet>
<Worksheet ss:Name="Journal"><Table>{}{}{}</Table></Worksheet>
</Workbook>"#,
            row(&posting),
            row(&[(8, "Datum"), (20, "Beschreibung")]),
            row(&posting),
            row(&[(8, "2026-02-01")]),
        );
        let path = std::env::temp_dir().join(format!("lola_journal_{}.xls", std::process::id()));
        std::fs::write(&path, xml).expect("can write the journal");

        let actual = read_xml(&path).expect("can read the journal");

        std::fs::remove_file(&path).expect("can remove the journal");
        let expected = df!(
            "Date" => ["2026-01-05", "2026-02-01"],
            "Description" => ["Kaffee und Kuchen", "description missing"],
            "Debit" => ["10000", "debit missing"],
            "Credit" => ["30100", "credit missing"],
            "Amount" => [12.5, 0.0],
        )
        .expect("valid expected journal");
        assert!(actual.equals_missing(&expected), "{actual}");
    }

    #[rstest]
    #[case("202411", "2024-12-01")]
    #[case("202412", "2025-01-01")]
    #[case("202507", "2025-08-01")]
    fn test_cut_off_date(#[case] month: &str, #[case] expected: &str) {
        let actual = cut_off_date(month);
        assert_eq!(actual, expected);
    }
}
