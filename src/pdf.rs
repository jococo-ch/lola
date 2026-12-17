//! Exports the written report to PDF using `LibreOffice` in headless mode.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

/// `LibreOffice`, expected in the `PATH`
const SOFFICE: &str = "soffice";

/// Converts `xlsx` to PDF with `LibreOffice`, returns the path of the PDF.
pub fn export_pdf(xlsx: &Path) -> Result<PathBuf, Box<dyn Error>> {
    export_pdf_with(SOFFICE, xlsx)
}

/// Converts `xlsx` to PDF with `program`, returns the path of the PDF.
fn export_pdf_with(program: &str, xlsx: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let profile_dir =
        std::env::temp_dir().join(format!("lola_soffice_profile_{}", std::process::id()));
    let output = pdf_command(program, xlsx, &profile_dir).output();
    // the profile is only needed for this conversion
    _ = std::fs::remove_dir_all(&profile_dir);
    let output = output.map_err(|e| format!("{program} konnte nicht gestartet werden: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{program} ist fehlgeschlagen ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    let pdf = xlsx.with_extension("pdf");
    if pdf.exists() {
        Ok(pdf)
    } else {
        Err(format!("{program} hat kein PDF {} erzeugt", pdf.display()).into())
    }
}

/// The command converting `xlsx` to PDF with `program` (`LibreOffice`), using the separate user
/// profile `profile_dir`, so the conversion also works while `LibreOffice` is running.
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
