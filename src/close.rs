use crate::budget::read_budget_config;
use crate::close::close_xml::do_closing_xml;
use crate::close::close_xml::read_xml;
use crate::derive_month_from_accounts;
use crate::report::{Sheet, build_report};
use crate::xlsx::write;
use crate::ytd::YtdFigures;

use chrono::NaiveDate;
use polars::prelude::*;
use rust_xlsxwriter::{Color, Format, FormatAlign, Table, Workbook, Worksheet, XlsxError};
use std::error::Error;
use std::path::Path;
use std::path::PathBuf;
use std::vec;

pub(crate) mod close_xml;

/// Read the file with the accounts information and create the budget ytd report file
pub fn close(
    budget_config_file: &Path,
    accounts_file: &Path,
    ts: &str,
) -> Result<(), Box<dyn Error>> {
    let month = month_of(accounts_file)?;
    let sheet = report_from_files(budget_config_file, accounts_file)?;
    write(&sheet, &report_path(&month, ts))
}

/// Derives the closing month (`yyyymm`) from the name of the accounts file
fn month_of(accounts_file: &Path) -> Result<String, Box<dyn Error>> {
    let extension = accounts_file
        .extension()
        .and_then(|e| e.to_str())
        .ok_or("No valid file extension found")?;
    if extension != "xls" {
        return Err(format!("File extension {extension} is not supported.").into());
    }
    let file_name = accounts_file.file_name().and_then(|f| f.to_str());
    Ok(derive_month_from_accounts(file_name, extension)?)
}

/// Creates a dataframe with dummy postings to extend the actual postings from the ledger
/// The purpose is to have at least one real or dummy posting per post.
fn as_dataframe(accounts: Vec<String>, month: &str) -> PolarsResult<DataFrame> {
    let length = accounts.len();
    let year: String = month.chars().take(4).collect();
    let dates = vec![format!("{year}-01-01"); length];
    let descriptions = vec!["Dummy post"; length];
    let amounts = vec![0.0; length];
    df!(
        "Date" => dates,
        "Description" => descriptions,
        "Debit" => accounts.clone(),
        "Credit" => accounts,
        "Amount" => amounts,
    )
}

fn write_closing_to_file(
    df: &DataFrame,
    prefix: &str,
    month: &str,
    ts: &str,
) -> Result<(), Box<dyn Error>> {
    let path = &path_with_prefix(prefix, month, ts);
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet().set_name(prefix)?;
    write_dataframe(df, worksheet)?;
    worksheet.set_freeze_panes(1, 1)?;

    let last_row = u32::try_from(df.shape().0)? + 2;
    //    let last_col = u16::try_from(df.shape().1)?;

    // Budget groups and posts
    let col = 0;
    let format = Format::new().set_background_color(Color::RGB(0x00B2_B2B2));
    worksheet.set_range_format(0, col, last_row, col, &format)?;
    let format = format.clone().set_bold();
    worksheet.write_with_format(0, col, "", &format)?;
    worksheet.write_with_format(last_row, col, "Rein-Gew./-Verlust", &format)?;

    // Budget
    let col = 1;
    let format = Format::new()
        .set_background_color(Color::RGB(0x00b4_c7dc))
        .set_num_format("#,##0.00");
    worksheet.set_range_format(0, col, last_row, col, &format)?;
    let format = format.clone().set_bold().set_align(FormatAlign::Right);
    worksheet.set_range_format(0, col, 0, col, &format)?;

    // Months
    let first_col = 2;
    let last_col = 2;
    let format = Format::new()
        .set_background_color(Color::RGB(0x00ff_ffd7))
        .set_num_format("#'##0.00");
    worksheet.set_range_format(0, first_col, last_row, last_col, &format)?;
    let format = format.clone().set_bold().set_align(FormatAlign::Right);
    worksheet.set_range_format(0, first_col, 0, last_col, &format)?;

    // Verbleibend
    let col = 3;
    let format = Format::new()
        .set_background_color(Color::RGB(0x00af_d095))
        .set_num_format("#'##0.00");
    worksheet.set_range_format(0, col, last_row, col, &format)?;
    let format = format.clone().set_bold().set_align(FormatAlign::Right);
    worksheet.set_range_format(0, col, 0, col, &format)?;

    workbook.save(path)?;
    Ok(())
}

