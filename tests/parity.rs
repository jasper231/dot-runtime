use dot_runtime_desktop::{server::Server, status};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    sync::{Arc, Barrier},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

static TEST_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "dr-parity-{}-{time}-{}",
            std::process::id(),
            TEST_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn status(&self) -> PathBuf {
        self.0.join("status.json")
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn snapshot(project: &str) -> Value {
    json!({"schema":status::SCHEMA,"project":project,"projectEn":project,"phase":"校验","taskState":"running",
        "agents":[{"name":"Fixture","state":"running"}], "findings":["已核验"],"findingsEn":["Verified"]})
}

fn publish(path: &Path, raw: Value) {
    status::publish(path, serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();
}
fn req(server: &Server, method: &str, path: &str, host: Option<&str>) -> TcpStream {
    let port = server.port();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(12)))
        .unwrap();
    let host = host
        .map(str::to_string)
        .unwrap_or_else(|| format!("127.0.0.1:{port}"));
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    stream
}
fn all(server: &Server, method: &str, path: &str, host: Option<&str>) -> String {
    let mut out = String::new();
    req(server, method, path, host)
        .read_to_string(&mut out)
        .unwrap();
    out
}

#[test]
fn reporter_v1_normalization_and_rejection() {
    let tmp = Temp::new();
    let path = tmp.status();
    status::initialize(&path).unwrap();
    let (_, blank) = status::read(&path).unwrap();
    assert_eq!(blank["taskState"], "waiting");
    assert_eq!(blank["dotRelayVerified"], false);
    publish(&path, snapshot("迁移"));
    let (valid, status) = status::read(&path).unwrap();
    assert_eq!(status["project"], "迁移");
    assert_eq!(status["mainEnvironment"], "unknown");
    assert_eq!(status["agents"][0]["model"], "");
    assert_eq!(status["agents"][0]["effort"], "");
    assert_eq!(status["agents"][0]["environment"], "unknown");
    assert!(status["maxConcurrentAgents"].is_null());
    assert_eq!(status["dotRelayVerified"], true);
    assert_eq!(status["time"], status["dotHeartbeatAt"]);
    let verify_invalid = |name: &str, value: Value| {
        let mut raw = snapshot("Bad");
        raw[name] = value;
        assert!(
            status::publish(&path, serde_json::to_vec(&raw).unwrap().as_slice()).is_err(),
            "{name}"
        );
        assert_eq!(fs::read(&path).unwrap(), valid);
    };
    verify_invalid("schema", json!("wrong"));
    verify_invalid("taskState", json!("fake"));
    verify_invalid("dotRelayVerified", json!(true));
    verify_invalid("maxConcurrentAgents", json!(0));
    verify_invalid("maxConcurrentAgents", json!(true));
    verify_invalid(
        "agents",
        json!([{"name":"x","state":"running","secret":"not allowed"}]),
    );
    verify_invalid("findingsEn", json!(["a", "b"]));
    verify_invalid("project", json!("a\u{0000}b"));
    verify_invalid("project", json!("字".repeat(1501)));
    verify_invalid("realApiCalls", json!(-1));
    assert!(status::publish(&path, vec![b' '; status::MAX_BYTES as usize + 1].as_slice()).is_err());
    status::initialize(&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), valid);
}

#[test]
fn loopback_boundary_and_route_parity() {
    let tmp = Temp::new();
    let path = tmp.status();
    status::initialize(&path).unwrap();
    let server = Server::start(path.clone(), 0).unwrap();
    let ui = all(&server, "GET", "/", None);
    assert!(ui.contains("200 OK"));
    assert!(ui.contains("Content-Security-Policy: default-src 'none'"));
    assert!(ui.contains("Cache-Control: no-store"));
    assert_eq!(
        ui.split_once("\r\n\r\n").unwrap().1,
        dot_runtime_desktop::server::HTML
    );
    assert!(all(&server, "GET", "/index.html?refresh=1", None).contains("200 OK"));
    assert!(all(&server, "GET", "/status.json", None).contains(status::SCHEMA));
    let floating = all(&server, "GET", "/floating", None);
    assert!(floating.contains("200 OK"));
    assert!(floating.contains("Content-Security-Policy: default-src 'none'"));
    assert_eq!(
        floating.split_once("\r\n\r\n").unwrap().1,
        dot_runtime_desktop::server::FLOAT_HTML
    );
    assert!(all(&server, "GET", "/floating", Some("elsewhere.local")).contains("403 Forbidden"));
    assert!(all(&server, "POST", "/floating", None).contains("405 Method Not Allowed"));

    assert!(all(&server, "GET", "/", Some("elsewhere.local")).contains("403 Forbidden"));
    assert!(all(&server, "GET", "/absent", None).contains("404 Not Found"));
    for method in ["POST", "PUT", "DELETE"] {
        assert!(all(&server, method, "/status.json", None).contains("405 Method Not Allowed"));
    }
    fs::write(path, "{broken").unwrap();
    assert!(all(&server, "GET", "/status.json", None).contains("503 Service Unavailable"));
    assert!(all(&server, "GET", "/events", None).contains("event: invalid"));
}

