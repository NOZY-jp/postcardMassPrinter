use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RecordStatus {
    #[default]
    Enabled,
    Disabled,
    Archived,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostcardRecord {
    pub postal_code: String,
    pub address: String,
    pub name: String,
    #[serde(default = "default_honorific")]
    pub honorific: String,
    #[serde(default)]
    pub status: RecordStatus,
    #[serde(default)]
    pub joint_name_1: String,
    #[serde(default)]
    pub joint_name_2: String,
    #[serde(default)]
    pub joint_name_3: String,
    #[serde(default)]
    pub joint_name_4: String,
    #[serde(default)]
    pub joint_name_5: String,
    #[serde(default)]
    pub joint_honorific_1: String,
    #[serde(default)]
    pub joint_honorific_2: String,
    #[serde(default)]
    pub joint_honorific_3: String,
    #[serde(default)]
    pub joint_honorific_4: String,
    #[serde(default)]
    pub joint_honorific_5: String,
}

fn default_honorific() -> String {
    "様".to_owned()
}

impl PostcardRecord {
    pub fn new(
        postal_code: impl Into<String>,
        address: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            postal_code: postal_code.into(),
            address: address.into(),
            name: name.into(),
            honorific: default_honorific(),
            status: RecordStatus::Enabled,
            joint_name_1: String::new(),
            joint_name_2: String::new(),
            joint_name_3: String::new(),
            joint_name_4: String::new(),
            joint_name_5: String::new(),
            joint_honorific_1: String::new(),
            joint_honorific_2: String::new(),
            joint_honorific_3: String::new(),
            joint_honorific_4: String::new(),
            joint_honorific_5: String::new(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.postal_code.trim().is_empty() {
            return Err("postal_code is required".into());
        }
        if self.address.trim().is_empty() {
            return Err("address is required".into());
        }
        if self.name.trim().is_empty() {
            return Err("name is required".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_honorific_but_keeps_explicit_empty() {
        let missing_csv = "postal_code,address,name\n001-0001,架空県架空市,架空太郎\n";
        let mut rdr = csv::Reader::from_reader(missing_csv.as_bytes());
        let missing: PostcardRecord = rdr.deserialize().next().unwrap().unwrap();
        assert_eq!(missing.honorific, "様");
        assert_eq!(missing.postal_code, "001-0001");
        assert_eq!(missing.status, RecordStatus::Enabled);

        let empty_csv =
            "postal_code,address,name,honorific,status\n001-0001,架空県架空市,架空太郎,,Disabled\n";
        let mut rdr = csv::Reader::from_reader(empty_csv.as_bytes());
        let empty: PostcardRecord = rdr.deserialize().next().unwrap().unwrap();
        assert!(empty.honorific.is_empty());
        assert_eq!(empty.status, RecordStatus::Disabled);
    }
}
