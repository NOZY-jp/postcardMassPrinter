//! Raster backed, true scale postcard PDF export.
use crate::{
    layout::{self, SenderInfo},
    printing::{PrintSheet, PrintSide, TestPrintSheet},
    rendering::ImageFit,
};
use ab_glyph::{point, Font, FontRef, PxScale};
use image::{Rgb, RgbImage};
use std::{fs, io, path::Path};

const DPI: f32 = 300.0;
const W: u32 = 1181;
const H: u32 = 1748;
const PT: f32 = 72.0 / 25.4;
pub const PAGE_WIDTH_PT: f32 = layout::WIDTH_MM * PT;
pub const PAGE_HEIGHT_PT: f32 = layout::HEIGHT_MM * PT;

fn draw_text(
    img: &mut RgbImage,
    font: &FontRef<'_>,
    text: &str,
    x_mm: f32,
    y_mm: f32,
    size_mm: f32,
) {
    let scale = PxScale::from(size_mm * DPI / 25.4);
    let mut y = y_mm * DPI / 25.4;
    for ch in text.chars() {
        let ch = if matches!(ch, '-' | '－' | 'ー') {
            '｜'
        } else {
            ch
        };
        let glyph = font
            .glyph_id(ch)
            .with_scale_and_position(scale, point(x_mm * DPI / 25.4 - scale.x / 2.0, y + scale.y));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bb = outline.px_bounds();
            outline.draw(|x, y, v| {
                let px = bb.min.x as i32 + x as i32;
                let py = bb.min.y as i32 + y as i32;
                if px >= 0
                    && py >= 0
                    && (px as u32) < img.width()
                    && (py as u32) < img.height()
                    && v > 0.45
                {
                    img.put_pixel(px as u32, py as u32, Rgb([0, 0, 0]));
                }
            });
        }
        y += scale.y;
    }
}
fn render_front(
    sheet: &PrintSheet,
    sender: &SenderInfo,
    font_path: Option<&Path>,
) -> io::Result<RgbImage> {
    let mut img = RgbImage::from_pixel(W, H, Rgb([255, 255, 255]));
    let path = font_path
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "印刷用フォントが見つかりません"))?;
    let bytes = fs::read(path)?;
    let font = FontRef::try_from_slice(&bytes).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidData, "印刷用フォントを読み込めません")
    })?;
    let l = layout::calculate(&sheet.record, sender);
    for (i, b) in l.postal_boxes.iter().enumerate() {
        if let Some(c) = layout::split_postal_code(&sheet.record.postal_code).get(i) {
            draw_text(
                &mut img,
                &font,
                &c.to_string(),
                b.x + b.width / 2.0,
                b.y + b.height / 2.0 - 1.7,
                3.0,
            );
        }
    }
    for c in l
        .address_columns
        .iter()
        .chain(&l.recipient)
        .chain(&l.sender)
    {
        draw_text(&mut img, &font, &c.text, c.x, c.y, c.font_mm);
    }
    Ok(img)
}
fn render_back(path: Option<&Path>, fit: ImageFit) -> io::Result<RgbImage> {
    let mut canvas = RgbImage::from_pixel(W, H, Rgb([255, 255, 255]));
    if let Some(path) = path {
        let src = image::open(path).map_err(io::Error::other)?.to_rgb8();
        let sx = W as f32 / src.width() as f32;
        let sy = H as f32 / src.height() as f32;
        let scale = match fit {
            ImageFit::Contain => sx.min(sy),
            ImageFit::Cover => sx.max(sy),
        };
        let nw = (src.width() as f32 * scale).round() as u32;
        let nh = (src.height() as f32 * scale).round() as u32;
        let resized = image::imageops::resize(&src, nw, nh, image::imageops::FilterType::Lanczos3);
        let ox = (W as i64 - nw as i64) / 2;
        let oy = (H as i64 - nh as i64) / 2;
        for y in 0..H {
            for x in 0..W {
                let xx = x as i64 - ox;
                let yy = y as i64 - oy;
                if xx >= 0 && yy >= 0 && xx < nw as i64 && yy < nh as i64 {
                    canvas.put_pixel(x, y, *resized.get_pixel(xx as u32, yy as u32));
                }
            }
        }
    }
    Ok(canvas)
}
fn pdf(images: Vec<RgbImage>, rotations: &[bool]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = vec![0usize];
    let n = images.len();
    let mut objs = Vec::<Vec<u8>>::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objs.push(
        format!(
            "<< /Type /Pages /Count {n} /Kids [{}] >>",
            (0..n)
                .map(|i| format!("{} 0 R", 3 + i * 3))
                .collect::<Vec<_>>()
                .join(" ")
        )
        .into_bytes(),
    );
    for (i, img) in images.iter().enumerate() {
        let mut enc = std::io::Cursor::new(Vec::new());
        let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut enc, 92).encode_image(img);
        let stream = enc.into_inner();
        let page = 3 + i * 3;
        let xo = page + 1;
        let co = page + 2;
        let rot = if rotations.get(i).copied().unwrap_or(false) {
            format!("q -1 0 0 -1 {PAGE_WIDTH_PT:.2} {PAGE_HEIGHT_PT:.2} cm /Im Do Q")
        } else {
            "/Im Do".into()
        };
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH_PT:.2} {PAGE_HEIGHT_PT:.2}] /Resources << /XObject << /Im {xo} 0 R >> >> /Contents {co} 0 R >>").into_bytes());
        let mut x= format!("<< /Type /XObject /Subtype /Image /Width {W} /Height {H} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",stream.len()).into_bytes();
        x.extend(stream);
        x.extend_from_slice(b"\nendstream");
        objs.push(x);
        objs.push(format!("<< /Length {} >>\nstream\n{}\nendstream", rot.len(), rot).into_bytes());
    }
    for (i, obj) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(obj);
        out.extend_from_slice(b"\nendobj\n");
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offs.len() + 1).as_bytes());
    for o in offs.iter().skip(1) {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF",
            offs.len() + 1
        )
        .as_bytes(),
    );
    out
}
pub fn export_sheets_pdf(
    path: impl AsRef<Path>,
    sheets: &[PrintSheet],
    sender: &SenderInfo,
    back_image_path: Option<&Path>,
    fit: ImageFit,
    font_path: Option<&Path>,
) -> io::Result<()> {
    if sheets.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "出力対象がありません",
        ));
    }
    let mut imgs = Vec::new();
    let mut rots = Vec::new();
    for s in sheets {
        imgs.push(if s.side == PrintSide::Front {
            render_front(s, sender, font_path)?
        } else {
            render_back(back_image_path, fit)?
        });
        rots.push(s.rotated_180);
    }
    fs::write(path, pdf(imgs, &rots))
}
pub fn export_test_print_pdf(path: impl AsRef<Path>, sheets: &[TestPrintSheet]) -> io::Result<()> {
    let imgs = vec![RgbImage::from_pixel(W, H, Rgb([255, 255, 255])); sheets.len()];
    fs::write(path, pdf(imgs, &vec![false; sheets.len()]))
}
