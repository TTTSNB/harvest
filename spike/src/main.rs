use calamine::{expand_shared_formula, open_workbook_from_rs, DataRef, Reader, Xlsx, XlsxFormulaMetadata as F};
use std::{collections::HashMap, io::{Cursor, Write}};

fn book(d1904: bool) -> Vec<u8> {
    let n = |r: &str, v: &str| format!("<c r=\"{r}\"><v>{v}</v></c>");
    let f = |r: &str, f: &str, v: &str| format!("<c r=\"{r}\">{f}<v>{v}</v></c>");
    let rows = [
        format!("{}{}{}{}{}", n("A1", "1.5"), n("B1", "2"), n("C1", "3"), f("D1", "<f t=\"shared\" ref=\"D1:D3\" si=\"0\">B1*C1</f>", "6"), "<c r=\"E1\" s=\"1\"><v>44000</v></c>"),
        format!("{}{}{}{}", n("A2", "4"), n("B2", "5"), n("C2", "6"), f("D2", "<f t=\"shared\" si=\"0\"/>", "30")),
        format!("{}{}{}{}", n("A3", "7"), n("B3", "8"), n("C3", "9"), f("D3", "<f t=\"shared\" si=\"0\"/>", "72")),
        format!("{}{}{}", f("A4", "<f t=\"shared\" ref=\"A4:C4\" si=\"1\">SUM(A1:A3)</f>", "12.5"), f("B4", "<f t=\"shared\" si=\"1\"/>", "15"), f("C4", "<f t=\"shared\" si=\"1\"/>", "18")),
    ];
    let rows: String = rows.iter().enumerate().map(|(i, c)| format!("<row r=\"{}\">{c}</row>", i + 1)).collect();
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let sheet = format!("<worksheet xmlns=\"{main}\"><sheetData>{rows}</sheetData></worksheet>");
    let kinds = [("rId1", "worksheet", "worksheets/sheet1.xml"), ("rId2", "worksheet", "worksheets/sheet2.xml"), ("rId3", "worksheet", "worksheets/sheet3.xml"), ("rId4", "styles", "styles.xml")];
    let rels: String = kinds.iter().map(|(i, k, t)| format!("<Relationship Id=\"{i}\" Type=\"{rel}/{k}\" Target=\"{t}\"/>")).collect();
    let pr = if d1904 { "<workbookPr date1904=\"1\"/>" } else { "" };
    let parts = [
        ("[Content_Types].xml", "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"xml\" ContentType=\"application/xml\"/></Types>".to_owned()),
        ("_rels/.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{rel}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        ("xl/workbook.xml", format!("<workbook xmlns=\"{main}\" xmlns:r=\"{rel}\">{pr}<sheets><sheet name=\"Shown\" sheetId=\"1\" r:id=\"rId1\"/><sheet name=\"Hid\" sheetId=\"2\" state=\"hidden\" r:id=\"rId2\"/><sheet name=\"Very\" sheetId=\"3\" state=\"veryHidden\" r:id=\"rId3\"/></sheets></workbook>")),
        ("xl/_rels/workbook.xml.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{rels}</Relationships>")),
        ("xl/styles.xml", format!("<styleSheet xmlns=\"{main}\"><cellXfs count=\"2\"><xf numFmtId=\"0\"/><xf numFmtId=\"14\" applyNumberFormat=\"1\"/></cellXfs></styleSheet>")),
        ("xl/worksheets/sheet1.xml", sheet.clone()),
        ("xl/worksheets/sheet2.xml", sheet.clone()),
        ("xl/worksheets/sheet3.xml", sheet),
    ];
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in parts {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn main() {
    for d1904 in [false, true] {
        let mut x: Xlsx<_> = open_workbook_from_rs(Cursor::new(book(d1904))).expect("opens");
        println!("d1904={d1904} has_1904_epoch={}", x.has_1904_epoch());
        for s in x.sheets_metadata() {
            println!("sheet {:?} {:?}", s.name, s.visible);
        }
        let mut anchors = HashMap::new();
        let mut r = x.worksheet_cells_reader("Shown").unwrap();
        while let Some(c) = r.next_cell_with_formula_metadata().unwrap() {
            let value = match &c.value {
                DataRef::DateTime(t) => format!("date {:?}", t.to_ymd_hms_milli()),
                v => format!("{v:?}"),
            };
            let ours = match &c.formula {
                Some(F::Shared { shared_index, formula, .. }) => {
                    anchors.insert(*shared_index, (c.pos, formula.clone()));
                    None
                }
                Some(F::SharedDerived { shared_index }) => anchors.get(shared_index).map(|(at, f)| expand_shared_formula(f, *at, c.pos).unwrap()),
                _ => None,
            };
            println!("meta {:?} {value} formula={:?} expanded_by_us={ours:?}", c.pos, c.formula);
        }
        drop(r);
        let mut r = x.worksheet_cells_reader("Shown").unwrap();
        while let Some(c) = r.next_cell_with_formula().unwrap() {
            println!("text {:?} {:?}", c.pos, c.formula);
        }
    }
}
