//! The client against a tiny local daemon stand-in.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::json;
use taskmaster_api::{Client, ComputerTask, Error, McpConnect, StartRun};

struct Server {
    url: String,
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve() -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        while !flag.load(Ordering::Relaxed) {
            let Ok((mut stream, _)) = listener.accept() else { break };
            if flag.load(Ordering::Relaxed) {
                break;
            }
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            if let Ok(request) = read_request(&mut stream) {
                let (status, payload) = respond(&request.method, &request.path, &request.headers, &request.body);
                let reason = if status == 200 { "OK" } else if status == 202 { "Accepted" } else { "Error" };
                let raw = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                    payload.len()
                );
                let _ = stream.write_all(raw.as_bytes());
            }
        }
    });
    Server {
        url: format!("http://{addr}"),
        addr,
        stop,
        handle: Some(handle),
    }
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
}

fn respond(method: &str, path: &str, headers: &[(String, String)], body: &str) -> (u16, String) {
    let authed = header(headers, "authorization") == Some("Bearer tok-1");
    if !authed && (path.starts_with("/api/computer") || path.starts_with("/api/mcp") || path.starts_with("/api/setup")) {
        return (401, r#"{"error":"a token is required"}"#.to_string());
    }
    match (method, path) {
        ("GET", "/api/health") => (
            200,
            r#"{"ok":true,"version":"2.1.0","auth":{"methods":["pairing"]},"terminal":true}"#.to_string(),
        ),
        ("POST", "/api/pair") => {
            if body.contains("\"good\"") {
                (200, r#"{"token":"tok-1"}"#.to_string())
            } else {
                (401, r#"{"error":"that code was refused"}"#.to_string())
            }
        }
        ("GET", "/api/runs") if authed => (
            200,
            r#"{"runs":[{"id":"run-1","phase":"awaiting_approval","needs_you":true,"active":false,"cancelled":false,"pages":[]}],"seq":3}"#.to_string(),
        ),
        ("GET", "/api/runs/run-1") if authed => (
            200,
            r#"{"id":"run-1","phase":"awaiting_approval","prompt":"Add a button","pages":[]}"#.to_string(),
        ),
        ("POST", "/api/runs") if authed && body.contains("Add a button") && body.contains("\"yes\":true") => {
            (202, r#"{"id":"run-1"}"#.to_string())
        }
        ("POST", "/api/runs/run-1/approve") if authed && body.contains("ship it") => (202, r#"{"id":"run-1"}"#.to_string()),
        ("GET", "/api/runs/run-1/events?after=1") if authed => (200, r#"{"next":2,"events":[{"kind":"done"}]}"#.to_string()),
        ("GET", "/api/doctor") if authed => (200, r#"{"ok":true}"#.to_string()),
        ("GET", "/api/computer/status") => (200, r#"{"enabled":false,"mode":"host","install_hint":"turn it on"}"#.to_string()),
        ("POST", "/api/computer/toggle") if body.contains("\"enabled\":true") => (200, r#"{"enabled":true,"mode":"host"}"#.to_string()),
        ("POST", "/api/computer/sessions") if body.contains("weather") => (
            200,
            r#"{"id":"cs-1","task":"Open Chrome and search for the weather","status":"running","harness":"grok","final_reply":""}"#.to_string(),
        ),
        ("POST", "/api/computer/sessions") if body.contains("doc_create_pptx") => (
            200,
            r#"{"id":"cs-doc","task":"Make a PowerPoint with doc_create_pptx. Title: Q4 plan.","status":"running","final_reply":""}"#.to_string(),
        ),
        ("POST", "/api/computer/sessions") if body.contains("doc_create_docx") => (
            200,
            r#"{"id":"cs-docx","task":"Make a Word document with doc_create_docx. Title: Notes.","status":"running","final_reply":""}"#.to_string(),
        ),
        ("GET", "/api/computer/sessions") => (
            200,
            r#"{"sessions":[{"id":"cs-1","task":"Open Chrome and search for the weather","status":"running","step_count":1,"agent_count":1}]}"#.to_string(),
        ),
        ("GET", "/api/computer/sessions/cs-1") => (
            200,
            r#"{"id":"cs-1","task":"Open Chrome and search for the weather","status":"done","final_reply":"It is 72 F.","latest_screen":null}"#.to_string(),
        ),
        ("POST", "/api/computer/sessions/cs-1/resume") if body.contains("forecast") => (
            200,
            r#"{"id":"cs-1","task":"Open Chrome and search for the weather","status":"running","final_reply":""}"#.to_string(),
        ),
        ("POST", "/api/computer/sessions/cs-1/cancel") => (200, r#"{"ok":true}"#.to_string()),
        ("POST", "/api/computer/act") if body.contains("click_text") && body.contains("Search") => {
            (200, r#"{"ok":true,"result":"clicked Search"}"#.to_string())
        }
        ("GET", "/api/mcp") => (200, r#"{"servers":[{"name":"linear","command":"npx","enabled":true}]}"#.to_string()),
        ("POST", "/api/mcp") if body.contains("linear") && body.contains("npx") => {
            (200, r#"{"server":{"name":"linear","command":"npx","enabled":true}}"#.to_string())
        }
        ("POST", "/api/mcp/linear/remove") => (200, r#"{"removed":true}"#.to_string()),
        ("GET", "/api/computer/docs") => (
            200,
            r#"{"docs":[{"id":"doc-1","filename":"Deck.pptx","kind":"pptx","title":"Deck"}]}"#.to_string(),
        ),
        ("GET", "/api/computer/docs/doc-1") => (
            200,
            r#"{"id":"doc-1","filename":"Deck.pptx","kind":"pptx","title":"Deck"}"#.to_string(),
        ),
        ("POST", "/api/computer/files") if body.contains("Deck.pptx") => {
            (200, r#"{"id":"doc-1","filename":"Deck.pptx","kind":"pptx","title":"Deck"}"#.to_string())
        }
        ("POST", "/api/computer/docs/doc-1/open") => (200, r#"{"ok":true,"path":"/tmp/Deck.pptx"}"#.to_string()),
        ("GET", "/api/setup") => (
            200,
            r#"{"providers":[{"id":"claude","installed":false,"signed_in":false},{"id":"agy","installed":true,"signed_in":true},{"id":"grok","installed":true,"signed_in":false},{"id":"codex","installed":true,"signed_in":false},{"id":"opencode","installed":false,"signed_in":false},{"id":"openrouter","installed":true,"signed_in":false,"version":"api"},{"id":"customcli","installed":false,"signed_in":false},{"id":"futureapi","installed":true,"signed_in":false,"version":"api"}]}"#.to_string(),
        ),
        ("POST", "/api/setup/providers/claude/install") => (202, r#"{"id":"job-claude","state":"running","action":"install"}"#.to_string()),
        ("POST", "/api/setup/providers/opencode/install") => (202, r#"{"id":"job-opencode","state":"running","action":"install"}"#.to_string()),
        ("POST", "/api/setup/providers/customcli/install") => (202, r#"{"id":"job-custom","state":"running","action":"install"}"#.to_string()),
        ("POST", "/api/setup/providers/grok/login") => (202, r#"{"id":"job-1","state":"running","action":"login"}"#.to_string()),
        ("POST", "/api/setup/providers/codex/login") => (202, r#"{"id":"job-codex","state":"running","action":"login"}"#.to_string()),
        ("POST", "/api/setup/providers/openrouter/key") if body.contains("api_key") => (200, r#"{"ok":true,"configured":true}"#.to_string()),
        ("POST", "/api/setup/providers/futureapi/key") if body.contains("api_key") => (200, r#"{"ok":true,"configured":true}"#.to_string()),
        ("GET", "/api/runs") | ("POST", "/api/runs") | ("GET", "/api/doctor") => (401, r#"{"error":"a token is required"}"#.to_string()),
        _ => (404, r#"{"error":"no such route"}"#.to_string()),
    }
}

struct Incoming {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: String,
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<Incoming> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 1024];
    let header_end = loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|window| window == b"\r\n\r\n") {
            break Some(pos);
        }
    };
    let Some(header_end) = header_end else {
        return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "no headers"));
    };
    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let request = lines.next().unwrap_or("");
    let mut parts = request.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut headers = Vec::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_string(), value.trim().to_string()));
        }
    }
    let length = header(&headers, "content-length").and_then(|value| value.parse::<usize>().ok()).unwrap_or(0);
    let mut rest = buf[header_end + 4..].to_vec();
    while rest.len() < length {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        rest.extend_from_slice(&tmp[..n]);
    }
    rest.truncate(length);
    Ok(Incoming {
        method,
        path,
        headers,
        body: String::from_utf8_lossy(&rest).to_string(),
    })
}

#[test]
fn talks_to_the_daemon_surface() {
    let server = serve();
    let mut tm = Client::with_timeout(&server.url, Duration::from_secs(2));

    let health = tm.health().unwrap();
    assert!(health.ok);
    assert_eq!(health.version, "2.1.0");
    assert_eq!(health.auth.methods, ["pairing"]);

    let refused = tm.pair("nope", None, None).unwrap_err();
    match refused {
        Error::Status { status, message } => {
            assert_eq!(status, 401);
            assert_eq!(message, "that code was refused");
        }
        other => panic!("expected status error, got {other}"),
    }

    let token = tm.pair("good", Some("laptop"), Some("agent")).unwrap();
    assert_eq!(token, "tok-1");
    tm.set_token(token);

    let list = tm.runs().unwrap();
    assert_eq!(list.seq, 3);
    assert_eq!(list.runs[0].id, "run-1");
    assert!(list.runs[0].needs_you);

    let detail = tm.run("run-1").unwrap();
    assert_eq!(detail.prompt(), Some("Add a button"));

    let accepted = tm.start(&StartRun::prompt("Add a button").auto_approve()).unwrap();
    assert_eq!(accepted.id, "run-1");
    assert_eq!(tm.approve("run-1", Some("ship it")).unwrap().id, "run-1");

    let page = tm.events("run-1", Some(1)).unwrap();
    assert_eq!(page.next, 2);
    assert_eq!(page.events.len(), 1);

    assert_eq!(tm.doctor().unwrap()["ok"], true);

    let status = tm.computer_status().unwrap();
    assert!(!status.enabled);
    assert_eq!(status.mode.as_deref(), Some("host"));
    let enabled = tm.computer_enable(true).unwrap();
    assert!(enabled.enabled);
    let started = tm.computer_start(&ComputerTask::new("Open Chrome and search for the weather")).unwrap();
    assert_eq!(started.id, "cs-1");
    assert_eq!(started.status, "running");
    assert_eq!(tm.computer_sessions().unwrap()[0].step_count, 1);
    let done = tm.computer_session("cs-1").unwrap();
    assert_eq!(done.final_reply, "It is 72 F.");
    assert!(done.latest_screen.is_none());
    assert_eq!(tm.computer_resume("cs-1", Some("Read the forecast")).unwrap().status, "running");
    assert_eq!(tm.computer_cancel("cs-1").unwrap()["ok"], true);
    let acted = tm.computer_act("click_text", &[("text", json!("Search"))]).unwrap();
    assert!(acted.ok);
    assert_eq!(acted.result, "clicked Search");

    assert!(tm.builtin_mcp_url().ends_with("/mcp"));
    let servers = tm.mcp_servers().unwrap();
    assert_eq!(servers[0].name, "linear");
    assert!(servers[0].enabled);
    let mut linear = McpConnect::new("linear", "npx");
    linear.args = vec!["-y".into(), "mcp-remote".into()];
    let saved = tm.connect_mcp(&linear).unwrap();
    assert_eq!(saved.command, "npx");
    assert_eq!(tm.disconnect_mcp("linear").unwrap()["removed"], true);
    let docs = tm.docs().unwrap();
    assert_eq!(docs[0].id, "doc-1");
    assert_eq!(docs[0].kind, "pptx");
    assert_eq!(tm.doc("doc-1").unwrap().filename, "Deck.pptx");
    assert_eq!(tm.upload_doc("Deck.pptx", "QQ==").unwrap().id, "doc-1");
    assert_eq!(tm.open_doc("doc-1").unwrap()["ok"], true);
    let deck = tm.make_pptx("Q4 plan", Some("Three slides: goal, plan, ask")).unwrap();
    assert_eq!(deck.id, "cs-doc");
    assert!(deck.task.contains("doc_create_pptx"), "{}", deck.task);
    let notes = tm.make_docx("Notes", None).unwrap();
    assert_eq!(notes.id, "cs-docx");
    let job = tm.connect_provider("grok", None).unwrap();
    assert_eq!(job["id"], "job-1");
    assert_eq!(job["action"], "login");
    assert_eq!(tm.connect_provider("claude", None).unwrap()["action"], "install");
    assert_eq!(tm.connect_provider("opencode", None).unwrap()["action"], "install");
    assert_eq!(tm.connect_provider("codex", None).unwrap()["action"], "login");
    assert_eq!(tm.connect_provider("agy", None).unwrap()["connected"], true);
    assert_eq!(tm.connect_provider("customcli", None).unwrap()["action"], "install");
    assert_eq!(tm.connect_provider("openrouter", Some("sk-test")).unwrap()["configured"], true);
    assert_eq!(tm.connect_provider("futureapi", Some("sk-test")).unwrap()["configured"], true);
    match tm.connect_provider("grok", Some("sk-test")).unwrap_err() {
        Error::Transport(message) => assert!(message.contains("CLI"), "{message}"),
        other => panic!("expected transport error, got {other}"),
    }
    match tm.connect_provider("openrouter", None).unwrap_err() {
        Error::Transport(message) => assert!(message.contains("API key"), "{message}"),
        other => panic!("expected transport error, got {other}"),
    }

    tm.clear_token();
    match tm.runs().unwrap_err() {
        Error::Status { status, message } => {
            assert_eq!(status, 401);
            assert_eq!(message, "a token is required");
        }
        other => panic!("expected status error, got {other}"),
    }

    match tm.call("GET", "api/health", None).unwrap_err() {
        Error::Transport(message) => assert!(message.contains("path must start with /"), "{message}"),
        other => panic!("expected transport error, got {other}"),
    }
}
