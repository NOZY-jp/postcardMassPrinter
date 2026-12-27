use crate::layout::check_all_enabled;
use crate::rendering::{
    load_back_texture, paint_back_preview, paint_postcard, ImageFit, LoadedBackImage, PreviewSide,
};
use crate::settings::{available_japanese_fonts, default_settings_path, AppSettings};
use crate::{
    address_book,
    model::{PostcardRecord, RecordStatus},
};

pub struct PostcardApp {
    records: Vec<PostcardRecord>,
    selected: Option<usize>,
    archived: bool,
    path: String,
    back_image_path: String,
    back_image: Option<LoadedBackImage>,
    back_fit: ImageFit,
    preview_side: PreviewSide,
    settings_path: String,
    error: String,
    settings: AppSettings,
    fonts: Vec<String>,
}

impl Default for PostcardApp {
    fn default() -> Self {
        let settings_path = default_settings_path().to_string_lossy().into_owned();
        let settings = AppSettings::load_toml(&settings_path).unwrap_or_default();
        Self {
            records: Vec::new(),
            selected: None,
            archived: false,
            path: String::new(),
            back_image_path: String::new(),
            back_image: None,
            back_fit: ImageFit::Contain,
            preview_side: PreviewSide::Front,
            settings_path,
            error: String::new(),
            settings,
            fonts: available_japanese_fonts(),
        }
    }
}

