use crate::export::{export_sheets_pdf, export_test_print_pdf};
use crate::layout::check_all_enabled;
use crate::printing::{
    start_duplex_session, test_print_sheets, DuplexPhase, DuplexSession, PrintMode, PrintSide,
};
use crate::rendering::{
    load_back_texture, paint_back_preview, paint_postcard, ImageFit, LoadedBackImage, PreviewSide,
};
use crate::settings::{
    available_japanese_fonts, default_settings_path, install_egui_japanese_font, AppSettings,
};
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
    print_mode: PrintMode,
    pdf_output_dir: String,
    active_session: Option<DuplexSession>,
    status_message: String,
    settings_path: String,
    error: String,
    settings: AppSettings,
    fonts: Vec<String>,
    font_filter: String,
    applied_font: String,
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
            print_mode: PrintMode::ManualDuplex,
            pdf_output_dir: ".".to_owned(),
            active_session: None,
            status_message: String::new(),
            settings_path,
            error: String::new(),
            settings,
            fonts: available_japanese_fonts(),
            font_filter: String::new(),
            applied_font: String::new(),
        }
    }
}

impl PostcardApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::default();
        app.apply_font(&cc.egui_ctx);
        app
    }

    fn apply_font(&mut self, ctx: &egui::Context) {
        if self.applied_font == self.settings.selected_font {
            return;
        }
        match install_egui_japanese_font(ctx, &self.settings.selected_font) {
            Ok(_) => {
                self.applied_font = self.settings.selected_font.clone();
            }
            Err(e) => {
                self.error = e;
                self.applied_font = self.settings.selected_font.clone();
            }
        }
    }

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
    pub fn load_startup_csv(&mut self, path: &str) {
        self.path = path.to_owned();
        match address_book::read_csv(path) {
            Ok(records) => {
                self.selected = records
                    .iter()
                    .position(|record| !record.joint_name_1.trim().is_empty())
                    .or_else(|| (!records.is_empty()).then_some(0));
                self.records = records;
                self.archived = false;
                self.preview_side = PreviewSide::Front;
                self.error.clear();
            }
            Err(errors) => {
                self.selected = None;
                self.error = errors
                    .iter()
                    .map(|e| format!("行 {}: {}", e.row, e.message))
                    .collect::<Vec<_>>()
                    .join("\n");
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
            Ok(()) => {
                self.error.clear();
                self.status_message = "設定を保存しました".to_owned();
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    fn load_settings(&mut self) {
        match AppSettings::load_toml(&self.settings_path) {
            Ok(settings) => {
                self.settings = settings;
                self.error.clear();
                self.status_message = "設定を読み込みました".to_owned();
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    fn start_first_pass_pdf(&mut self) {
        let session = start_duplex_session(&self.records, &self.settings.duplex, self.print_mode);
        let out_path = std::path::Path::new(&self.pdf_output_dir).join("pass1.pdf");
        match export_sheets_pdf(&out_path, &session.first_pass, &self.settings.sender) {
            Ok(()) => {
                self.error.clear();
                self.status_message = format!(
                    "第1面 PDF ({}件) を出力しました: {}",
                    session.first_pass.len(),
                    out_path.display()
                );
                self.active_session = Some(session);
            }
            Err(e) => self.error = format!("第1面 PDF の出力に失敗しました: {e}"),
        }
    }
    fn export_second_pass_pdf(&mut self) {
        let out_path = std::path::Path::new(&self.pdf_output_dir).join("pass2.pdf");
        let Some(session) = self.active_session.as_mut() else {
            self.error = "先に第1面を実行してください".to_owned();
            return;
        };
        match session.take_second_pass() {
            Ok(sheets) => match export_sheets_pdf(&out_path, sheets, &self.settings.sender) {
                Ok(()) => {
                    self.error.clear();
                    self.status_message = format!(
                        "第2面 PDF ({}件) を出力しました: {}",
                        sheets.len(),
                        out_path.display()
                    );
                }
                Err(e) => self.error = format!("第2面 PDF の出力に失敗しました: {e}"),
            },
            Err(msg) => self.error = msg.to_owned(),
        }
    }
    fn export_test_pdf(&mut self) {
        let out_path = std::path::Path::new(&self.pdf_output_dir).join("duplex_test.pdf");
        let sheets = test_print_sheets(self.settings.duplex.first_side);
        match export_test_print_pdf(&out_path, &sheets) {
            Ok(()) => {
                self.error.clear();
                self.status_message =
                    format!("テスト印刷 PDF を出力しました: {}", out_path.display());
            }
            Err(e) => self.error = format!("テスト印刷 PDF の出力に失敗しました: {e}"),
        }
    }
}

impl eframe::App for PostcardApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_font(context);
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
                ui.text_edit_singleline(&mut self.font_filter);
                egui::ComboBox::from_id_salt("font_select")
                    .selected_text(&self.settings.selected_font)
                    .show_ui(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(320.0)
                            .show(ui, |ui| {
                                for font in &self.fonts {
                                    if !font
                                        .to_lowercase()
                                        .contains(&self.font_filter.to_lowercase())
                                    {
                                        continue;
                                    }
                                    ui.selectable_value(
                                        &mut self.settings.selected_font,
                                        font.clone(),
                                        font,
                                    );
                                }
                            });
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
            ui.horizontal(|ui| {
                ui.label("印刷/PDF");
                ui.selectable_value(&mut self.print_mode, PrintMode::ManualDuplex, "手動両面");
                ui.selectable_value(&mut self.print_mode, PrintMode::FrontOnly, "宛名面のみ");
                ui.selectable_value(&mut self.print_mode, PrintMode::BackOnly, "通信面のみ");
                ui.separator();
                ui.selectable_value(
                    &mut self.settings.duplex.first_side,
                    PrintSide::Back,
                    "通信面→宛名面",
                );
                ui.selectable_value(
                    &mut self.settings.duplex.first_side,
                    PrintSide::Front,
                    "宛名面→通信面",
                );
                ui.checkbox(&mut self.settings.duplex.reverse_second_pass, "第2面逆順");
                ui.checkbox(
                    &mut self.settings.duplex.rotate_second_pass_180,
                    "第2面180度回転",
                );
            });
            ui.horizontal(|ui| {
                ui.label("PDF出力先");
                ui.text_edit_singleline(&mut self.pdf_output_dir);
                if ui.button("テスト印刷PDF").clicked() {
                    self.export_test_pdf();
                }
                if ui.button("第1面PDF出力").clicked() {
                    self.start_first_pass_pdf();
                }
                if let Some(session) = self.active_session.as_mut() {
                    if session.phase == DuplexPhase::WaitingReload {
                        ui.checkbox(&mut session.reload_confirmed, "再セット完了を確認");
                        if ui.button("第2面PDF出力").clicked() {
                            self.export_second_pass_pdf();
                        }
                    }
                }
            });
        });
        egui::CentralPanel::default().show(context, |ui| {
            if !self.error.is_empty() {
                ui.colored_label(egui::Color32::RED, &self.error);
            }
            if !self.status_message.is_empty() {
                ui.colored_label(egui::Color32::from_rgb(20, 120, 60), &self.status_message);
            }
            if let Some(session) = &self.active_session {
                if session.phase == DuplexPhase::WaitingReload {
                    ui.colored_label(
                        egui::Color32::from_rgb(30, 90, 170),
                        session.reload_instruction(),
                    );
                }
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
            let available_h = ui.available_height();
            ui.columns(2, |cols| {
                egui::ScrollArea::vertical()
                    .id_salt("address_list_scroll")
                    .auto_shrink([false, false])
                    .max_height(available_h)
                    .show(&mut cols[0], |ui| {
                        let mut actions = Vec::new();
                        for (i, r) in
                            self.records.iter().enumerate().filter(|(_, r)| {
                                (r.status == RecordStatus::Archived) == self.archived
                            })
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
                egui::ScrollArea::vertical()
                    .id_salt("preview_edit_scroll")
                    .auto_shrink([false, false])
                    .max_height(available_h)
                    .show(&mut cols[1], |ui| {
                        ui.horizontal(|ui| {
                            ui.heading("プレビュー");
                            ui.separator();
                            ui.selectable_value(
                                &mut self.preview_side,
                                PreviewSide::Front,
                                "宛名面（表）",
                            );
                            ui.selectable_value(
                                &mut self.preview_side,
                                PreviewSide::Back,
                                "通信面（裏）",
                            );
                        });
                        match self.preview_side {
                            PreviewSide::Back => {
                                paint_back_preview(ui, self.back_image.as_ref(), self.back_fit);
                            }
                            PreviewSide::Front => {
                                ui.horizontal(|ui| {
                                    ui.label("差出人郵便番号");
                                    ui.text_edit_singleline(&mut self.settings.sender.postal_code);
                                });
                                ui.horizontal(|ui| {
                                    ui.label("差出人住所");
                                    ui.text_edit_singleline(&mut self.settings.sender.address);
                                });
                                ui.horizontal(|ui| {
                                    ui.label("差出人氏名");
                                    ui.text_edit_singleline(&mut self.settings.sender.name);
                                });
                                if let Some(i) = self.selected.filter(|i| {
                                    *i < self.records.len()
                                        && (self.records[*i].status == RecordStatus::Archived)
                                            == self.archived
                                }) {
                                    let r = &mut self.records[i];
                                    ui.heading("住所録の編集");
                                    paint_postcard(ui, r, &self.settings.sender);
                                    ui.horizontal(|ui| {
                                        ui.label("郵便番号");
                                        ui.text_edit_singleline(&mut r.postal_code);
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("住所");
                                        ui.text_edit_singleline(&mut r.address);
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("名前");
                                        ui.text_edit_singleline(&mut r.name);
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("敬称");
                                        ui.text_edit_singleline(&mut r.honorific);
                                    });
                                    for n in 1..=5 {
                                        ui.horizontal(|ui| {
                                            ui.label(format!("連名{n}"));
                                            ui.text_edit_singleline(match n {
                                                1 => &mut r.joint_name_1,
                                                2 => &mut r.joint_name_2,
                                                3 => &mut r.joint_name_3,
                                                4 => &mut r.joint_name_4,
                                                _ => &mut r.joint_name_5,
                                            });
                                            ui.label("敬称");
                                            ui.text_edit_singleline(match n {
                                                1 => &mut r.joint_honorific_1,
                                                2 => &mut r.joint_honorific_2,
                                                3 => &mut r.joint_honorific_3,
                                                4 => &mut r.joint_honorific_4,
                                                _ => &mut r.joint_honorific_5,
                                            });
                                        });
                                    }
                                } else {
                                    ui.label("レコードを選択してください");
                                }
                            }
                        }
                    });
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

    #[test]
    fn startup_csv_selects_first_joint_record_or_first_record() {
        let path = std::env::temp_dir().join(format!("joint-startup-{}.csv", std::process::id()));
        std::fs::write(&path, "postal_code,address,name,honorific,status,joint_name_1,joint_honorific_1\n111-1111,架空県,架空一郎,様,Enabled,,\n222-2222,架空府,架空二郎,様,Enabled,架空花子,殿\n").unwrap();
        let mut app = PostcardApp::default();
        app.load_startup_csv(path.to_str().unwrap());
        assert_eq!(app.selected, Some(1));
        assert_eq!(app.preview_side, PreviewSide::Front);
        let _ = std::fs::remove_file(&path);
    }
}
