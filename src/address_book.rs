use crate::model::PostcardRecord;
use encoding_rs::SHIFT_JIS;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowError {
    pub row: usize,
    pub message: String,
}

pub fn read_csv(path: impl AsRef<Path>) -> Result<Vec<PostcardRecord>, Vec<RowError>> {
    let bytes = fs::read(path).map_err(|e| {
        vec![RowError {
            row: 0,
            message: e.to_string(),
        }]
    })?;
    let decoded = if bytes.starts_with(&[0xef, 0xbb, 0xbf]) || std::str::from_utf8(&bytes).is_ok() {
        String::from_utf8_lossy(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes))
            .into_owned()
    } else {
        SHIFT_JIS.decode(&bytes).0.into_owned()
    };

    let mut rdr = csv::Reader::from_reader(decoded.as_bytes());
    let headers = rdr
        .headers()
        .map_err(|e| {
            vec![RowError {
                row: 1,
                message: e.to_string(),
            }]
        })?
        .clone();
    let has_honorific = headers.iter().any(|h| h == "honorific");

    let mut records = Vec::new();
    let mut errors = Vec::new();
    for (i, item) in rdr.deserialize::<PostcardRecord>().enumerate() {
        let row = i + 2;
        match item {
            Ok(mut record) => {
                if !has_honorific {
                    record.honorific = "様".into();
                }
                match record.validate() {
                    Ok(()) => records.push(record),
                    Err(message) => errors.push(RowError { row, message }),
                }
            }
            Err(e) => errors.push(RowError {
                row,
                message: e.to_string(),
            }),
        }
    }

    if errors.is_empty() {
        Ok(records)
    } else {
        Err(errors)
    }
}

pub fn write_csv_safe(path: impl AsRef<Path>, records: &[PostcardRecord]) -> io::Result<()> {
    let path = path.as_ref();
    let tmp = path.with_extension("csv.tmp");
    let backup = path.with_extension("csv.bak");

    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(Vec::new());
    for record in records {
        record
            .validate()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        writer.serialize(record).map_err(io::Error::other)?;
    }

    let mut data = vec![0xef, 0xbb, 0xbf];
    data.extend(writer.into_inner().map_err(|e| e.into_error())?);

    let mut file = fs::File::create(&tmp)?;
    file.write_all(&data)?;
    file.sync_all()?;
    drop(file);

    if path.exists() {
        fs::copy(path, &backup)?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RecordStatus;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("postcard-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_preserves_zip_bom_crlf_and_backup() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("book.csv");
        let mut first = PostcardRecord {
            postal_code: "012-3456".into(),
            address: "架空県架空市1-2-3".into(),
            name: "架空花子".into(),
            honorific: "".into(),
            status: RecordStatus::Enabled,
            ..PostcardRecord::new("", "", "")
        };
        first.joint_name_1 = "架空次郎".into();
        first.joint_honorific_1 = "殿".into();
        write_csv_safe(&path, std::slice::from_ref(&first)).unwrap();

        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(&[0xef, 0xbb, 0xbf]));
        assert!(bytes.windows(2).any(|w| w == b"\r\n"));
        assert_eq!(read_csv(&path).unwrap(), vec![first.clone()]);

        let mut second = first.clone();
        second.status = RecordStatus::Archived;
        write_csv_safe(&path, std::slice::from_ref(&second)).unwrap();
        assert!(path.with_extension("csv.bak").exists());
        assert_eq!(read_csv(&path).unwrap(), vec![second]);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn reads_legacy_five_column_csv_and_writes_joint_columns() {
        let dir = temp_dir("legacy");
        let path = dir.join("legacy.csv");
        fs::write(
            &path,
            "postal_code,address,name,honorific,status\n001-0001,架空県,架空花子,様,Enabled\n",
        )
        .unwrap();
        let mut record = read_csv(&path).unwrap().remove(0);
        assert!(record.joint_name_1.is_empty());
        assert!(record.joint_honorific_1.is_empty());
        record.joint_name_1 = "架空次郎".into();
        record.joint_honorific_1 = "殿".into();
        write_csv_safe(&path, &[record.clone()]).unwrap();
        let content = fs::read_to_string(&path).unwrap();
        for field in [
            "joint_name_1",
            "joint_name_5",
            "joint_honorific_1",
            "joint_honorific_5",
        ] {
            assert!(content.contains(field));
        }
        assert_eq!(read_csv(&path).unwrap(), vec![record]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn reads_shift_jis_and_backfills_missing_honorific() {
        let dir = temp_dir("sjis");
        let path = dir.join("sjis.csv");
        let raw = "postal_code,address,name,status\r\n001-0001,北海道架空市,架空太郎,Enabled\r\n";
        let (encoded, _, had_errors) = SHIFT_JIS.encode(raw);
        assert!(!had_errors);
        fs::write(&path, encoded).unwrap();

        let records = read_csv(&path).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].postal_code, "001-0001");
        assert_eq!(records[0].honorific, "様");
        assert_eq!(records[0].status, RecordStatus::Enabled);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn reports_row_error_for_invalid_status() {
        let dir = temp_dir("invalid");
        let path = dir.join("invalid.csv");
        let raw = "postal_code,address,name,honorific,status\n100-0001,架空都,架空株式会社,御中,InvalidValue\n";
        fs::write(&path, raw).unwrap();

        let errors = read_csv(&path).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].row, 2);

        let _ = fs::remove_dir_all(dir);
    }
}
