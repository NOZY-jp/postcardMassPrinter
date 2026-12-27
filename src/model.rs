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
    pub id: String,
    pub name: String,
    pub postal_code: String,
    pub address: String,
    #[serde(default = "default_honorific")]
    pub honorific: String,
    #[serde(default)]
    pub status: RecordStatus,
}

fn default_honorific() -> String { "様".to_owned() }

impl PostcardRecord {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() { return Err("id is required".into()); }
        if self.name.trim().is_empty() { return Err("name is required".into()); }
        if self.postal_code.trim().is_empty() { return Err("postal_code is required".into()); }
        if self.address.trim().is_empty() { return Err("address is required".into()); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_honorific_but_keeps_explicit_empty() {
        let missing: PostcardRecord = serde_json::from_str(r#"{"id":"x","name":"架空","postal_code":"0123456","address":"架空町"}"#).unwrap();
        assert_eq!(missing.honorific, "様");
        let empty: PostcardRecord = serde_json::from_str(r#"{"id":"x","name":"架空","postal_code":"0123456","address":"架空町","honorific":""}"#).unwrap();
        assert!(empty.honorific.is_empty());
        assert_eq!(missing.postal_code, "0123456");
    }
}
