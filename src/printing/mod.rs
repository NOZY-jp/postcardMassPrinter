//! Printer and manual-duplex job planning boundary.
//! Keep platform-specific printing API calls isolated here.

use crate::model::{PostcardRecord, RecordStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrintSide {
    #[default]
    Back,
    Front,
}

impl PrintSide {
    pub fn opposite(self) -> Self {
        match self {
            Self::Front => Self::Back,
            Self::Back => Self::Front,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "宛名面（表）",
            Self::Back => "通信面（裏）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrintMode {
    #[default]
    ManualDuplex,
    FrontOnly,
    BackOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplexSettings {
    pub printer_name: String,
    pub first_side: PrintSide,
    pub reverse_second_pass: bool,
    pub rotate_second_pass_180: bool,
}

impl Default for DuplexSettings {
    fn default() -> Self {
        Self {
            printer_name: "Epson PX-M6011F".to_owned(),
            first_side: PrintSide::Back,
            reverse_second_pass: false,
            rotate_second_pass_180: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintSheet {
    pub sequence: usize,
    pub side: PrintSide,
    pub record: PostcardRecord,
    pub rotated_180: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestPrintSheet {
    pub number: u8,
    pub side: PrintSide,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplexPhase {
    WaitingReload,
    Completed,
}

/// Immutable snapshot of a manual-duplex print job created at job start.
/// Edits made to the address book after starting will not alter either pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplexSession {
    pub settings: DuplexSettings,
    pub mode: PrintMode,
    pub first_pass: Vec<PrintSheet>,
    pub second_pass: Vec<PrintSheet>,
    pub reload_confirmed: bool,
    pub phase: DuplexPhase,
}

pub fn build_pass(
    records: &[PostcardRecord],
    side: PrintSide,
    reverse: bool,
    rotated_180: bool,
) -> Vec<PrintSheet> {
    let mut enabled: Vec<(usize, PostcardRecord)> = records
        .iter()
        .filter(|r| r.status == RecordStatus::Enabled)
        .cloned()
        .enumerate()
        .map(|(i, r)| (i + 1, r))
        .collect();
    if reverse {
        enabled.reverse();
    }
    enabled
        .into_iter()
        .map(|(sequence, record)| PrintSheet {
            sequence,
            side,
            record,
            rotated_180,
        })
        .collect()
}

pub fn start_duplex_session(
    records: &[PostcardRecord],
    settings: &DuplexSettings,
    mode: PrintMode,
) -> DuplexSession {
    let (first_pass, second_pass) = match mode {
        PrintMode::FrontOnly => (build_pass(records, PrintSide::Front, false, false), vec![]),
        PrintMode::BackOnly => (build_pass(records, PrintSide::Back, false, false), vec![]),
        PrintMode::ManualDuplex => {
            let first = build_pass(records, settings.first_side, false, false);
            let second = build_pass(
                records,
                settings.first_side.opposite(),
                settings.reverse_second_pass,
                settings.rotate_second_pass_180,
            );
            (first, second)
        }
    };
    let phase = if second_pass.is_empty() {
        DuplexPhase::Completed
    } else {
        DuplexPhase::WaitingReload
    };
    DuplexSession {
        settings: settings.clone(),
        mode,
        first_pass,
        second_pass,
        reload_confirmed: false,
        phase,
    }
}

impl DuplexSession {
    pub fn confirm_reload(&mut self) {
        self.reload_confirmed = true;
    }

    pub fn take_second_pass(&mut self) -> Result<&[PrintSheet], &'static str> {
        if self.second_pass.is_empty() {
            return Err("第2面の印刷対象はありません");
        }
        if !self.reload_confirmed {
            return Err("用紙の再セット確認が完了していません");
        }
        self.phase = DuplexPhase::Completed;
        Ok(&self.second_pass)
    }

    pub fn reload_instruction(&self) -> String {
        let second = self.settings.first_side.opposite().label();
        let order = if self.settings.reverse_second_pass {
            "逆順"
        } else {
            "通常順"
        };
        let rot = if self.settings.rotate_second_pass_180 {
            "180度回転あり"
        } else {
            "回転なし"
        };
        format!(
            "第1面（{}）の印刷が完了しました。\n{} を上にして再セットしてください。\n第2面設定: {} / {}",
            self.settings.first_side.label(),
            second,
            order,
            rot
        )
    }
}

/// Returns two arrow-marked sheets to verify paper feed order and orientation per printer.
pub fn test_print_sheets(side: PrintSide) -> Vec<TestPrintSheet> {
    vec![
        TestPrintSheet {
            number: 1,
            side,
            label: format!("TEST 1 ({}) ↑ TOP", side.label()),
        },
        TestPrintSheet {
            number: 2,
            side,
            label: format!("TEST 2 ({}) ↑ TOP", side.label()),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_records() -> Vec<PostcardRecord> {
        let mut disabled = PostcardRecord::new("100-0002", "架空県", "対象外");
        disabled.status = RecordStatus::Disabled;
        let mut archived = PostcardRecord::new("100-0003", "架空県", "保存済み");
        archived.status = RecordStatus::Archived;
        vec![
            PostcardRecord::new("001-0001", "架空市1", "A"),
            disabled,
            PostcardRecord::new("002-0002", "架空市2", "B"),
            archived,
            PostcardRecord::new("003-0003", "架空市3", "C"),
        ]
    }

    #[test]
    fn normal_and_reverse_orders_with_rotation() {
        let records = sample_records();
        let settings = DuplexSettings {
            printer_name: "Epson PX-M6011F".into(),
            first_side: PrintSide::Back,
            reverse_second_pass: true,
            rotate_second_pass_180: true,
        };
        let session = start_duplex_session(&records, &settings, PrintMode::ManualDuplex);
        let first_names: Vec<&str> = session
            .first_pass
            .iter()
            .map(|s| s.record.name.as_str())
            .collect();
        let second_names: Vec<&str> = session
            .second_pass
            .iter()
            .map(|s| s.record.name.as_str())
            .collect();
        assert_eq!(first_names, vec!["A", "B", "C"]);
        assert_eq!(second_names, vec!["C", "B", "A"]);
        assert!(session.second_pass.iter().all(|s| s.rotated_180));
        assert!(session.first_pass.iter().all(|s| !s.rotated_180));
    }

    #[test]
    fn second_pass_requires_reload_confirmation() {
        let records = sample_records();
        let mut session = start_duplex_session(
            &records,
            &DuplexSettings::default(),
            PrintMode::ManualDuplex,
        );
        assert!(session.take_second_pass().is_err());
        assert_eq!(session.phase, DuplexPhase::WaitingReload);
        session.confirm_reload();
        assert_eq!(session.take_second_pass().unwrap().len(), 3);
        assert_eq!(session.phase, DuplexPhase::Completed);
    }

    #[test]
    fn snapshot_ignores_subsequent_edits() {
        let mut records = sample_records();
        let session = start_duplex_session(
            &records,
            &DuplexSettings::default(),
            PrintMode::ManualDuplex,
        );
        records.clear();
        assert_eq!(session.first_pass.len(), 3);
        assert_eq!(session.second_pass.len(), 3);
    }

    #[test]
    fn test_print_produces_two_numbered_sheets() {
        let sheets = test_print_sheets(PrintSide::Front);
        assert_eq!(sheets.len(), 2);
        assert_eq!(sheets[0].number, 1);
        assert_eq!(sheets[1].number, 2);
        assert!(sheets[0].label.contains("↑"));
    }
}
