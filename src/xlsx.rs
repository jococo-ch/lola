use crate::report::{ColKind, Content, RowKind, Sheet};
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Formula, Workbook};
use std::error::Error;
use std::path::Path;

/// Writes `sheet` as Excel file to `path`
pub fn write(sheet: &Sheet, path: &Path) -> Result<(), Box<dyn Error>> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet().set_name(&sheet.name)?;
    // format the whole used range, including the empty cells
    for (row, row_kind) in sheet.row_kinds.iter().enumerate() {
        for (col, col_kind) in sheet.col_kinds.iter().enumerate() {
            let format = cell_format(*row_kind, *col_kind);
            worksheet.write_blank(u32::try_from(row)?, u16::try_from(col)?, &format)?;
        }
    }
    for cell in &sheet.cells {
        let format = cell_format(row_kind_of(sheet, cell.row), col_kind_of(sheet, cell.col));
        let (row, col) = (cell.row, cell.col);
        match &cell.content {
            Content::Text(value) => {
                _ = worksheet.write_string_with_format(row, col, value, &format)?;
            }
            Content::Number(value) => {
                _ = worksheet.write_number_with_format(row, col, *value, &format)?;
            }
            Content::Formula { expr, result } => {
                let formula = Formula::new(expr).set_result(result.to_string());
                worksheet.write_formula_with_format(row, col, formula, &format)?;
            }
        }
    }
    workbook.save(path)?;
    Ok(())
}

fn row_kind_of(sheet: &Sheet, row: u32) -> RowKind {
    sheet
        .row_kinds
        .get(row as usize)
        .copied()
        .unwrap_or_default()
}

fn col_kind_of(sheet: &Sheet, col: u16) -> ColKind {
    sheet
        .col_kinds
        .get(usize::from(col))
        .copied()
        .unwrap_or(ColKind::Label)
}

/// The format of a cell depending on the kind of its row and column
fn cell_format(row: RowKind, col: ColKind) -> Format {
    let format = Format::new()
        .set_font_name("Calibri")
        .set_font_size(10)
        .set_background_color(column_color(col));
    let format = match col {
        ColKind::Label => format,
        _ => format.set_num_format("#,##0.00"),
    };
    match (row, col) {
        (RowKind::LastPost, _) => format.set_border_bottom(FormatBorder::Hair),
        (RowKind::Total, _)
        | (RowKind::OperatingResult, ColKind::Budget | ColKind::Month | ColKind::Remaining) => {
            format.set_bold().set_italic()
        }
        (RowKind::OperatingResult | RowKind::NetResult | RowKind::Header, ColKind::Label) => {
            format.set_bold()
        }
        (RowKind::Title, ColKind::Label) => format,
        (RowKind::Title, _) => format.set_bold().set_align(FormatAlign::Right),
        (RowKind::Header, _) => format.set_bold().set_align(FormatAlign::Center),
        (RowKind::NetResult, _) => format.set_bold(),
        _ => format,
    }
}

