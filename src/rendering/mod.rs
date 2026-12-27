use crate::layout::{self, Layout, SenderInfo};
use crate::model::PostcardRecord;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ImageFit {
    #[default]
    Contain,
    Cover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PreviewSide {
    #[default]
    Front,
    Back,
}

pub struct LoadedBackImage {
    pub texture: egui::TextureHandle,
    pub size: [usize; 2],
    pub path: String,
}

pub fn image_destination(source: egui::Vec2, bounds: egui::Rect, fit: ImageFit) -> egui::Rect {
    if source.x <= 0.0 || source.y <= 0.0 {
        return bounds;
    }
    let scale = match fit {
        ImageFit::Contain => (bounds.width() / source.x).min(bounds.height() / source.y),
        ImageFit::Cover => (bounds.width() / source.x).max(bounds.height() / source.y),
    };
    let size = source * scale;
    egui::Rect::from_center_size(bounds.center(), size)
}

pub fn decode_back_image(path: &str) -> Result<egui::ColorImage, String> {
    let image = image::open(path).map_err(|e| e.to_string())?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        size,
        image.as_raw(),
    ))
}

pub fn load_back_texture(ctx: &egui::Context, path: &str) -> Result<LoadedBackImage, String> {
    let color = decode_back_image(path)?;
    let size = color.size;
    let texture = ctx.load_texture("back_image", color, egui::TextureOptions::LINEAR);
    Ok(LoadedBackImage {
        texture,
        size,
        path: path.to_owned(),
    })
}

pub fn paint_back_preview(ui: &mut egui::Ui, image: Option<&LoadedBackImage>, fit: ImageFit) {
    let width = ui.available_width().min(300.0_f32);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, width * 1.48_f32), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0_f32, egui::Color32::WHITE);
    if let Some(loaded) = image {
        let source = egui::vec2(loaded.size[0] as f32, loaded.size[1] as f32);
        let dest = image_destination(source, rect, fit);
        let uv =
            egui::Rect::from_min_max(egui::pos2(0.0_f32, 0.0_f32), egui::pos2(1.0_f32, 1.0_f32));
        painter.image(loaded.texture.id(), dest, uv, egui::Color32::WHITE);
    } else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "通信面（裏）画像が\n読み込まれていません",
            egui::FontId::proportional(13.0_f32),
            egui::Color32::GRAY,
        );
    }
    painter.rect_stroke(
        rect,
        2.0_f32,
        egui::Stroke::new(1.0_f32, egui::Color32::DARK_GRAY),
    );
}

pub fn paint_postcard(ui: &mut egui::Ui, record: &PostcardRecord, sender: &SenderInfo) {
    let width = ui.available_width().min(300.0_f32);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, width * 1.48_f32), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let sx = rect.width() / layout::WIDTH_MM;
    let sy = rect.height() / layout::HEIGHT_MM;
    let map = |x: f32, y: f32| egui::pos2(rect.left() + x * sx, rect.top() + y * sy);
    painter.rect_filled(rect, 2.0_f32, egui::Color32::from_rgb(255, 251, 239));
    painter.rect_stroke(
        rect,
        2.0_f32,
        egui::Stroke::new(1.0_f32, egui::Color32::DARK_GRAY),
    );
    let l: Layout = layout::calculate(record, sender);
    for (i, b) in l.forbidden.iter().enumerate() {
        let r = egui::Rect::from_min_size(map(b.x, b.y), egui::vec2(b.width * sx, b.height * sy));
        painter.rect_filled(
            r,
            0.0_f32,
            egui::Color32::from_rgba_unmultiplied(240, 80, 70, 45),
        );
        painter.rect_stroke(r, 0.0_f32, egui::Stroke::new(1.0_f32, egui::Color32::RED));
        if i == 0 {
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "切手",
                egui::FontId::proportional(10.0_f32),
                egui::Color32::DARK_RED,
            );
        }
    }
    for (i, b) in l.postal_boxes.iter().enumerate() {
        let r = egui::Rect::from_min_size(map(b.x, b.y), egui::vec2(b.width * sx, b.height * sy));
        painter.rect_stroke(
            r,
            0.0_f32,
            egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(190, 80, 70)),
        );
        if let Some(c) = layout::split_postal_code(&record.postal_code).get(i) {
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                c,
                egui::FontId::proportional(11.0_f32),
                egui::Color32::BLACK,
            );
        }
    }
    paint_columns(&painter, rect, &l, sx, sy);
}

fn paint_columns(p: &egui::Painter, rect: egui::Rect, l: &Layout, sx: f32, sy: f32) {
    for c in l
        .address_columns
        .iter()
        .chain(&l.recipient)
        .chain(&l.sender)
    {
        let x = rect.left() + c.x * sx;
        let mut y = rect.top() + c.y * sy;
        for ch in c.text.chars() {
            let ch = match ch {
                '-' | '－' | 'ー' => '｜',
                other => other,
            };
            p.text(
                egui::pos2(x, y),
                egui::Align2::CENTER_TOP,
                ch.to_string(),
                egui::FontId::proportional((c.font_mm * sx).max(7.0_f32)),
                egui::Color32::BLACK,
            );
            y += c.font_mm * sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contain_fits_entire_image_inside_bounds() {
        let bounds = egui::Rect::from_min_size(
            egui::pos2(0.0_f32, 0.0_f32),
            egui::vec2(100.0_f32, 148.0_f32),
        );
        let dest = image_destination(egui::vec2(200.0_f32, 100.0_f32), bounds, ImageFit::Contain);
        assert!((dest.width() - 100.0_f32).abs() < 0.01_f32);
        assert!((dest.height() - 50.0_f32).abs() < 0.01_f32);
        assert!((dest.center().y - bounds.center().y).abs() < 0.01_f32);
    }

    #[test]
    fn cover_fills_entire_bounds_preserving_aspect() {
        let bounds = egui::Rect::from_min_size(
            egui::pos2(0.0_f32, 0.0_f32),
            egui::vec2(100.0_f32, 148.0_f32),
        );
        let dest = image_destination(egui::vec2(200.0_f32, 100.0_f32), bounds, ImageFit::Cover);
        assert!((dest.height() - 148.0_f32).abs() < 0.01_f32);
        assert!((dest.width() - 296.0_f32).abs() < 0.01_f32);
        assert!((dest.center().x - bounds.center().x).abs() < 0.01_f32);
    }
}
