use crate::model::PostcardRecord;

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
}

pub fn split_postal_code(code: &str) -> Vec<char> {
    code.chars()
        .filter(|c| c.is_ascii_digit())
        .take(7)
        .collect()
}
fn vertical_columns(text: &str, start_x: f32, y: f32, step: f32, font: f32) -> Vec<TextColumn> {
    text.split('\n')
        .filter(|s| !s.is_empty())
        .enumerate()
        .map(|(i, s)| TextColumn {
            x: start_x - i as f32 * step,
            y,
            text: s.to_owned(),
            font_mm: font,
        })
        .collect()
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
    let address_columns = vertical_columns(&record.address, 89.0, 27.0, 5.5, 3.6);
    let recipient = vertical_columns(
        &format!("{}{}", record.name, record.honorific),
        58.0,
        43.0,
        7.0,
        5.0,
    );
    let mut from = Vec::new();
    if !sender.is_empty() {
        if !sender.postal_code.trim().is_empty() {
            from.push(TextColumn {
                x: 25.0,
                y: 92.0,
                text: format!("〒{}", sender.postal_code.trim()),
                font_mm: 2.4,
            });
        }
        from.extend(vertical_columns(&sender.address, 25.0, 98.0, 4.0, 2.6));
        from.extend(vertical_columns(&sender.name, 13.0, 119.0, 4.0, 2.8));
    }
    Layout {
        postal_boxes,
        address_columns,
        recipient,
        sender: from,
        forbidden,
    }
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
}