/// The background color of a column
fn column_color(col: ColKind) -> Color {
    match col {
        ColKind::Label => Color::RGB(0x00B2_B2B2),
        ColKind::Budget => Color::RGB(0x00B4_C7DC),
        ColKind::Month => Color::RGB(0x00FF_FFD7),
        ColKind::Remaining => Color::RGB(0x00AF_D095),
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::report::{Cell, ColKind, Content, RowKind, Sheet};
    use calamine::{Data, Reader, Xlsx, open_workbook};
    use rstest::rstest;
    use rust_xlsxwriter::{Color, Format};
    use std::io::Read;

    fn cell(row: u32, col: u16, content: Content) -> Cell {
        Cell { row, col, content }
    }

    fn base(color: u32) -> Format {
        Format::new()
            .set_font_name("Calibri")
            .set_font_size(10)
            .set_background_color(Color::RGB(color))
    }

    fn amount(color: u32) -> Format {
        base(color).set_num_format("#,##0.00")
    }

    #[rstest]
    #[case::label(ColKind::Label, base(0x00B2_B2B2))]
    #[case::budget(ColKind::Budget, amount(0x00B4_C7DC))]
    #[case::month(ColKind::Month, amount(0x00FF_FFD7))]
    #[case::remaining(ColKind::Remaining, amount(0x00AF_D095))]
    fn post_cells_have_the_color_of_the_column(#[case] col: ColKind, #[case] expected: Format) {
        assert_eq!(cell_format(RowKind::Post, col), expected);
    }

    #[rstest]
    #[case::last_post_label(RowKind::LastPost, ColKind::Label, base(0x00B2_B2B2).set_border_bottom(FormatBorder::Hair))]
    #[case::last_post(RowKind::LastPost, ColKind::Month, amount(0x00FF_FFD7).set_border_bottom(FormatBorder::Hair))]
    #[case::total_label(RowKind::Total, ColKind::Label, base(0x00B2_B2B2).set_bold().set_italic())]
    #[case::total(RowKind::Total, ColKind::Month, amount(0x00FF_FFD7).set_bold().set_italic())]
    #[case::operating_result_label(RowKind::OperatingResult, ColKind::Label, base(0x00B2_B2B2).set_bold())]
    #[case::operating_result(RowKind::OperatingResult, ColKind::Remaining, amount(0x00AF_D095).set_bold().set_italic())]
    #[case::net_result_label(RowKind::NetResult, ColKind::Label, base(0x00B2_B2B2).set_bold())]
    #[case::net_result(RowKind::NetResult, ColKind::Month, amount(0x00FF_FFD7).set_bold())]
    fn rows_are_emphasized_by_their_kind(
        #[case] row: RowKind,
        #[case] col: ColKind,
        #[case] expected: Format,
    ) {
        assert_eq!(cell_format(row, col), expected);
    }

    #[rstest]
    #[case::title_label(RowKind::Title, ColKind::Label, base(0x00B2_B2B2))]
    #[case::title(RowKind::Title, ColKind::Budget, amount(0x00B4_C7DC).set_bold().set_align(FormatAlign::Right))]
    #[case::header_label(RowKind::Header, ColKind::Label, base(0x00B2_B2B2).set_bold())]
    #[case::header(RowKind::Header, ColKind::Month, amount(0x00FF_FFD7).set_bold().set_align(FormatAlign::Center))]
    fn titles_and_headers_are_bold_and_aligned(
        #[case] row: RowKind,
        #[case] col: ColKind,
        #[case] expected: Format,
    ) {
        assert_eq!(cell_format(row, col), expected);
    }

    /// Reads a part (e.g. `xl/styles.xml`) of the xlsx file at `path`
    fn xml_part(path: &Path, part: &str) -> String {
        let file = std::fs::File::open(path).expect("can open the xlsx file");
        let mut archive = zip::ZipArchive::new(file).expect("xlsx is a zip archive");
        let mut entry = archive.by_name(part).expect("part exists");
        let mut xml = String::new();
        entry.read_to_string(&mut xml).expect("part is text");
        xml
    }

    #[test]
    fn formats_every_cell_of_the_used_range_by_row_and_column_kind() {
        let sheet = Sheet {
            name: "2025 Total".to_string(),
            cells: vec![cell(0, 0, Content::Text("Total".to_string()))],
            col_kinds: vec![ColKind::Label, ColKind::Month],
            row_kinds: vec![RowKind::Total, RowKind::Empty],
        };
        let path = std::env::temp_dir().join(format!("lola_xlsx_fmt_{}.xlsx", std::process::id()));

        write(&sheet, &path).expect("can write the sheet");

        let styles = xml_part(&path, "xl/styles.xml");
        let worksheet = xml_part(&path, "xl/worksheets/sheet1.xml");
        std::fs::remove_file(&path).expect("can remove the written file");
        assert!(
            styles.contains("FFFFFFD7"),
            "color of the month column is used"
        );
        assert!(styles.contains("<i/>"), "total row is italic");
        assert!(
            worksheet.contains(r#"<c r="B2" s="#),
            "empty cell of the used range is formatted: {worksheet}"
        );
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
            ..Sheet::default()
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