fn event(reader: &mut impl BufRead) -> String {
    let mut line = String::new();
    loop {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0);
        if let Some(s) = line.strip_prefix("data: ") {
            return s.trim_end().to_owned();
        }
    }
}

#[test]
fn live_updates_without_refresh_and_reconnect() {
    let tmp = Temp::new();
    let path = tmp.status();
    status::initialize(&path).unwrap();
    let server = Server::start(path.clone(), 0).unwrap();
    let mut stream = BufReader::new(req(&server, "GET", "/events", None));
    let initial: Value = serde_json::from_str(&event(&mut stream)).unwrap();
    assert_eq!(initial["dotRelayVerified"], false);
    publish(&path, snapshot("Rust migration lifecycle"));
    let update: Value = serde_json::from_str(&event(&mut stream)).unwrap();
    assert_eq!(update["project"], "Rust migration lifecycle");
    let mut completed = snapshot("Verified");
    completed["taskState"] = json!("complete");
    completed["agents"][0]["state"] = json!("complete");
    publish(&path, completed);
    let next: Value = serde_json::from_str(&event(&mut stream)).unwrap();
    assert_eq!(next["taskState"], "complete");
    drop(stream);
    let mut fresh = BufReader::new(req(&server, "GET", "/events", None));
    let reconnect: Value = serde_json::from_str(&event(&mut fresh)).unwrap();
    assert_eq!(reconnect, next);
    let id_port = server.port();
    assert!(Server::start(path.clone(), id_port).is_err());
    drop(fresh);
    drop(server);
    assert!(Server::start(path, id_port).is_ok());
}

#[test]
fn concurrent_initialize_never_erases_report() {
    let tmp = Temp::new();
    let path = tmp.status();
    let barrier = Arc::new(Barrier::new(9));
    thread::scope(|scope| {
        for _ in 0..8 {
            let barrier = Arc::clone(&barrier);
            let path = path.clone();
            scope.spawn(move || {
                barrier.wait();
                status::initialize(&path).unwrap();
            });
        }
        barrier.wait();
        publish(&path, snapshot("Actual report"));
    });
    assert_eq!(status::read(&path).unwrap().1["project"], "Actual report");
    assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn refuses_symlink_and_uses_private_permissions() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let tmp = Temp::new();
    let path = tmp.status();
    publish(&path, snapshot("Private"));
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let link = tmp.0.join("symlink.json");
    symlink(&path, &link).unwrap();
    assert!(status::initialize(&link).is_err());
    assert!(status::read(&link).is_err());
    assert!(status::publish(
        &link,
        serde_json::to_vec(&snapshot("No")).unwrap().as_slice()
    )
    .is_err());
    assert_eq!(status::read(&path).unwrap().1["project"], "Private");
}

#[test]
fn event_heartbeat_without_changing_snapshot() {
    let tmp = Temp::new();
    let path = tmp.status();
    status::initialize(&path).unwrap();
    let server = Server::start(path, 0).unwrap();
    let mut stream = BufReader::new(req(&server, "GET", "/events", None));
    assert!(event(&mut stream).contains("Waiting for connection"));
    let mut line = String::new();
    loop {
        line.clear();
        assert!(stream.read_line(&mut line).unwrap() > 0);
        if line.trim_end() == ": heartbeat" {
            break;
        }
        assert!(
            !line.starts_with("data: "),
            "heartbeat must not invent a snapshot"
        );
    }
}

#[test]
fn desktop_connect_payload_matches_local_guide_and_preserves_v1_layout() {
    let baseline = include_str!("../assets/v1.html");
    let native = dot_runtime_desktop::server::HTML;
    let payload = include_str!("../assets/connect-desktop.json");
    let docs = include_str!("../CONNECT-DESKTOP.md");
    let baseline_line = baseline
        .lines()
        .find(|line| line.starts_with("const connectText="))
        .unwrap();
    let expected = baseline.replacen(
        baseline_line,
        &format!("const connectText={};", payload.trim()),
        1,
    );
    assert_eq!(native, expected);
    let text: serde_json::Value = serde_json::from_str(payload).unwrap();
    for lang in ["zh", "en"] {
        let rule = text[lang].as_str().unwrap();
        assert!(docs.contains(rule));
        assert!(rule.contains("CONNECT-DESKTOP.md"));
        assert!(rule.contains("dot-runtime-report publish < snapshot.json"));
        assert!(!rule.contains("python3 report.py publish"));
    }
    assert!(text["zh"]
        .as_str()
        .unwrap()
        .contains("子 Agent 实际派发后且执行前"));
    assert!(text["en"]
        .as_str()
        .unwrap()
        .contains("after actual subagent dispatch and before execution"));
}
