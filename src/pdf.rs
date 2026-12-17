//! Exports the written report to PDF using LibreOffice in headless mode.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Converts `xlsx` to PDF with `program`, returns the path of the PDF.
fn export_pdf_with(_program: &str, _xlsx: &Path) -> Result<PathBuf, Box<dyn Error>> {
    Ok(PathBuf::new())
}

/// The command converting `xlsx` to PDF with `program` (LibreOffice), using the separate user
/// profile `profile_dir`, so the conversion also works while LibreOffice is running.
fn pdf_command(program: &str, xlsx: &Path, profile_dir: &Path) -> Command {
    let out_dir = match xlsx.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let mut command = Command::new(program);
    command
        .arg(format!(
            "-env:UserInstallation=file://{}",
            profile_dir.display()
        ))
        .args(["--headless", "--convert-to", "pdf", "--outdir"])
        .arg(out_dir)
        .arg(xlsx);
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn export_fails_when_the_program_is_missing() {
        let error = export_pdf_with("lola-missing-soffice", Path::new("report.xlsx"))
            .expect_err("export should fail");
        assert!(
            error
                .to_string()
                .starts_with("lola-missing-soffice konnte nicht gestartet werden"),
            "{error}"
        );
    }

    #[test]
    fn export_fails_when_no_pdf_is_created() {
        let error = export_pdf_with("true", Path::new("lola_report_without_pdf.xlsx"))
            .expect_err("export should fail");
        assert_eq!(
            error.to_string(),
            "true hat kein PDF lola_report_without_pdf.pdf erzeugt"
        );
    }

    #[test]
    fn command_converts_the_report_into_its_directory_with_a_separate_profile() {
        let command = pdf_command(
            "soffice",
            Path::new("out/LoLa_BudgetYTD_2611_20261217_230217.xlsx"),
            Path::new("/tmp/lola_profile"),
        );
        assert_eq!(command.get_program(), OsStr::new("soffice"));
        let args: Vec<&OsStr> = command.get_args().collect();
        assert_eq!(
            args,
            [
                "-env:UserInstallation=file:///tmp/lola_profile",
                "--headless",
                "--convert-to",
                "pdf",
                "--outdir",
                "out",
                "out/LoLa_BudgetYTD_2611_20261217_230217.xlsx",
            ]
            .map(OsStr::new)
        );
    }
}