/// Constructs a path for an XLSX file from `prefix`, `month` and `ts` (timestamp).
fn path_with_prefix(prefix: &str, month: &str, ts: &str) -> PathBuf {
    PathBuf::from(format!("{prefix}_{month}_{ts}.xlsx"))
}

/// Creates the budget ytd report from the budget configuration and the accounts file
fn report_from_files(
    budget_config_file: &Path,
    accounts_file: &Path,
) -> Result<Sheet, Box<dyn Error>> {
    let month = month_of(accounts_file)?;
    let budget = read_budget_config(budget_config_file)?;
    let journal = read_xml(accounts_file)?;
    let ytd = YtdFigures::compute(&journal, &budget, &month)?;
    Ok(build_report(&budget, &ytd))
}

/// Constructs the path of the report file from `month` (`yyyymm`) and `ts` (timestamp).
fn report_path(month: &str, ts: &str) -> PathBuf {
    let short_month = month.get(2..6).unwrap_or(month);
    PathBuf::from(format!("LoLa_BudgetYTD_{short_month}_{ts}.xlsx"))
}

/// return the last of the month from provided `month`
pub(crate) fn get_last_of_month_nd(month: &str) -> Result<NaiveDate, Box<dyn Error>> {
    let y: i32 = month.chars().take(4).collect::<String>().parse()?;
    let m: u32 = month.chars().skip(4).collect::<String>().parse()?;
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    let lom = NaiveDate::from_ymd_opt(ny, nm, 1)
        .ok_or("should be able to create next_day")
        .map(|nd| nd - chrono::Duration::days(1))?;
    Ok(lom)
}

/// Writes `df` incl. header row as an Excel table at A1 and autofits the columns.
/// Replacement for the subset of `polars_excel_writer` used by this crate.
/// Excel stores numbers as f64, so the i64 cast mirrors what Excel can represent anyway.
#[allow(clippy::cast_precision_loss)]
fn write_dataframe(df: &DataFrame, worksheet: &mut Worksheet) -> Result<(), Box<dyn Error>> {
    for (col_num, column) in df.columns().iter().enumerate() {
        let col = u16::try_from(col_num)?;
        worksheet.write(0, col, column.name().as_str())?;
        for (row_num, value) in column.as_materialized_series().iter().enumerate() {
            let row = u32::try_from(row_num)? + 1;
            match value {
                AnyValue::Null => {}
                AnyValue::Int8(v) => _ = worksheet.write(row, col, v)?,
                AnyValue::Int16(v) => _ = worksheet.write(row, col, v)?,
                AnyValue::Int32(v) => _ = worksheet.write(row, col, v)?,
                AnyValue::Int64(v) => _ = worksheet.write(row, col, v as f64)?,
                AnyValue::Float32(v) => _ = worksheet.write(row, col, v)?,
                AnyValue::Float64(v) => _ = worksheet.write(row, col, v)?,
                AnyValue::String(v) => _ = worksheet.write(row, col, v)?,
                AnyValue::StringOwned(v) => _ = worksheet.write(row, col, v.as_str())?,
                other => {
                    return Err(Box::new(XlsxError::ParameterError(format!(
                        "unsupported dtype {}",
                        other.dtype()
                    ))));
                }
            }
        }
    }
    let (rows, cols) = df.shape();
    worksheet.add_table(
        0,
        0,
        u32::try_from(rows)?,
        u16::try_from(cols)? - 1,
        &Table::new(),
    )?;
    worksheet.set_autofit_max_width(300);
    worksheet.autofit();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Content;
    use pretty_assertions::assert_eq;

    #[test]
    fn report_from_files_covers_every_month_up_to_the_accounts_month() {
        let sheet = report_from_files(
            Path::new("samples/budget.toml"),
            Path::new("samples/konten_202412_20250128132200.xls"),
        )
        .expect("can create the report from the sample files");
        assert_eq!(sheet.name, "2024 Total");
        assert_eq!(
            sheet.content_at(0, 13),
            Some(&Content::Text("1.1.-31.12.24".to_string()))
        );
        assert_eq!(
            sheet.content_at(0, 14),
            Some(&Content::Text("Verbleibend".to_string()))
        );
    }

    #[test]
    fn report_path_contains_short_month_and_timestamp() {
        let actual = report_path("202611", "20261217_201500");
        assert_eq!(
            actual,
            PathBuf::from("LoLa_BudgetYTD_2611_20261217_201500.xlsx")
        );
    }
}
