//! Append-only, hash-chained audit log (JSON Lines).
//!
//! Each record carries `seq`, `prev` (the previous record's hash) and `hash` =
//! SHA-256(prev ‖ canonical JSON of the record without `hash`). Editing, deleting or reordering
//! any record breaks the chain from that point, which `verify` reports. The log is
//! tamper-evident, not tamper-proof: on Track A it lives in a root-owned directory written only
//! by the broker and is also forwarded to the journal.

use crate::hex;
use serde_json::{Map, Value};
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// serde_json's Map is a BTreeMap (no `preserve_order`), so serialisation is key-sorted.
fn chain_hash(prev: &str, body: &Map<String, Value>) -> String {
    let mut data = prev.as_bytes().to_vec();
    data.extend(serde_json::to_vec(body).expect("serialisable"));
    hex::sha256(&data)
}

fn last_record(path: &Path) -> Result<(u64, String), String> {
    let f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((0, GENESIS.into())),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut last = None;
    for line in BufReader::new(f).lines() {
        let line = line.map_err(|e| e.to_string())?;
        if !line.trim().is_empty() {
            last = Some(line);
        }
    }
    match last {
        None => Ok((0, GENESIS.into())),
        Some(l) => {
            let v: Value =
                serde_json::from_str(&l).map_err(|e| format!("corrupt audit tail: {e}"))?;
            let seq = v["seq"].as_u64().ok_or("audit tail has no seq")?;
            let hash = v["hash"]
                .as_str()
                .ok_or("audit tail has no hash")?
                .to_string();
            Ok((seq, hash))
        }
    }
}

/// Append one event. `event` must be a JSON object; `seq`, `ts`, `prev`, `hash` are added.
pub fn append(path: &Path, event: Value) -> Result<String, String> {
    let Value::Object(mut body) = event else {
        return Err("audit event must be an object".into());
    };
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }
    let (seq, prev) = last_record(path)?;
    body.insert("seq".into(), Value::from(seq + 1));
    body.insert("ts".into(), Value::from(now_secs()));
    body.insert("prev".into(), Value::from(prev.clone()));
    let hash = chain_hash(&prev, &body);
    body.insert("hash".into(), Value::from(hash.clone()));
    let mut line = serde_json::to_string(&body).map_err(|e| e.to_string())?;
    line.push('\n');
    let mut opts = OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o640);
    }
    let mut f = opts
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    f.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    Ok(hash)
}

/// Verify the whole chain; returns the number of records.
pub fn verify(path: &Path) -> Result<u64, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut prev = GENESIS.to_string();
    let mut n = 0u64;
    for (i, line) in BufReader::new(f).lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let lineno = i + 1;
        let Value::Object(mut body) =
            serde_json::from_str(&line).map_err(|e| format!("line {lineno}: {e}"))?
        else {
            return Err(format!("line {lineno}: not an object"));
        };
        let hash = body
            .remove("hash")
            .and_then(|h| h.as_str().map(String::from))
            .ok_or(format!("line {lineno}: no hash"))?;
        if body.get("prev").and_then(Value::as_str) != Some(prev.as_str()) {
            return Err(format!(
                "line {lineno}: chain broken (prev does not match previous record)"
            ));
        }
        if body.get("seq").and_then(Value::as_u64) != Some(n + 1) {
            return Err(format!("line {lineno}: sequence gap"));
        }
        if chain_hash(&prev, &body) != hash {
            return Err(format!(
                "line {lineno}: record was modified (hash mismatch)"
            ));
        }
        prev = hash;
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let p =
            std::env::temp_dir().join(format!("sephos-audit-{tag}-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    fn chain_verifies_and_detects_tampering() {
        let p = tmp("chain");
        for i in 0..3 {
            append(&p, json!({"event": "run", "i": i})).unwrap();
        }
        assert_eq!(verify(&p).unwrap(), 3);

        let text = std::fs::read_to_string(&p).unwrap();
        std::fs::write(&p, text.replacen("\"i\":1", "\"i\":7", 1)).unwrap();
        assert!(verify(&p).unwrap_err().contains("line 2"));

        let lines: Vec<&str> = text.lines().collect();
        std::fs::write(&p, format!("{}\n{}\n", lines[0], lines[2])).unwrap();
        assert!(verify(&p).is_err(), "deleted record must break the chain");
    }

    #[test]
    fn non_object_rejected() {
        assert!(append(&tmp("bad"), json!([1, 2])).is_err());
    }
}