impl PostcardApp {
    fn set_enabled(&mut self, index: usize, enabled: bool) {
        if let Some(record) = self.records.get_mut(index) {
            if record.status != RecordStatus::Archived {
                record.status = if enabled {
                    RecordStatus::Enabled
                } else {
                    RecordStatus::Disabled
                };
            }
        }
    }
    fn archive(&mut self, index: usize) {
        if let Some(r) = self.records.get_mut(index) {
            r.status = RecordStatus::Archived;
        }
    }
    fn restore(&mut self, index: usize) {
        if let Some(r) = self.records.get_mut(index) {
            r.status = RecordStatus::Disabled;
        }
    }
    fn add(&mut self) {
        self.records.push(PostcardRecord::new("", "", ""));
        self.selected = Some(self.records.len() - 1);
        self.archived = false;
    }
    fn counts(&self) -> (usize, usize) {
        (
            self.records
                .iter()
                .filter(|r| r.status == RecordStatus::Enabled)
                .count(),
            self.records.len(),
        )
    }
    fn load(&mut self) {
        match address_book::read_csv(&self.path) {
            Ok(records) => {
                self.records = records;
                self.selected = None;
                self.error.clear();
            }
            Err(errors) => {
                self.error = errors
                    .iter()
                    .map(|e| format!("行 {}: {}", e.row, e.message))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
    }
    fn save(&mut self) {
        match address_book::write_csv_safe(&self.path, &self.records) {
            Ok(()) => self.error.clear(),
            Err(e) => self.error = e.to_string(),
        }
    }
    fn load_back(&mut self, ctx: &egui::Context) {
        match load_back_texture(ctx, &self.back_image_path) {
            Ok(loaded) => {
                self.back_image = Some(loaded);
                self.preview_side = PreviewSide::Back;
                self.error.clear();
            }
            Err(e) => self.error = format!("通信面画像の読込に失敗しました: {e}"),
        }
    }
    fn save_settings(&mut self) {
        match self.settings.save_toml(&self.settings_path) {
            Ok(()) => self.error.clear(),
            Err(e) => self.error = e.to_string(),
        }
    }
    fn load_settings(&mut self) {
        match AppSettings::load_toml(&self.settings_path) {
            Ok(settings) => {
                self.settings = settings;
                self.error.clear();
            }
            Err(e) => self.error = e.to_string(),
        }
    }
}

impl eframe::App for PostcardApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        let warnings = check_all_enabled(&self.records, &self.settings.sender);

        egui::TopBottomPanel::top("toolbar").show(context, |ui| {
            ui.horizontal(|ui| {
                ui.heading("はがき印刷");
                ui.separator();
                ui.selectable_value(&mut self.archived, false, "通常");
                ui.selectable_value(&mut self.archived, true, "アーカイブ");
                ui.separator();
                ui.label(format!(
                    "印刷対象: {} / {} 件",
                    self.counts().0,
                    self.counts().1
                ));
                ui.separator();
                if warnings.is_empty() {
                    ui.label("レイアウト警告: 0件");
                } else {
                    ui.colored_label(
                        egui::Color32::from_rgb(200, 90, 0),
                        format!("レイアウト警告: {}件", warnings.len()),
                    );
                }
            });
            ui.horizontal(|ui| {
                ui.label("CSV");
                ui.text_edit_singleline(&mut self.path);
                if ui.button("読込").clicked() {
                    self.load();
                }
                if ui.button("保存").clicked() {
                    self.save();
                }
                if ui.button("新規追加").clicked() {
                    self.add();
                }
                ui.separator();
                ui.label("フォント");
                egui::ComboBox::from_id_salt("font_select")
                    .selected_text(&self.settings.selected_font)
                    .show_ui(ui, |ui| {
                        for font in &self.fonts {
                            ui.selectable_value(
                                &mut self.settings.selected_font,
                                font.clone(),
                                font,
                            );
                        }
                    });
                if ui.button("設定保存").clicked() {
                    self.save_settings();
                }
                if ui.button("設定読込").clicked() {
                    self.load_settings();
                }
            });
            ui.horizontal(|ui| {
                ui.label("通信面画像");
                ui.text_edit_singleline(&mut self.back_image_path);
                if ui.button("画像読込").clicked() {
                    self.load_back(context);
                }
                ui.selectable_value(&mut self.back_fit, ImageFit::Contain, "全体を収める");
                ui.selectable_value(&mut self.back_fit, ImageFit::Cover, "全面に切り抜き");
            });
        });
        egui::CentralPanel::default().show(context, |ui| {
            if !self.error.is_empty() {
                ui.colored_label(egui::Color32::RED, &self.error);
            }
            if !warnings.is_empty() {
                ui.collapsing(
                    format!("レイアウト警告一覧 ({}件)", warnings.len()),
                    |ui| {
                        for w in &warnings {
                            ui.label(format!("{} (行 {}): {}", w.name, w.index + 1, w.message));
                        }
                    },
                );
            }
            ui.columns(2, |cols| {
                egui::ScrollArea::vertical().show(&mut cols[0], |ui| {
                    let mut actions = Vec::new();
                    for (i, r) in self
                        .records
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| (r.status == RecordStatus::Archived) == self.archived)
                    {
                        ui.horizontal(|ui| {
                            if !self.archived {
                                let mut enabled = r.status == RecordStatus::Enabled;
                                if ui.checkbox(&mut enabled, "").changed() {
                                    actions.push((i, if enabled { 0 } else { 1 }));
                                }
                            }
                            if ui
                                .selectable_label(
                                    self.selected == Some(i),
                                    format!("{}　{}", r.name, r.address),
                                )
                                .clicked()
                            {
                                self.selected = Some(i);
                            }
                            if self.archived {
                                if ui.button("復元").clicked() {
                                    actions.push((i, 3));
                                }
                            } else if ui.button("Archive").clicked() {
                                actions.push((i, 2));
                            }
                        });
                    }
                    for (i, action) in actions {
                        match action {
                            0 => self.set_enabled(i, true),
                            1 => self.set_enabled(i, false),
                            2 => self.archive(i),
                            _ => self.restore(i),
                        }
                    }
                });
                cols[1].horizontal(|ui| {
                    ui.heading("プレビュー");
                    ui.separator();
                    ui.selectable_value(&mut self.preview_side, PreviewSide::Front, "宛名面（表）");
                    ui.selectable_value(&mut self.preview_side, PreviewSide::Back, "通信面（裏）");
                });
                match self.preview_side {
                    PreviewSide::Back => {
                        paint_back_preview(&mut cols[1], self.back_image.as_ref(), self.back_fit);
                    }
                    PreviewSide::Front => {
                        cols[1].horizontal(|ui| {
                            ui.label("差出人郵便番号");
                            ui.text_edit_singleline(&mut self.settings.sender.postal_code);
                        });
                        cols[1].horizontal(|ui| {
                            ui.label("差出人住所");
                            ui.text_edit_singleline(&mut self.settings.sender.address);
                        });
                        cols[1].horizontal(|ui| {
                            ui.label("差出人氏名");
                            ui.text_edit_singleline(&mut self.settings.sender.name);
                        });
                        if let Some(i) = self.selected.filter(|i| {
                            *i < self.records.len()
                                && (self.records[*i].status == RecordStatus::Archived)
                                    == self.archived
                        }) {
                            let r = &mut self.records[i];
                            cols[1].heading("住所録の編集");
                            paint_postcard(&mut cols[1], r, &self.settings.sender);
                            cols[1].horizontal(|ui| {
                                ui.label("郵便番号");
                                ui.text_edit_singleline(&mut r.postal_code);
                            });
                            cols[1].horizontal(|ui| {
                                ui.label("住所");
                                ui.text_edit_singleline(&mut r.address);
                            });
                            cols[1].horizontal(|ui| {
                                ui.label("名前");
                                ui.text_edit_singleline(&mut r.name);
                            });
                            cols[1].horizontal(|ui| {
                                ui.label("敬称");
                                ui.text_edit_singleline(&mut r.honorific);
                            });
                        } else {
                            cols[1].label("レコードを選択してください");
                        }
                    }
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actions_update_status_and_counts() {
        let mut app = PostcardApp::default();
        app.add();
        assert_eq!(app.counts(), (1, 1));
        app.set_enabled(0, false);
        assert_eq!(app.counts(), (0, 1));
        app.archive(0);
        app.restore(0);
        assert_eq!(app.records[0].status, RecordStatus::Disabled);
        assert_eq!(app.counts(), (0, 1));
    }
}
