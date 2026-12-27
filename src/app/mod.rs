#[derive(Default)]
pub struct PostcardApp;

impl eframe::App for PostcardApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(context, |ui| {
            ui.heading("はがき印刷");
            ui.label("住所録と印刷プレビューの準備を進めています。");
        });
    }
}
