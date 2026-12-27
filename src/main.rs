fn main() -> eframe::Result {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "はがき印刷",
        options,
        Box::new(|cc| Ok(Box::new(postcard_mass_printer::app::PostcardApp::new(cc)))),
    )
}
