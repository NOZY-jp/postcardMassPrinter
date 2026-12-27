use crate::model::PostcardRecord;
use encoding_rs::SHIFT_JIS;
use std::{fs, io::{self, Write}, path::Path};

#[derive(Debug)]
pub struct RowError { pub row: usize, pub message: String }

pub fn read_csv(path: impl AsRef<Path>) -> Result<Vec<PostcardRecord>, Vec<RowError>> {
    let bytes = fs::read(path).map_err(|e| vec![RowError { row: 0, message: e.to_string() }])?;
    let decoded = if bytes.starts_with(&[0xef, 0xbb, 0xbf]) || std::str::from_utf8(&bytes).is_ok() {
        String::from_utf8_lossy(bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&bytes)).into_owned()
    } else { SHIFT_JIS.decode(&bytes).0.into_owned() };
    let mut rdr = csv::Reader::from_reader(decoded.as_bytes());
    let headers = rdr.headers().map_err(|e| vec![RowError { row: 1, message: e.to_string() }])?.clone();
    let has_honorific = headers.iter().any(|h| h == "honorific");
    let mut records = Vec::new(); let mut errors = Vec::new();
    for (i, item) in rdr.deserialize::<PostcardRecord>().enumerate() {
        match item { Ok(mut r) => { if !has_honorific { r.honorific = "様".into(); } match r.validate() { Ok(()) => records.push(r), Err(e) => errors.push(RowError { row: i+2, message: e }) } }, Err(e) => errors.push(RowError { row: i+2, message: e.to_string() }) }
    }
    if errors.is_empty() { Ok(records) } else { Err(errors) }
}

pub fn write_csv_safe(path: impl AsRef<Path>, records: &[PostcardRecord]) -> io::Result<()> {
    let path = path.as_ref(); let tmp = path.with_extension("csv.tmp"); let backup = path.with_extension("csv.bak");
    let mut w = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(Vec::new());
    for r in records { r.validate().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?; w.serialize(r).map_err(io::Error::other)?; }
    let mut data = vec![0xef,0xbb,0xbf]; data.extend(w.into_inner().map_err(|e| e.into_error())?);
    let mut f = fs::File::create(&tmp)?; f.write_all(&data)?; f.sync_all()?; drop(f);
    if path.exists() { fs::copy(path, &backup)?; }
    fs::rename(&tmp, path)?; Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_preserves_zip_and_format() {
        let dir = std::env::temp_dir().join(format!("postcard-test-{}", std::process::id())); let _ = fs::create_dir_all(&dir); let p = dir.join("book.csv");
        let r = PostcardRecord { id:"fake-1".into(), name:"架空花子".into(), postal_code:"0123456".into(), address:"架空県".into(), honorific:"".into(), status:crate::model::RecordStatus::Enabled };
        write_csv_safe(&p, &[r.clone()]).unwrap(); let b = fs::read(&p).unwrap(); assert!(b.starts_with(&[0xef,0xbb,0xbf])); assert!(b.windows(2).any(|x| x == b"\r\n")); assert_eq!(read_csv(&p).unwrap(), vec![r]); let _ = fs::remove_dir_all(dir);
    }
}
