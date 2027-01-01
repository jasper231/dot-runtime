use chrono::{SecondsFormat, Utc};
use serde_json::{json, Map, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::Duration,
};

pub const SCHEMA: &str = "dot-runtime-status-v1";
pub const MAX_BYTES: u64 = 128 * 1024;
const STATE: &[&str] = &["running", "complete", "error", "waiting", "blocked"];
const ENVIRONMENTS: &[&str] = &["mac", "cloud", "local", "unknown"];
const TOP_TEXT: &[&str] = &["project", "projectEn", "phase", "phaseEn"];
const TOP_OTHER: &[&str] = &[
    "schema",
    "taskState",
    "realApiCalls",
    "maxConcurrentAgents",
    "agents",
    "findings",
    "findingsEn",
    "mainEnvironment",
];
const AGENT_TEXT: &[&str] = &[
    "name",
    "nameEn",
    "model",
    "modelEn",
    "effort",
    "effortEn",
    "location",
    "locationEn",
    "detail",
    "detailEn",
];
static TEMP_ID: AtomicU64 = AtomicU64::new(0);

fn invalid(s: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}

fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Micros, false)
}

fn checked_text(value: &Value) -> io::Result<Value> {
    let s = value.as_str().ok_or_else(|| invalid("Invalid text"))?;
    if s.chars().take(1501).count() > 1500
        || s.chars().any(|c| c < ' ' && !matches!(c, '\n' | '\t'))
    {
        return Err(invalid("Invalid or oversized text"));
    }
    Ok(value.clone())
}

fn choose<'a>(
    value: Option<&'a Value>,
    choices: &[&str],
    fallback: Option<&'a str>,
) -> io::Result<&'a str> {
    let v = match value {
        None | Some(Value::Null) => fallback,
        Some(v) => v.as_str(),
    };
    v.filter(|v| choices.contains(v))
        .ok_or_else(|| invalid("Invalid state or environment"))
}

fn count(value: Option<&Value>, lower: u64, upper: u64) -> io::Result<Value> {
    match value {
        None | Some(Value::Null) => Ok(Value::Null),
        Some(v) => v
            .as_u64()
            .filter(|n| (lower..=upper).contains(n))
            .map(|n| json!(n))
            .ok_or_else(|| invalid("Invalid count")),
    }
}

fn findings(value: Option<&Value>) -> io::Result<Vec<Value>> {
    match value {
        None => Ok(vec![]),
        Some(v) => v
            .as_array()
            .filter(|a| a.len() <= 128)
            .ok_or_else(|| invalid("Invalid findings"))?
            .iter()
            .map(checked_text)
            .collect(),
    }
}

pub fn blank() -> Value {
    json!({
        "schema": SCHEMA, "project": "Dot Runtime", "phase": "等待接入", "phaseEn": "Waiting for connection",
        "taskState": "waiting", "mainEnvironment": "unknown", "time": now(),
        "realApiCalls": null, "maxConcurrentAgents": null, "agents": [],
        "findings": [], "findingsEn": [], "dotStatusMode": "explicit-relay", "dotRelayVerified": false,
    })
}

pub fn validate(raw: Value) -> io::Result<Value> {
    let raw = raw
        .as_object()
        .ok_or_else(|| invalid("Expected JSON object"))?;
    if raw.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
        return Err(invalid("Unsupported schema"));
    }
    if raw
        .keys()
        .any(|k| !TOP_TEXT.contains(&k.as_str()) && !TOP_OTHER.contains(&k.as_str()))
    {
        return Err(invalid("Unexpected field; submit status summaries only"));
    }
    let mut out = Map::new();
    for k in TOP_TEXT {
        if let Some(v) = raw.get(*k) {
            out.insert((*k).into(), checked_text(v)?);
        }
    }
    out.insert(
        "taskState".into(),
        json!(choose(raw.get("taskState"), STATE, None)?),
    );
    out.insert(
        "mainEnvironment".into(),
        json!(choose(
            raw.get("mainEnvironment"),
            ENVIRONMENTS,
            Some("unknown")
        )?),
    );
    out.insert(
        "realApiCalls".into(),
        count(raw.get("realApiCalls"), 0, 1_000_000_000)?,
    );
    let max = count(raw.get("maxConcurrentAgents"), 1, 128)?;
    let rows = raw
        .get("agents")
        .and_then(Value::as_array)
        .filter(|a| a.len() <= 128)
        .ok_or_else(|| invalid("Invalid agents"))?;
    let mut validated = Vec::with_capacity(rows.len());
    let mut active = 0;
    for row in rows {
        let row = row
            .as_object()
            .ok_or_else(|| invalid("Invalid agent row"))?;
        if row.keys().any(|k| {
            !AGENT_TEXT.contains(&k.as_str()) && !matches!(k.as_str(), "state" | "environment")
        }) {
            return Err(invalid("Unexpected agent field"));
        }
        let mut item = Map::new();
        for k in AGENT_TEXT {
            if let Some(v) = row.get(*k) {
                item.insert((*k).into(), checked_text(v)?);
            }
        }
        if ["name", "nameEn"].iter().all(|k| {
            item.get(*k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .is_empty()
        }) {
            return Err(invalid("Missing agent name"));
        }
        for k in ["model", "effort"] {
            item.entry(k.to_owned()).or_insert_with(|| json!(""));
        }
        let state = choose(row.get("state"), STATE, None)?;
        if state == "running" {
            active += 1;
        }
        item.insert("state".into(), json!(state));
        item.insert(
            "environment".into(),
            json!(choose(
                row.get("environment"),
                ENVIRONMENTS,
                Some("unknown")
            )?),
        );
        validated.push(Value::Object(item));
    }
    if max.as_u64().is_some_and(|n| active > n) {
        return Err(invalid("Active agents exceed asserted maximum"));
    }
    let f = findings(raw.get("findings"))?;
    let en = findings(raw.get("findingsEn"))?;
    if !en.is_empty() && en.len() != f.len() {
        return Err(invalid(
            "English findings must correspond to original findings",
        ));
    }
    out.insert("maxConcurrentAgents".into(), max);
    out.insert("agents".into(), Value::Array(validated));
    out.insert("findings".into(), Value::Array(f));
    out.insert("findingsEn".into(), Value::Array(en));
    let time = now();
    out.insert("schema".into(), json!(SCHEMA));
    out.insert("time".into(), json!(time));
    out.insert("dotStatusMode".into(), json!("explicit-relay"));
    out.insert("dotRelayVerified".into(), json!(true));
    out.insert("dotHeartbeatAt".into(), json!(time));
    Ok(Value::Object(out))
}

