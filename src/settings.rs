use crate::layout::SenderInfo;
use crate::printing::{DuplexSettings, PrintSide};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontEntry {
    pub label: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSettings {
    pub ui_font: String,
    pub print_font: String,
    pub sender: SenderInfo,
    pub duplex: DuplexSettings,
}

const FONT_CANDIDATES: &[(&str, &str)] = &[
    ("Yu Gothic", "YuGothR.ttc"),
    ("Yu Mincho", "yumin.ttf"),
    ("Meiryo", "meiryo.ttc"),
    ("MS Gothic", "msgothic.ttc"),
    ("MS Mincho", "msmincho.ttc"),
    ("BIZ UDGothic", "BIZ-UDGothicR.ttc"),
    ("BIZ UDMincho", "BIZ-UDMinchoM.ttc"),
];

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            ui_font: "Yu Gothic".to_owned(),
            print_font: "Yu Mincho".to_owned(),
            sender: SenderInfo::default(),
            duplex: DuplexSettings::default(),
        }
    }
}
pub fn default_settings_path() -> PathBuf {
    PathBuf::from("postcard_settings.toml")
}

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from(r"C:\Windows\Fonts")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Microsoft/Windows/Fonts"));
    }
    dirs
}
fn enumerate(dirs: &[PathBuf]) -> Vec<FontEntry> {
    let mut entries = Vec::new();
    for dir in dirs {
        if let Ok(items) = fs::read_dir(dir) {
            for item in items.flatten() {
                let path = item.path();
                if path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    ["ttf", "otf", "ttc"]
                        .iter()
                        .any(|x| e.eq_ignore_ascii_case(x))
                }) {
                    let filename = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let label = FONT_CANDIDATES
                        .iter()
                        .find(|(_, f)| f.eq_ignore_ascii_case(&filename))
                        .map(|(n, _)| (*n).to_owned())
                        .unwrap_or_else(|| filename.clone());
                    if !entries
                        .iter()
                        .any(|e: &FontEntry| e.path == path || e.label.eq_ignore_ascii_case(&label))
                    {
                        entries.push(FontEntry { label, path });
                    }
                }
            }
        }
    }
    entries.sort_by_key(|e| e.label.to_lowercase());
    entries
}
pub fn available_japanese_fonts() -> Vec<String> {
    enumerate(&font_dirs())
        .into_iter()
        .map(|e| e.label)
        .collect()
}
pub fn font_path_for_name(name: &str) -> Option<PathBuf> {
    let entries = enumerate(&font_dirs());
    entries
        .iter()
        .find(|e| {
            e.label.eq_ignore_ascii_case(name)
                || e.path.to_string_lossy().eq_ignore_ascii_case(name)
                || e.path
                    .file_name()
                    .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name))
        })
        .map(|e| e.path.clone())
        .or_else(|| {
            FONT_CANDIDATES
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .and_then(|(_, f)| {
                    entries
                        .iter()
                        .find(|e| {
                            e.path
                                .file_name()
                                .is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(f))
                        })
                        .map(|e| e.path.clone())
                })
        })
}
pub fn install_egui_japanese_font(
    ctx: &egui::Context,
    preferred_name: &str,
) -> Result<String, String> {
    let path = font_path_for_name(preferred_name)
        .or_else(|| {
            FONT_CANDIDATES
                .iter()
                .find_map(|(_, f)| font_dirs().iter().map(|d| d.join(f)).find(|p| p.exists()))
        })
        .ok_or_else(|| "日本語フォントが見つかりませんでした".to_owned())?;
    let loaded_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let bytes =
        fs::read(&path).map_err(|e| format!("フォント読込失敗 ({}): {e}", path.display()))?;
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("japanese".into(), egui::FontData::from_owned(bytes));
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&family) {
            list.insert(0, "japanese".into());
        }
    }
    ctx.set_fonts(fonts);
    Ok(loaded_name)
}
fn escape_toml_string(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}
fn unescape_toml_string(raw: &str) -> String {
    let inner = raw
        .trim()
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(raw.trim());
    let mut out = String::new();
    let mut c = inner.chars();
    while let Some(x) = c.next() {
        if x == '\\' {
            match c.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(y) => out.push(y),
                None => out.push('\\'),
            }
        } else {
            out.push(x)
        }
    }
    out
}
impl AppSettings {
    pub fn to_toml(&self) -> String {
        let first_side = match self.duplex.first_side {
            PrintSide::Front => "Front",
            PrintSide::Back => "Back",
        };
        format!(
            "ui_font = \"{}\"\nprint_font = \"{}\"\n\n[sender]\npostal_code = \"{}\"\naddress = \"{}\"\nname = \"{}\"\n\n[duplex]\nprinter_name = \"{}\"\nfirst_side = \"{}\"\nreverse_second_pass = {}\nrotate_second_pass_180 = {}\n",
            escape_toml_string(&self.ui_font), escape_toml_string(&self.print_font),
            escape_toml_string(&self.sender.postal_code),
            escape_toml_string(&self.sender.address),
            escape_toml_string(&self.sender.name),
            escape_toml_string(&self.duplex.printer_name),
            first_side,
            self.duplex.reverse_second_pass,
            self.duplex.rotate_second_pass_180,
        )
    }
    pub fn from_toml(input: &str) -> Self {
        let mut s = Self::default();
        let mut section = "";
        for line in input.lines() {
            let l = line.trim();
            if l.starts_with('[') && l.ends_with(']') {
                section = &l[1..l.len() - 1];
                continue;
            }
            if let Some((key, value)) = l.split_once('=') {
                let key = key.trim();
                let val = unescape_toml_string(value);
                match (section, key) {
                    ("", "selected_font" | "print_font") => s.print_font = val,
                    ("", "ui_font") => s.ui_font = val,
                    ("sender", "postal_code") => s.sender.postal_code = val,
                    ("sender", "address") => s.sender.address = val,
                    ("sender", "name") => s.sender.name = val,
                    ("duplex", "printer_name") => s.duplex.printer_name = val,
                    ("duplex", "first_side") => {
                        s.duplex.first_side = if val == "Front" {
                            PrintSide::Front
                        } else {
                            PrintSide::Back
                        }
                    }
                    ("duplex", "reverse_second_pass") => {
                        s.duplex.reverse_second_pass = value.trim() == "true"
                    }
                    ("duplex", "rotate_second_pass_180") => {
                        s.duplex.rotate_second_pass_180 = value.trim() == "true"
                    }
                    _ => (),
                }
            }
        }
        s
    }
    pub fn save_toml(&self, p: impl AsRef<Path>) -> io::Result<()> {
        fs::write(p, self.to_toml())
    }
    pub fn load_toml(p: impl AsRef<Path>) -> io::Result<Self> {
        Ok(Self::from_toml(&fs::read_to_string(p)?))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toml_round_trip_preserves_font_sender_and_duplex() {
        let original = AppSettings {
            ui_font: "Yu Gothic".to_owned(),
            print_font: "BIZ UDMincho".to_owned(),
            sender: SenderInfo {
                postal_code: "001-0001".to_owned(),
                address: "架空県架空市\nテストビル2F".to_owned(),
                name: "架空 \"太郎\"".to_owned(),
            },
            duplex: DuplexSettings {
                printer_name: "Epson PX-M6011F".to_owned(),
                first_side: PrintSide::Front,
                reverse_second_pass: true,
                rotate_second_pass_180: true,
            },
        };
        let encoded = original.to_toml();
        let decoded = AppSettings::from_toml(&encoded);
        assert_eq!(decoded, original);
    }
    #[test]
    fn resolves_missing_to_existing_candidate() {
        assert!(font_path_for_name("__missing_font__").is_none());
    }
    #[test]
    fn toml_round_trip() {
        let x = AppSettings {
            print_font: "font path\\\\name.otf".into(),
            ..AppSettings::default()
        };
        assert_eq!(AppSettings::from_toml(&x.to_toml()), x);
    }
}
