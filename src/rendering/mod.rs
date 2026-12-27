use crate::layout::{self, Layout, SenderInfo};
use crate::model::PostcardRecord;

pub fn paint_postcard(ui: &mut egui::Ui, record: &PostcardRecord, sender: &SenderInfo) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(
            ui.available_width().min(300.0),
            ui.available_width().min(300.0) * 1.48,
        ),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    let sx = rect.width() / layout::WIDTH_MM;
    let sy = rect.height() / layout::HEIGHT_MM;
    let map = |x: f32, y: f32| egui::pos2(rect.left() + x * sx, rect.top() + y * sy);
    painter.rect_filled(rect, 2.0, egui::Color32::from_rgb(255, 251, 239));
    painter.rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(1.0_f32, egui::Color32::DARK_GRAY),
    );
    let l: Layout = layout::calculate(record, sender);
    for (i, b) in l.forbidden.iter().enumerate() {
        let r = egui::Rect::from_min_size(map(b.x, b.y), egui::vec2(b.width * sx, b.height * sy));
        painter.rect_filled(
            r,
            0.0,
            egui::Color32::from_rgba_unmultiplied(240, 80, 70, 45),
        );
        painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0_f32, egui::Color32::RED));
        if i == 0 {
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "切手",
                egui::FontId::proportional(10.0),
                egui::Color32::DARK_RED,
            );
        }
    }
    for (i, b) in l.postal_boxes.iter().enumerate() {
        let r = egui::Rect::from_min_size(map(b.x, b.y), egui::vec2(b.width * sx, b.height * sy));
        painter.rect_stroke(
            r,
            0.0,
            egui::Stroke::new(0.8_f32, egui::Color32::from_rgb(190, 80, 70)),
        );
        if let Some(c) = layout::split_postal_code(&record.postal_code).get(i) {
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                c,
                egui::FontId::proportional(11.0),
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
            p.text(
                egui::pos2(x, y),
                egui::Align2::CENTER_TOP,
                ch.to_string(),
                egui::FontId::proportional((c.font_mm * sx).max(7.0)),
                egui::Color32::BLACK,
            );
            y += c.font_mm * sy;
        }
    }
}
