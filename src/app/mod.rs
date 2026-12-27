use crate::{
    address_book,
    export::export_sheets_pdf,
    layout::check_all_enabled,
    model::{PostcardRecord, RecordStatus},
    printing::{start_duplex_session, DuplexSession, PrintMode},
    rendering::{
        load_back_texture, paint_back_preview, paint_postcard, ImageFit, LoadedBackImage,
        PreviewSide,
    },
    settings::{
        available_japanese_fonts, default_settings_path, install_egui_japanese_font, AppSettings,
    },
};

pub struct PostcardApp {
    records: Vec<PostcardRecord>,
    selected: Option<usize>,
    archived: bool,
    path: String,
    current_file_path: Option<String>,
    search: String,
    dirty: bool,
    back_image_path: String,
    back_image: Option<LoadedBackImage>,
    back_fit: ImageFit,
    preview_side: PreviewSide,
    zoom: f32,
    guides: bool,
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
    edit_snapshot: Option<PostcardRecord>,
}

impl Default for PostcardApp {
    fn default() -> Self {
        let settings_path = default_settings_path().to_string_lossy().into_owned();
        let settings = AppSettings::load_toml(&settings_path).unwrap_or_default();
        Self {
            records: vec![],
            selected: None,
            archived: false,
            path: String::new(),
            current_file_path: None,
            search: String::new(),
            dirty: false,
            back_image_path: String::new(),
            back_image: None,
            back_fit: ImageFit::Contain,
            preview_side: PreviewSide::Front,
            zoom: 1.0,
            guides: false,
            print_mode: PrintMode::ManualDuplex,
            pdf_output_dir: ".".into(),
            active_session: None,
            status_message: String::new(),
            settings_path,
            error: String::new(),
            settings,
            fonts: available_japanese_fonts(),
            font_filter: String::new(),
            applied_font: String::new(),
            edit_snapshot: None,
        }
    }
}

