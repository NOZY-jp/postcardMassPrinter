fn startup_csv_arg<I>(args: I) -> Option<String>
where
    I: IntoIterator<Item = String>,
{
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--csv" {
            return args.next();
        }
    }
    None
}

fn main() -> eframe::Result {
    let csv_path = startup_csv_arg(std::env::args().skip(1));
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "はがき印刷",
        options,
        Box::new(move |cc| {
            let mut app = postcard_mass_printer::app::PostcardApp::new(cc);
            if let Some(path) = &csv_path {
                app.load_startup_csv(path);
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::startup_csv_arg;

    #[test]
    fn parses_csv_argument() {
        assert_eq!(
            startup_csv_arg(["--csv".into(), "sample.csv".into()]),
            Some("sample.csv".into())
        );
        assert_eq!(startup_csv_arg(["--other".into()]), None);
        assert_eq!(startup_csv_arg(["--csv".into()]), None);
    }
}
