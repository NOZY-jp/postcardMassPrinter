use crate::model::{PostcardRecord, RecordStatus};

pub const WIDTH_MM: f32 = 100.0;
pub const HEIGHT_MM: f32 = 148.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectMm {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SenderInfo {
    pub postal_code: String,
    pub address: String,
    pub name: String,
}

impl SenderInfo {
    pub fn is_empty(&self) -> bool {
        self.postal_code.trim().is_empty()
            && self.address.trim().is_empty()
            && self.name.trim().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextColumn {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub font_mm: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub postal_boxes: Vec<RectMm>,
    pub address_columns: Vec<TextColumn>,
    pub recipient: Vec<TextColumn>,
    pub sender: Vec<TextColumn>,
    pub forbidden: Vec<RectMm>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutWarning {
    pub index: usize,
    pub name: String,
    pub message: String,
}

pub fn split_postal_code(code: &str) -> Vec<char> {
    code.chars()
        .filter(|c| c.is_ascii_digit())
        .take(7)
        .collect()
}

struct FitConfig {
    start_x: f32,
    y: f32,
    base_step: f32,
    min_step: f32,
    base_font: f32,
    min_font: f32,
    max_height: f32,
    max_width: f32,
}

fn wrap_columns(text: &str, font_mm: f32, max_height: f32) -> Vec<String> {
    let mut columns = Vec::new();
    let per_col = (max_height / font_mm).floor().max(1.0) as usize;
    for line in text.split('\n') {
        if line.is_empty() {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        for chunk in chars.chunks(per_col) {
            columns.push(chunk.iter().collect());
        }
    }
    columns
}

/// Fits vertical text into the given box in priority order:
/// 1) Respect manual line breaks & wrap
/// 2) Tighten column spacing
/// 3) Shrink font size down to `min_font`
/// 4) Warn if still overflowing, never silently truncating text.
fn fit_vertical_block(text: &str, cfg: &FitConfig) -> (Vec<TextColumn>, bool) {
    if text.trim().is_empty() {
        return (Vec::new(), false);
    }

    let mut font = cfg.base_font;
    while font >= cfg.min_font - 0.001_f32 {
        let lines = wrap_columns(text, font, cfg.max_height);
        let max_cols_base = ((cfg.max_width / cfg.base_step).floor() as usize).max(1);
        let step = if lines.len() <= max_cols_base {
            cfg.base_step
        } else {
            let needed_step = cfg.max_width / lines.len().max(1) as f32;
            needed_step.max(cfg.min_step)
        };
        let fits_width = (lines.len().saturating_sub(1) as f32) * step + font <= cfg.max_width;
        if fits_width {
            let cols = lines
                .into_iter()
                .enumerate()
                .map(|(i, s)| TextColumn {
                    x: cfg.start_x - i as f32 * step,
                    y: cfg.y,
                    text: s,
                    font_mm: font,
                })
                .collect();
            return (cols, false);
        }
        font -= 0.2_f32;
    }

    // Fallback at minimum font size: keep every character and report overflow.
    let font = cfg.min_font;
    let lines = wrap_columns(text, font, cfg.max_height);
    let step = cfg.min_step.min(cfg.max_width / lines.len().max(1) as f32);
    let cols = lines
        .into_iter()
        .enumerate()
        .map(|(i, s)| TextColumn {
            x: cfg.start_x - i as f32 * step,
            y: cfg.y,
            text: s,
            font_mm: font,
        })
        .collect();
    (cols, true)
}

pub fn calculate(record: &PostcardRecord, sender: &SenderInfo) -> Layout {
    let postal_boxes = (0..7)
        .map(|i| RectMm {
            x: 62.0 + i as f32 * 4.3,
            y: 9.0,
            width: 3.6,
            height: 5.0,
        })
        .collect();
    let forbidden = vec![
        RectMm {
            x: 5.0,
            y: 5.0,
            width: 20.0,
            height: 26.0,
        },
        RectMm {
            x: 60.0,
            y: 7.0,
            width: 35.0,
            height: 10.0,
        },
    ];

    let (address_columns, address_overflow) = fit_vertical_block(
        &record.address,
        &FitConfig {
            start_x: 89.0,
            y: 27.0,
            base_step: 5.5,
            min_step: 3.0,
            base_font: 3.6,
            min_font: 2.2,
            max_height: 112.0,
            max_width: 29.0,
        },
    );

    let mut recipient = Vec::new();
    let mut name_overflow = false;
    let names = [
        (&record.name, &record.honorific),
        (&record.joint_name_1, &record.joint_honorific_1),
        (&record.joint_name_2, &record.joint_honorific_2),
        (&record.joint_name_3, &record.joint_honorific_3),
        (&record.joint_name_4, &record.joint_honorific_4),
        (&record.joint_name_5, &record.joint_honorific_5),
    ];
    for (idx, (name, honorific)) in names.iter().enumerate() {
        if name.trim().is_empty() {
            continue;
        }
        let text = format!("{}{}", name, honorific);
        let (mut columns, overflow) = fit_vertical_block(
            &text,
            &FitConfig {
                start_x: 58.0,
                y: 43.0,
                base_step: 4.6,
                min_step: 2.4,
                base_font: 4.5,
                min_font: 2.2,
                max_height: 88.0,
                max_width: 25.0,
            },
        );
        for col in &mut columns {
            col.x -= idx as f32 * 4.6;
        }
        name_overflow |= overflow || text.chars().count() > 40;
        recipient.extend(columns);
    }
    name_overflow |= recipient
        .iter()
        .map(|c| c.x)
        .reduce(f32::min)
        .is_some_and(|x| x < 30.0);
    if let (Some(left), Some(right)) = (
        recipient.iter().map(|c| c.x).reduce(f32::min),
        recipient.iter().map(|c| c.x).reduce(f32::max),
    ) {
        name_overflow |= right - left + 5.0 > 28.0;
    }

    let mut from = Vec::new();
    let mut sender_overflow = false;
    if !sender.is_empty() {
        if !sender.postal_code.trim().is_empty() {
            from.push(TextColumn {
                x: 25.0,
                y: 92.0,
                text: format!("〒{}", sender.postal_code.trim()),
                font_mm: 2.4,
            });
        }
        let (sender_addr, addr_over) = fit_vertical_block(
            &sender.address,
            &FitConfig {
                start_x: 25.0,
                y: 98.0,
                base_step: 4.0,
                min_step: 2.5,
                base_font: 2.6,
                min_font: 1.8,
                max_height: 42.0,
                max_width: 12.0,
            },
        );
        let (sender_name, name_over) = fit_vertical_block(
            &sender.name,
            &FitConfig {
                start_x: 13.0,
                y: 119.0,
                base_step: 4.0,
                min_step: 2.5,
                base_font: 2.8,
                min_font: 1.8,
                max_height: 25.0,
                max_width: 10.0,
            },
        );
        sender_overflow = addr_over || name_over;
        from.extend(sender_addr);
        from.extend(sender_name);
    }

    let mut warnings = Vec::new();
    if address_overflow {
        warnings.push("住所が印刷可能領域を超えています".to_owned());
    }
    if name_overflow {
        warnings.push("氏名が印刷可能領域を超えています".to_owned());
    }
    if sender_overflow {
        warnings.push("差出人欄が印刷可能領域を超えています".to_owned());
    }

    Layout {
        postal_boxes,
        address_columns,
        recipient,
        sender: from,
        forbidden,
        warnings,
    }
}

pub fn check_all_enabled(records: &[PostcardRecord], sender: &SenderInfo) -> Vec<LayoutWarning> {
    let mut all = Vec::new();
    for (index, record) in records.iter().enumerate() {
        if record.status != RecordStatus::Enabled {
            continue;
        }
        let layout = calculate(record, sender);
        for message in layout.warnings {
            all.push(LayoutWarning {
                index,
                name: record.name.clone(),
                message,
            });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> PostcardRecord {
        PostcardRecord::new("123-4567", "架空市\n架空町", "架空太郎")
    }

    #[test]
    fn coordinates_are_on_card() {
        let l = calculate(&record(), &SenderInfo::default());
        for c in l.address_columns.iter().chain(&l.recipient) {
            assert!((0.0..WIDTH_MM).contains(&c.x));
            assert!((0.0..HEIGHT_MM).contains(&c.y));
        }
    }

    #[test]
    fn empty_sender_draws_nothing() {
        assert!(calculate(&record(), &SenderInfo::default())
            .sender
            .is_empty());
    }

    #[test]
    fn postal_code_splits_digits() {
        assert_eq!(
            split_postal_code("123-4567"),
            vec!['1', '2', '3', '4', '5', '6', '7']
        );
    }

    #[test]
    fn text_columns_avoid_forbidden_areas() {
        let sender = SenderInfo {
            postal_code: "001-0001".into(),
            address: "差出県差出市".into(),
            name: "差出花子".into(),
        };
        let l = calculate(&record(), &sender);
        for c in l
            .address_columns
            .iter()
            .chain(&l.recipient)
            .chain(&l.sender)
        {
            for f in &l.forbidden {
                let outside = c.x >= f.x + f.width
                    || c.x + c.font_mm <= f.x
                    || c.y >= f.y + f.height
                    || c.y + c.font_mm <= f.y;
                assert!(
                    outside,
                    "column {:?} overlaps forbidden area {:?}",
                    c.text, f
                );
            }
        }
    }

    #[test]
    fn long_address_shrinks_without_truncating() {
        let long_addr = "架空県架空市架空町一丁目二番地三号\n".repeat(4);
        let rec = PostcardRecord::new("100-0001", long_addr.trim_end(), "架空太郎");
        let l = calculate(&rec, &SenderInfo::default());
        let joined: String = l.address_columns.iter().map(|c| c.text.as_str()).collect();
        let expected: String = long_addr.chars().filter(|c| *c != '\n').collect();
        assert_eq!(joined, expected);
    }

    #[test]
    fn extreme_name_warns_without_truncating() {
        let long_name = "架空とても長い名前".repeat(25);
        let rec = PostcardRecord::new("100-0001", "架空市", &long_name);
        let l = calculate(&rec, &SenderInfo::default());
        assert!(l.warnings.iter().any(|w| w.contains("氏名")));
        let joined: String = l.recipient.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(joined, format!("{long_name}様"));
    }

    #[test]
    fn check_all_enabled_ignores_disabled_and_archived() {
        let long_name = "架空超長".repeat(60);
        let mut disabled = PostcardRecord::new("100-0001", "架空市", &long_name);
        disabled.status = RecordStatus::Disabled;
        let mut archived = PostcardRecord::new("100-0001", "架空市", &long_name);
        archived.status = RecordStatus::Archived;
        let enabled = PostcardRecord::new("100-0001", "架空市", &long_name);

        let warnings = check_all_enabled(&[disabled, archived, enabled], &SenderInfo::default());
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].index, 2);
    }
}
