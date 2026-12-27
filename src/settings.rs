use crate::layout::SenderInfo;
use crate::printing::{DuplexSettings, PrintSide};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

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

/// Returns candidate Japanese font family names, prioritizing fonts present on Windows.
pub fn available_japanese_fonts() -> Vec<String> {
    let fonts_dir = Path::new(r"C:\Windows\Fonts");
    let mut found: Vec<String> = FONT_CANDIDATES
        .iter()
        .filter(|(_, file)| fonts_dir.join(file).exists())
        .map(|(name, _)| (*name).to_owned())
        .collect();
    if found.is_empty() {
        found = FONT_CANDIDATES
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect();
    }
    found
}

pub fn font_path_for_name(name: &str) -> Option<PathBuf> {
    let fonts_dir = Path::new(r"C:\Windows\Fonts");
    FONT_CANDIDATES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, file)| fonts_dir.join(file))
        .filter(|p| p.exists())
}

/// Loads the requested Japanese font (falling back to any installed candidate)
/// and installs it into the egui context so Japanese UI text never renders as tofu boxes.
pub fn install_egui_japanese_font(
    ctx: &egui::Context,
    preferred_name: &str,
) -> Result<String, String> {
    let fonts_dir = Path::new(r"C:\Windows\Fonts");
    let mut search_order: Vec<(String, PathBuf)> = Vec::new();
    if let Some(preferred_path) = font_path_for_name(preferred_name) {
        search_order.push((preferred_name.to_owned(), preferred_path));
    }
    for (name, file) in FONT_CANDIDATES {
        let p = fonts_dir.join(file);
        if p.exists() && *name != preferred_name {
            search_order.push(((*name).to_owned(), p));
        }
    }
    let Some((loaded_name, path)) = search_order.into_iter().next() else {
        return Err("日本語フォントが C:\\Windows\\Fonts に見つかりませんでした".to_owned());
    };
    let bytes =
        fs::read(&path).map_err(|e| format!("フォント読込失敗 ({}): {e}", path.display()))?;
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("japanese".to_owned(), egui::FontData::from_owned(bytes));
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        list.insert(0, "japanese".to_owned());
    }
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        list.insert(0, "japanese".to_owned());
    }
    ctx.set_fonts(fonts);
    Ok(loaded_name)
}

fn escape_toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_toml_string(raw: &str) -> String {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(trimmed);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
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
        let mut settings = Self::default();
        let mut section = "";
        for line in input.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = &line[1..line.len() - 1];
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim();
                let val = unescape_toml_string(value);
                match (section, key) {
                    ("", "selected_font" | "print_font") => settings.print_font = val,
                    ("", "ui_font") => settings.ui_font = val,
                    ("sender", "postal_code") => settings.sender.postal_code = val,
                    ("sender", "address") => settings.sender.address = val,
                    ("sender", "name") => settings.sender.name = val,
                    ("duplex", "printer_name") => settings.duplex.printer_name = val,
                    ("duplex", "first_side") => {
                        settings.duplex.first_side = if val == "Front" {
                            PrintSide::Front
                        } else {
                            PrintSide::Back
                        };
                    }
                    ("duplex", "reverse_second_pass") => {
                        settings.duplex.reverse_second_pass = value.trim() == "true";
                    }
                    ("duplex", "rotate_second_pass_180") => {
                        settings.duplex.rotate_second_pass_180 = value.trim() == "true";
                    }
                    _ => {}
                }
            }
        }
        settings
    }

    pub fn save_toml(&self, path: impl AsRef<Path>) -> io::Result<()> {
        fs::write(path, self.to_toml())
    }

    pub fn load_toml(path: impl AsRef<Path>) -> io::Result<Self> {
        let content = fs::read_to_string(path)?;
        Ok(Self::from_toml(&content))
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
    fn font_list_is_non_empty() {
        assert!(!available_japanese_fonts().is_empty());
    }
}
