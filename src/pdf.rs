//! Exports the written report to PDF using LibreOffice in headless mode.

use std::path::Path;
use std::process::Command;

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