pub fn app_data_dir() -> io::Result<PathBuf> {
    dirs::data_local_dir()
        .map(|p| p.join("Dot Runtime Desktop"))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "No per-user application data directory",
            )
        })
}

pub fn default_status() -> io::Result<PathBuf> {
    Ok(app_data_dir()?.join("status.json"))
}

pub fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)?;
    let m = fs::symlink_metadata(path)?;
    if m.is_dir() && !m.file_type().is_symlink() {
        return Ok(());
    }
    Err(invalid("Refusing non-directory or symbolic link"))
}

fn check_status_path(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_file() => Ok(true),
        Ok(_) => Err(invalid("Refusing symbolic link or non-regular status file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn open_status(path: &Path) -> io::Result<File> {
    if !check_status_path(path)? {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Status file does not exist",
        ));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Share delete so an atomic publisher can replace while readers hold an old snapshot.
        options.share_mode(0x0000_0007).custom_flags(0x0020_0000);
    }
    let file = options.open(path)?;
    if !file.metadata()?.file_type().is_file() {
        return Err(invalid("Refusing non-regular status file"));
    }
    Ok(file)
}

fn bytes_from(reader: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid("Status payload too large"));
    }
    Ok(bytes)
}

pub fn read(path: &Path) -> io::Result<(Vec<u8>, Value)> {
    let bytes = bytes_from(open_status(path)?)?;
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|_| invalid("Invalid status JSON"))?;
    if value.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
        return Err(invalid("Unsupported schema"));
    }
    Ok((bytes, value))
}

fn fresh_temp(dir: &Path) -> io::Result<(PathBuf, File)> {
    for _ in 0..128 {
        let id = TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(
            ".status-{}-{}-{}.tmp",
            std::process::id(),
            Utc::now().timestamp_micros(),
            id
        ));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&path) {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Could not create unique status temp file",
    ))
}

fn install_temp(tmp: &Path, path: &Path, create_only: bool) -> io::Result<()> {
    for pause in [Some(10), Some(20), Some(40), Some(80), None] {
        // A same-directory hard link implements atomic create-if-absent, while rename
        // atomically replaces an existing status file for readers holding old handles.
        let operation = if create_only {
            fs::hard_link(tmp, path)
        } else {
            fs::rename(tmp, path)
        };
        match operation {
            Ok(()) => return Ok(()),
            Err(e) if create_only && e.kind() == io::ErrorKind::AlreadyExists => {
                return if check_status_path(path)? {
                    Ok(())
                } else {
                    Err(e)
                };
            }
            Err(e)
                if cfg!(windows)
                    && matches!(e.raw_os_error(), Some(5 | 32 | 33))
                    && pause.is_some() =>
            {
                thread::sleep(Duration::from_millis(pause.unwrap_or_default()));
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

fn write(path: &Path, value: &Value, create_only: bool) -> io::Result<()> {
    check_status_path(path)?;
    let bytes = serde_json::to_vec(value).map_err(|_| invalid("Invalid snapshot"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid("Published snapshot exceeds 128 KiB"));
    }
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| invalid("Provide an absolute status file path"))?;
    let (tmp, mut file) = fresh_temp(dir)?;
    let result = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        install_temp(&tmp, path, create_only)
    })();
    let _ = fs::remove_file(tmp);
    result
}

pub fn initialize(path: &Path) -> io::Result<()> {
    if !check_status_path(path)? {
        write(path, &blank(), true)?;
    }
    Ok(())
}

pub fn publish(path: &Path, reader: impl Read) -> io::Result<()> {
    let bytes = bytes_from(reader)?;
    let raw = serde_json::from_slice(&bytes).map_err(|_| invalid("Invalid snapshot JSON"))?;
    write(path, &validate(raw)?, false)
}
