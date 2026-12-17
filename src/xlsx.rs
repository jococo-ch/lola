use crate::report::Sheet;
use std::error::Error;
use std::path::Path;

/// Writes `sheet` as Excel file to `path`
pub fn write(_sheet: &Sheet, _path: &Path) -> Result<(), Box<dyn Error>> {
    Ok(())
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::report::{Cell, Content};
    use calamine::{Data, Reader, Xlsx, open_workbook};

    fn cell(row: u32, col: u16, content: Content) -> Cell {
        Cell { row, col, content }
    }

    #[test]
    fn writes_texts_numbers_and_formulas_with_results() {
        let sheet = Sheet {
            name: "2025 Total".to_string(),
            cells: vec![
                cell(0, 0, Content::Text("Label".to_string())),
                cell(1, 1, Content::Number(1.5)),
                cell(
                    2,
                    1,
                    Content::Formula {
                        expr: "=B2*2".to_string(),
                        result: 3.0,
                    },
                ),
            ],
        };
        let path = std::env::temp_dir().join(format!("lola_xlsx_{}.xlsx", std::process::id()));

        write(&sheet, &path).expect("can write the sheet");

        let mut workbook: Xlsx<_> = open_workbook(&path).expect("can open the written file");
        let values = workbook
            .worksheet_range("2025 Total")
            .expect("sheet exists");
        let formulas = workbook
            .worksheet_formula("2025 Total")
            .expect("sheet exists");
        std::fs::remove_file(&path).expect("can remove the written file");
        assert_eq!(
            values.get_value((0, 0)),
            Some(&Data::String("Label".to_string()))
        );
        assert_eq!(values.get_value((1, 1)), Some(&Data::Float(1.5)));
        assert_eq!(values.get_value((2, 1)), Some(&Data::Float(3.0)));
        assert_eq!(formulas.get_value((2, 1)), Some(&"B2*2".to_string()));
    }
}
