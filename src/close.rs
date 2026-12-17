use crate::budget::read_budget_config;
use crate::close::close_xml::read_xml;
use crate::derive_month_from_accounts;
use crate::pdf::export_pdf;
use crate::report::{Sheet, build_report};
use crate::report_log::{pdf_failed_message, pdf_written_message, result_message, written_message};
use crate::xlsx::write;
use crate::ytd::YtdFigures;

use chrono::NaiveDate;
use std::error::Error;
use std::ffi::OsStr;
use std::path::Path;
use std::path::PathBuf;

pub(crate) mod close_xml;

/// Read the file with the accounts information and create the budget ytd report file
pub fn close(
    budget_config_file: &Path,
    accounts_file: &Path,
    ts: &str,
) -> Result<(), Box<dyn Error>> {
    let month = month_of(accounts_file)?;
    let sheet = report_from_files(budget_config_file, accounts_file)?;
    let path = report_path(&month, ts);
    write(&sheet, &path)?;
    println!("{}", written_message(&path, &sheet));
    println!("{}", result_message(&sheet));
    match export_pdf(&path) {
        Ok(pdf) => println!("{}", pdf_written_message(&pdf)),
        Err(e) => eprintln!("{}", pdf_failed_message(&e.to_string())),
    }
    Ok(())
}

/// Derives the closing month (`yyyymm`) from the name of the accounts file
fn month_of(accounts_file: &Path) -> Result<String, Box<dyn Error>> {
    let extension = accounts_file
        .extension()
        .and_then(OsStr::to_str)
        .ok_or("No valid file extension found")?;
    if extension != "xls" {
        return Err(format!("File extension {extension} is not supported.").into());
    }
    let file_name = accounts_file.file_name().and_then(OsStr::to_str);
    Ok(derive_month_from_accounts(file_name, extension)?)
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
