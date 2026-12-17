use crate::report::{ColKind, Content, RowKind, Sheet};
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Formula, Workbook, Worksheet};
use std::error::Error;
use std::path::Path;

/// Width of the label column, fits the longest post name
const LABEL_WIDTH: f64 = 30.0;
/// Width of the budget, month and remaining columns
const AMOUNT_WIDTH: f64 = 14.0;

/// Page margins of 1 cm, in inches as expected by Excel
const MARGIN_INCHES: f64 = 1.0 / 2.54;
/// Top margin of 1.7 cm, leaving room for the header printed within the header margin of 1 cm
const TOP_MARGIN_INCHES: f64 = 1.7 / 2.54;

/// Paper size index of A4
const PAPER_A4: u8 = 9;

/// Writes `sheet` as Excel file to `path`
pub fn write(sheet: &Sheet, path: &Path) -> Result<(), Box<dyn Error>> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet().set_name(&sheet.name)?;
    set_up_page(worksheet, sheet)?;
    format_used_range(worksheet, sheet)?;
    write_cells(worksheet, sheet)?;
    workbook.save(path)?;
    Ok(())
}

/// Freezes title row and label column, sets the column widths and the print settings
fn set_up_page(worksheet: &mut Worksheet, sheet: &Sheet) -> Result<(), Box<dyn Error>> {
    worksheet.set_freeze_panes(1, 1)?;
    for (col, col_kind) in sheet.col_kinds.iter().enumerate() {
        let width = if *col_kind == ColKind::Label {
            LABEL_WIDTH
        } else {
            AMOUNT_WIDTH
        };
        worksheet.set_column_width(u16::try_from(col)?, width)?;
    }
    worksheet
        .set_landscape()
        .set_paper_size(PAPER_A4)
        .set_print_fit_to_pages(1, 1)
        .set_margins(
            MARGIN_INCHES,
            MARGIN_INCHES,
            TOP_MARGIN_INCHES,
            MARGIN_INCHES,
            MARGIN_INCHES,
            MARGIN_INCHES,
        )
        .set_header("&C&A");
    if let (Some(last_row), Some(last_col)) = (
        sheet.row_kinds.len().checked_sub(1),
        sheet.col_kinds.len().checked_sub(1),
    ) {
        worksheet.set_print_area(0, 0, u32::try_from(last_row)?, u16::try_from(last_col)?)?;
    }
    Ok(())
}

/// Formats the whole used range, including the empty cells
fn format_used_range(worksheet: &mut Worksheet, sheet: &Sheet) -> Result<(), Box<dyn Error>> {
    for (row, row_kind) in sheet.row_kinds.iter().enumerate() {
        for (col, col_kind) in sheet.col_kinds.iter().enumerate() {
            let format = cell_format(*row_kind, *col_kind);
            worksheet.write_blank(u32::try_from(row)?, u16::try_from(col)?, &format)?;
        }
    }
    Ok(())
}

/// Writes the content of the cells with their format
fn write_cells(worksheet: &mut Worksheet, sheet: &Sheet) -> Result<(), Box<dyn Error>> {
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
    use std::sync::atomic::{AtomicU32, Ordering};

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
        let parts = written_parts(&sheet, &["xl/styles.xml", "xl/worksheets/sheet1.xml"]);
        let (styles, worksheet) = (&parts[0], &parts[1]);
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

    /// A small sheet with two rows and the columns label, budget, one month and remaining
    fn small_sheet() -> Sheet {
        Sheet {
            name: "2025 Total".to_string(),
            cells: vec![cell(1, 0, Content::Text("Ertrag Restauration".to_string()))],
            col_kinds: vec![
                ColKind::Label,
                ColKind::Budget,
                ColKind::Month,
                ColKind::Remaining,
            ],
            row_kinds: vec![RowKind::Title, RowKind::Post],
        }
    }

    /// Writes `sheet` to a temporary file and returns the given parts of the xlsx file
    fn written_parts(sheet: &Sheet, parts: &[&str]) -> Vec<String> {
        // unique per call, as tests run in parallel
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("lola_xlsx_{}_{n}.xlsx", std::process::id()));
        write(sheet, &path).expect("can write the sheet");
        let xml = parts.iter().map(|p| xml_part(&path, p)).collect();
        std::fs::remove_file(&path).expect("can remove the written file");
        xml
    }

    #[test]
    fn freezes_title_row_and_label_column_and_sets_column_widths() {
        let parts = written_parts(&small_sheet(), &["xl/worksheets/sheet1.xml"]);
        let worksheet = &parts[0];
        assert!(
            worksheet.contains(r#"<pane xSplit="1" ySplit="1" topLeftCell="B2""#),
            "frozen panes: {worksheet}"
        );
        assert!(
            worksheet.contains(r#"<col min="1" max="1" width="30.7109375" customWidth="1"/>"#),
            "label column width: {worksheet}"
        );
        assert!(
            worksheet.contains(r#"<col min="2" max="4" width="14.7109375" customWidth="1"/>"#),
            "amount column widths: {worksheet}"
        );
    }

    #[test]
    fn prints_the_used_range_on_one_landscape_page_with_the_sheet_name_as_header() {
        let parts = written_parts(
            &small_sheet(),
            &["xl/worksheets/sheet1.xml", "xl/workbook.xml"],
        );
        let (worksheet, workbook) = (&parts[0], &parts[1]);
        assert!(
            worksheet.contains(r#"<pageSetUpPr fitToPage="1"/>"#),
            "fit to page: {worksheet}"
        );
        assert!(worksheet.contains(r#"paperSize="9""#), "A4: {worksheet}");
        assert!(
            worksheet.contains(r#"orientation="landscape""#),
            "landscape: {worksheet}"
        );
        assert!(
            worksheet.contains("<oddHeader>&amp;C&amp;A</oddHeader>"),
            "header with sheet name: {worksheet}"
        );
        assert!(
            workbook.contains("'2025 Total'!$A$1:$D$2</definedName>"),
            "print area: {workbook}"
        );
    }

    #[test]
    fn page_margins_are_one_centimeter_except_top_leaving_room_for_the_header() {
        let parts = written_parts(&small_sheet(), &["xl/worksheets/sheet1.xml"]);
        let worksheet = &parts[0];
        let cm = (1.0_f64 / 2.54).to_string();
        let top = (1.7_f64 / 2.54).to_string();
        let expected = format!(
            r#"<pageMargins left="{cm}" right="{cm}" top="{top}" bottom="{cm}" header="{cm}" footer="{cm}"/>"#
        );
        assert!(worksheet.contains(&expected), "margins: {worksheet}");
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
