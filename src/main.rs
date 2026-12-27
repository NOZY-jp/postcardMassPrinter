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
    let csv = startup_csv_arg(std::env::args().skip(1));
    let opts = eframe::NativeOptions::default();
    eframe::run_native(
        "はがき印刷",
        opts,
        Box::new(move |cc| {
            Ok(Box::new(postcard_mass_printer::app::PostcardApp::new(
                cc,
                csv.clone(),
            )))
        }),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_csv_argument() {
        assert_eq!(
            startup_csv_arg(["--csv".into(), "x.csv".into()]),
            Some("x.csv".into())
        );
        assert_eq!(startup_csv_arg(["--other".into()]), None);
        assert_eq!(startup_csv_arg(["--csv".into()]), None);
    }
}
