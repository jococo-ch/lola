//! Exports the written report to PDF using LibreOffice in headless mode.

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
