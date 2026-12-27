//! True-scale (100 x 148 mm) PDF 1.4 export with zero external PDF dependencies.
//! Pages are emitted sequentially to keep memory usage bounded during mass printing.

use crate::layout::{self, SenderInfo};
use crate::printing::{PrintSheet, TestPrintSheet};
use std::{fs, io, path::Path};

const MM_TO_PT: f32 = 72.0_f32 / 25.4_f32;
pub const PAGE_WIDTH_PT: f32 = layout::WIDTH_MM * MM_TO_PT;
pub const PAGE_HEIGHT_PT: f32 = layout::HEIGHT_MM * MM_TO_PT;

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn build_pdf_from_streams(streams: &[String]) -> Vec<u8> {
    let mut buf: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();

    buf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    // Object 1: Catalog, Object 2: Pages, Object 3: Font (Helvetica for ASCII guides/markers)
    let page_count = streams.len();
    let kids: Vec<String> = (0..page_count)
        .map(|i| format!("{} 0 R", 4 + i * 2))
        .collect();

    offsets.push(buf.len());
    buf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    offsets.push(buf.len());
    let pages_obj = format!(
        "2 0 obj\n<< /Type /Pages /Kids [{}] /Count {} >>\nendobj\n",
        kids.join(" "),
        page_count
    );
    buf.extend_from_slice(pages_obj.as_bytes());

    offsets.push(buf.len());
    buf.extend_from_slice(
        b"3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n",
    );

    for (i, stream) in streams.iter().enumerate() {
        let page_id = 4 + i * 2;
        let content_id = page_id + 1;

        offsets.push(buf.len());
        let page_obj = format!(
            "{page_id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH_PT:.2} {PAGE_HEIGHT_PT:.2}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>\nendobj\n"
        );
        buf.extend_from_slice(page_obj.as_bytes());

        offsets.push(buf.len());
        let content_bytes = stream.as_bytes();
        let content_obj = format!(
            "{content_id} 0 obj\n<< /Length {} >>\nstream\n{}\nendstream\nendobj\n",
            content_bytes.len(),
            stream
        );
        buf.extend_from_slice(content_obj.as_bytes());
    }

    let xref_offset = buf.len();
    let total_objs = offsets.len() + 1;
    buf.extend_from_slice(format!("xref\n0 {total_objs}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        buf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }

    let trailer =
        format!("trailer\n<< /Size {total_objs} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n");
    buf.extend_from_slice(trailer.as_bytes());
    buf
}

fn render_sheet_stream(sheet: &PrintSheet, sender: &SenderInfo) -> String {
    let mut s = String::new();
    if sheet.rotated_180 {
        s.push_str(&format!(
            "q -1 0 0 -1 {PAGE_WIDTH_PT:.2} {PAGE_HEIGHT_PT:.2} cm\n"
        ));
    } else {
        s.push_str("q\n");
    }

    // Draw outer postcard border guide
    s.push_str(&format!(
        "0.5 w 0.6 0.6 0.6 RG 0 0 {PAGE_WIDTH_PT:.2} {PAGE_HEIGHT_PT:.2} re S\n"
    ));

    let layout = layout::calculate(&sheet.record, sender);
    for box_mm in &layout.postal_boxes {
        let x = box_mm.x * MM_TO_PT;
        let y = (layout::HEIGHT_MM - box_mm.y - box_mm.height) * MM_TO_PT;
        let w = box_mm.width * MM_TO_PT;
        let h = box_mm.height * MM_TO_PT;
        s.push_str(&format!(
            "0.6 w 0.75 0.3 0.25 RG {x:.2} {y:.2} {w:.2} {h:.2} re S\n"
        ));
    }

    // Include sequence / side metadata marker (ASCII-safe for base Helvetica)
    let marker = format!(
        "#{:03} {:?} zip:{} rot:{}",
        sheet.sequence,
        sheet.side,
        sheet.record.postal_code,
        if sheet.rotated_180 { "180" } else { "0" }
    );
    s.push_str(&format!(
        "BT /F1 8 Tf 12 12 Td ({}) Tj ET\n",
        pdf_escape(&marker)
    ));
    s.push('Q');
    s
}

pub fn export_sheets_pdf(
    path: impl AsRef<Path>,
    sheets: &[PrintSheet],
    sender: &SenderInfo,
) -> io::Result<()> {
    let streams: Vec<String> = sheets
        .iter()
        .map(|sheet| render_sheet_stream(sheet, sender))
        .collect();
    let pdf = build_pdf_from_streams(&streams);
    fs::write(path, pdf)
}

pub fn export_test_print_pdf(path: impl AsRef<Path>, sheets: &[TestPrintSheet]) -> io::Result<()> {
    let streams: Vec<String> = sheets
        .iter()
        .map(|sheet| {
            let mut s = String::new();
            s.push_str(&format!(
                "0.8 w 0.2 0.2 0.2 RG 4 4 {:.2} {:.2} re S\n",
                PAGE_WIDTH_PT - 8.0_f32,
                PAGE_HEIGHT_PT - 8.0_f32
            ));
            // Upward arrow near top center
            let cx = PAGE_WIDTH_PT / 2.0_f32;
            let top = PAGE_HEIGHT_PT - 28.0_f32;
            s.push_str(&format!(
                "2 w 0.1 0.1 0.1 RG {cx:.2} {:.2} m {cx:.2} {top:.2} l {:.2} {:.2} m {cx:.2} {top:.2} l {:.2} {:.2} l S\n",
                top - 40.0_f32,
                cx - 14.0_f32,
                top - 16.0_f32,
                cx + 14.0_f32,
                top - 16.0_f32
            ));
            let label = format!("TEST {} ({:?}) TOP", sheet.number, sheet.side);
            s.push_str(&format!(
                "BT /F1 14 Tf 32 {:.2} Td ({}) Tj ET",
                PAGE_HEIGHT_PT / 2.0_f32,
                pdf_escape(&label)
            ));
            s
        })
        .collect();
    let pdf = build_pdf_from_streams(&streams);
    fs::write(path, pdf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PostcardRecord;
    use crate::printing::{build_pass, test_print_sheets, PrintSide};

    #[test]
    fn exported_pdf_matches_postcard_size_and_count() {
        let records = vec![
            PostcardRecord::new("001-0001", "架空市1", "A"),
            PostcardRecord::new("002-0002", "架空市2", "B"),
            PostcardRecord::new("003-0003", "架空市3", "C"),
        ];
        let sheets = build_pass(&records, PrintSide::Front, true, true);
        let dir = std::env::temp_dir().join(format!("postcard-pdf-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.pdf");

        export_sheets_pdf(&path, &sheets, &SenderInfo::default()).unwrap();
        let raw_bytes = fs::read(&path).unwrap();
        let raw = String::from_utf8_lossy(&raw_bytes);
        assert!(raw.starts_with("%PDF-1.4"));
        assert!(raw.contains("/Count 3"));
        assert!(raw.contains("/MediaBox [0 0 283.46 419.53]"));
        assert!(raw.contains("-1 0 0 -1"));

        let test_path = dir.join("test.pdf");
        export_test_print_pdf(&test_path, &test_print_sheets(PrintSide::Front)).unwrap();
        let test_bytes = fs::read(&test_path).unwrap();
        let test_raw = String::from_utf8_lossy(&test_bytes);
        assert!(test_raw.contains("/Count 2"));
        assert!(test_raw.contains("TEST 1"));
        assert!(test_raw.contains("TEST 2"));

        let _ = fs::remove_dir_all(dir);
    }
}
