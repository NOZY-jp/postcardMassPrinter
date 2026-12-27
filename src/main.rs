fn main() -> eframe::Result {
    let csv_path = std::env::args().skip_while(|arg| arg != "--csv").nth(1);
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "はがき印刷",
        options,
        Box::new(move |cc| {
            Ok(Box::new(postcard_mass_printer::app::PostcardApp::new(
                cc,
                csv_path.clone(),
            )))
        }),
    )
}