impl PostcardApp {
    pub fn new(cc: &eframe::CreationContext<'_>, startup_csv: Option<String>) -> Self {
        let mut app = Self::default();
        app.apply_font(&cc.egui_ctx);
        if let Some(path) = startup_csv {
            app.path = path;
            app.load();
        }
        app
    }
    fn apply_font(&mut self, ctx: &egui::Context) {
        if self.applied_font != self.settings.ui_font {
            if let Err(e) = install_egui_japanese_font(ctx, &self.settings.ui_font) {
                self.error = e;
            }
            self.applied_font = self.settings.ui_font.clone();
        }
    }
    fn auto_select(&mut self) {
        self.selected = self
            .records
            .iter()
            .position(|r| r.status != RecordStatus::Archived);
    }
    fn load(&mut self) {
        let candidate = self.path.clone();
        match address_book::read_csv(&candidate) {
            Ok(records) => {
                self.records = records;
                self.current_file_path = Some(candidate.clone());
                self.auto_select();
                self.edit_snapshot = self.selected.map(|i| self.records[i].clone());
                self.dirty = false;
                self.error.clear();
                self.status_message = format!(
                    "読み込みました: {}",
                    std::path::Path::new(&candidate)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or(&candidate)
                );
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
        let Some(path) = self.current_file_path.as_ref() else {
            self.error = "名前を付けて保存してください".into();
            return;
        };
        match address_book::write_csv_safe(path, &self.records) {
            Ok(()) => {
                self.dirty = false;
                self.error.clear();
                self.status_message = "保存しました".into();
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    fn add(&mut self) {
        self.records.push(PostcardRecord::new("", "", ""));
        self.selected = Some(self.records.len() - 1);
        self.archived = false;
        self.edit_snapshot = Some(self.records.last().unwrap().clone());
        self.dirty = true;
    }
    fn set_enabled(&mut self, i: usize, enabled: bool) {
        if let Some(r) = self.records.get_mut(i) {
            if r.status != RecordStatus::Archived {
                r.status = if enabled {
                    RecordStatus::Enabled
                } else {
                    RecordStatus::Disabled
                };
                self.dirty = true;
            }
        }
    }
    fn archive(&mut self, i: usize) {
        if let Some(r) = self.records.get_mut(i) {
            r.status = RecordStatus::Archived;
            self.dirty = true;
        }
    }
    fn restore(&mut self, i: usize) {
        if let Some(r) = self.records.get_mut(i) {
            r.status = RecordStatus::Disabled;
            self.dirty = true;
        }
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
    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save_toml(&self.settings_path) {
            self.error = e.to_string()
        } else {
            self.status_message = "設定を保存しました".into()
        }
    }
}

impl eframe::App for PostcardApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_font(ctx);
        let warnings = check_all_enabled(&self.records, &self.settings.sender);
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("開く").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("CSV", &["csv"])
                        .pick_file()
                    {
                        self.path = p.display().to_string();
                        self.load();
                    }
                }
                if ui.button("保存").clicked() {
                    self.save();
                }
                if ui.button("名前を付けて保存").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("CSV", &["csv"])
                        .save_file()
                    {
                        let candidate = p.display().to_string();
                        if address_book::write_csv_safe(&candidate, &self.records).is_ok() {
                            self.current_file_path = Some(candidate.clone());
                            self.path = candidate;
                            self.dirty = false;
                        } else {
                            self.error = "CSV保存に失敗しました".into();
                        }
                    }
                }
                if ui.button("新規宛先").clicked() {
                    self.add();
                }
                ui.label("検索");
                ui.add_sized(
                    [120.0, ui.spacing().interact_size.y],
                    egui::TextEdit::singleline(&mut self.search),
                );
                ui.checkbox(&mut self.archived, "アーカイブ");
                if ui.button("設定保存").clicked() {
                    self.save_settings();
                }
                if ui.button("印刷・PDF").clicked() {
                    let session =
                        start_duplex_session(&self.records, &self.settings.duplex, self.print_mode);
                    let out = std::path::Path::new(&self.pdf_output_dir).join("pass1.pdf");
                    match export_sheets_pdf(
                        out,
                        &session.first_pass,
                        &self.settings.sender,
                        if self.back_image_path.is_empty() {
                            None
                        } else {
                            Some(std::path::Path::new(&self.back_image_path))
                        },
                        self.back_fit,
                        crate::settings::font_path_for_name(&self.settings.print_font).as_deref(),
                    ) {
                        Ok(()) => {
                            self.active_session = Some(session);
                            self.status_message = "第1面PDFを出力しました".into()
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                }
                ui.label(if self.dirty {
                    "● 未保存"
                } else {
                    "保存済み"
                });
            });
        });
        egui::SidePanel::left("book")
            .resizable(true)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.heading("住所録");
                ui.label(format!(
                    "印刷対象 {} / {}",
                    self.counts().0,
                    self.counts().1
                ));
                egui::ScrollArea::both().show(ui, |ui| {
                    let mut enabled_changes = Vec::new();
                    egui::Grid::new("records").striped(true).show(ui, |ui| {
                        for (i, r) in self.records.iter_mut().enumerate() {
                            if (r.status == RecordStatus::Archived) != self.archived
                                || (!self.search.is_empty()
                                    && !format!("{} {} {}", r.name, r.address, r.postal_code)
                                        .contains(&self.search))
                            {
                                continue;
                            }
                            let mut enabled = r.status == RecordStatus::Enabled;
                            if ui.checkbox(&mut enabled, "").changed() {
                                enabled_changes.push((i, enabled));
                            }
                            let response = ui.selectable_label(self.selected == Some(i), &r.name);
                            let clicked = response.clicked();
                            ui.label(&r.honorific);
                            ui.label(&r.postal_code);
                            ui.label(&r.address);
                            ui.label("");
                            ui.end_row();
                            if clicked {
                                self.selected = Some(i);
                                self.preview_side = PreviewSide::Front;
                                self.edit_snapshot = Some(r.clone());
                            }
                        }
                    });
                    for (i, enabled) in enabled_changes {
                        self.set_enabled(i, enabled);
                    }
                });
            });
        egui::SidePanel::right("preview")
            .resizable(true)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.preview_side, PreviewSide::Front, "宛名面");
                    ui.selectable_value(&mut self.preview_side, PreviewSide::Back, "通信面");
                });
                ui.horizontal(|ui| {
                    ui.label("ズーム");
                    ui.add(egui::Slider::new(&mut self.zoom, 0.5..=2.0));
                    ui.checkbox(&mut self.guides, "ガイド");
                });
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.preview_side == PreviewSide::Back {
                        paint_back_preview(ui, self.back_image.as_ref(), self.back_fit)
                    } else if let Some(i) = self.selected {
                        if let Some(r) = self.records.get(i) {
                            paint_postcard(ui, r, &self.settings.sender)
                        }
                    }
                });
                ui.collapsing("差出人・書体設定", |ui| {
                    ui.label("差出人郵便番号");
                    ui.text_edit_singleline(&mut self.settings.sender.postal_code);
                    ui.label("差出人住所");
                    ui.text_edit_multiline(&mut self.settings.sender.address);
                    ui.label("差出人氏名");
                    ui.text_edit_singleline(&mut self.settings.sender.name);
                    ui.label("フォント検索");
                    ui.text_edit_singleline(&mut self.font_filter);
                    egui::ComboBox::from_id_salt("uifont")
                        .selected_text(&self.settings.ui_font)
                        .show_ui(ui, |ui| {
                            for f in self.fonts.iter().filter(|f| {
                                f.to_lowercase().contains(&self.font_filter.to_lowercase())
                            }) {
                                ui.selectable_value(&mut self.settings.ui_font, f.clone(), f);
                            }
                        });
                    egui::ComboBox::from_id_salt("printfont")
                        .selected_text(&self.settings.print_font)
                        .show_ui(ui, |ui| {
                            for f in self.fonts.iter().filter(|f| {
                                f.to_lowercase().contains(&self.font_filter.to_lowercase())
                            }) {
                                ui.selectable_value(&mut self.settings.print_font, f.clone(), f);
                            }
                        });
                    if ui.button("通信面画像を選択").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("画像", &["png", "jpg", "jpeg"])
                            .pick_file()
                        {
                            self.back_image_path = p.display().to_string();
                            match load_back_texture(ctx, &self.back_image_path) {
                                Ok(img) => self.back_image = Some(img),
                                Err(e) => self.error = e,
                            }
                        }
                    }
                    ui.selectable_value(&mut self.back_fit, ImageFit::Contain, "全体フィット");
                    ui.selectable_value(&mut self.back_fit, ImageFit::Cover, "全面");
                });
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            if !self.error.is_empty() {
                ui.colored_label(egui::Color32::RED, &self.error);
            }
            if !self.status_message.is_empty() {
                ui.label(&self.status_message);
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                if let Some(i) = self.selected.filter(|i| *i < self.records.len()) {
                    let mut action = 0;
                    {
                        let r = &mut self.records[i];
                        ui.heading(&r.name);
                        ui.label("郵便番号");
                        if ui.text_edit_singleline(&mut r.postal_code).changed() {
                            self.dirty = true;
                        }
                        ui.label("住所");
                        if ui.text_edit_multiline(&mut r.address).changed() {
                            self.dirty = true;
                        }
                        ui.label("氏名");
                        if ui.text_edit_singleline(&mut r.name).changed() {
                            self.dirty = true;
                        }
                        ui.label("敬称");
                        if ui.text_edit_singleline(&mut r.honorific).changed() {
                            self.dirty = true;
                        }
                        for n in 1..=5 {
                            ui.label(format!("連名{n}"));
                            let name = match n {
                                1 => &mut r.joint_name_1,
                                2 => &mut r.joint_name_2,
                                3 => &mut r.joint_name_3,
                                4 => &mut r.joint_name_4,
                                _ => &mut r.joint_name_5,
                            };
                            if ui.text_edit_singleline(name).changed() {
                                self.dirty = true;
                            }
                        }
                        ui.horizontal(|ui| {
                            if r.status == RecordStatus::Archived {
                                if ui.button("復元").clicked() {
                                    action = 1;
                                }
                            } else if ui.button("アーカイブ").clicked() {
                                action = 2;
                            }
                            if ui.button("変更を戻す").clicked() {
                                action = 3;
                            }
                        });
                        if action == 3 {
                            if let Some(old) = self.edit_snapshot.clone() {
                                *r = old;
                                self.dirty = true;
                            }
                        }
                    }
                    if action == 1 {
                        self.restore(i);
                    } else if action == 2 {
                        self.archive(i);
                    }
                } else {
                    ui.label("住所録から宛先を選択してください");
                }
            });
            if !warnings.is_empty() {
                ui.label(format!("レイアウト警告 {}件", warnings.len()));
            }
        });
        let _ = (&self.back_image_path, &self.active_session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actions_update_status_and_counts() {
        let mut a = PostcardApp::default();
        a.add();
        assert_eq!(a.counts(), (1, 1));
        a.set_enabled(0, false);
        assert_eq!(a.counts(), (0, 1));
        a.archive(0);
        a.restore(0);
        assert_eq!(a.records[0].status, RecordStatus::Disabled);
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
