fn main() -> eframe::Result {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "はがき印刷",
        options,
        Box::new(|_cc| Ok(Box::new(postcard_mass_printer::app::PostcardApp::default()))),
    )
}
