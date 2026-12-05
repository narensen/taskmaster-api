//! Client for a [Taskmaster](https://github.com/narensen/Taskmaster) daemon.
//!
//! Taskmaster runs on your machine. `tm serve .` listens on
//! `http://127.0.0.1:8737`. Everything under `/api` except `health` and `pair`
//! needs `Authorization: Bearer <token>`. Pair with the code the daemon prints,
//! or with a Connect token.
//!
//! ```no_run
//! # fn main() -> Result<(), taskmaster_api::Error> {
//! use taskmaster_api::{Client, ComputerTask, DEFAULT_BASE_URL};
//!
//! let mut tm = Client::connect(DEFAULT_BASE_URL);
//! let token = tm.pair("ABCD", Some("laptop"), Some("agent"))?;
//! tm.set_token(token);
//! tm.computer_enable(true)?;
//! let session = tm.computer_start(&ComputerTask::new("Open Chrome and search for the weather"))?;
//! println!("{} {}", session.id, session.status);
//! # Ok(())
//! # }
//! ```
//!
//! The typed surface drives Computer: turn it on, start an agent session, steer
//! or stop it, and send a screen action (`click_text`, `type`, `open_url`, …).
//! Coding runs stay available. [`Client::call`] sends any other `/api` route.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Daemon address when `tm serve` is started with no bind flag.
pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:8737";

/// Crate version. Independent of the Taskmaster app version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A failure talking to the daemon, or a daemon error body.
#[derive(Debug)]
pub enum Error {
    /// The daemon answered with a non-success status.
    ///
    /// `message` is the `error` string when the body is `{"error":"..."}`.
    Status {
        /// HTTP status code.
        status: u16,
        /// Daemon message, or the raw body when it is not that JSON shape.
        message: String,
    },
    /// The request never got an HTTP response.
    Transport(String),
    /// The response body was not the JSON this method expected.
    Decode(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Status { status, message } => write!(f, "taskmaster api {status}: {message}"),
            Error::Transport(message) => write!(f, "taskmaster api transport: {message}"),
            Error::Decode(message) => write!(f, "taskmaster api decode: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// `GET /api/health`. No token required.
#[derive(Debug, Clone, Deserialize)]
pub struct Health {
    /// `true` when the process is serving.
    pub ok: bool,
    /// `tm-daemon` package version.
    pub version: String,
    /// How this daemon expects a client to sign in.
    pub auth: AuthInfo,
    /// `false` on builds with no terminal, such as Windows today.
    #[serde(default)]
    pub terminal: bool,
}

/// Sign-in methods advertised by [`Health`].
#[derive(Debug, Clone, Deserialize)]
pub struct AuthInfo {
    /// `pairing`, `account`, or both.
    #[serde(default)]
    pub methods: Vec<String>,
    /// Account issuer, when this daemon signs in with an account.
    #[serde(default)]
    pub sign_in: Option<Value>,
}

/// One page (or unit) inside a run summary.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PageView {
    /// Page id from the plan.
    pub id: String,
    /// Route, when the plan is a web app.
    #[serde(default)]
    pub route: Option<String>,
    /// `queued`, `building`, `flagged`, `passed`, or `failed`.
    #[serde(default)]
    pub state: Option<String>,
    /// `worker`, `mid`, or `master`.
    #[serde(default)]
    pub tier: Option<String>,
    /// How many times this page was repaired.
    #[serde(default)]
    pub repairs: u32,
}

/// One run, as `GET /api/runs` and `GET /api/runs/{id}` return it.
///
/// Fields the daemon adds later land in [`RunSummary::extra`] instead of
/// failing the decode.
#[derive(Debug, Clone, Deserialize)]
pub struct RunSummary {
    /// Run id.
    pub id: String,
    /// `planning`, `awaiting_approval`, `building`, `reviewing`, `verifying`, `done`, or `failed`.
    pub phase: String,
    /// `working`, `blocked`, `idle`, `done`, `failed`, or `stopped`.
    #[serde(default)]
    pub state: Option<String>,
    /// Waiting on a real approval, question, or provider limit.
    #[serde(default)]
    pub needs_you: bool,
    /// Short reason for [`RunSummary::state`].
    #[serde(default)]
    pub state_reason: Option<String>,
    /// The daemon is driving this run right now.
    #[serde(default)]
    pub active: bool,
    /// The run was cancelled. Its phase is `failed`.
    #[serde(default)]
    pub cancelled: bool,
    /// Failure text, when the run failed.
    #[serde(default)]
    pub error: Option<String>,
    /// Git branch for this run.
    #[serde(default)]
    pub branch: Option<String>,
    /// Whether that branch was merged.
    #[serde(default)]
    pub merged: Option<bool>,
    /// First line of the prompt, trimmed to 160 characters.
    #[serde(default)]
    pub prompt_head: Option<String>,
    /// Pages and their states.
    #[serde(default)]
    pub pages: Vec<PageView>,
    /// Worker slots configured for this run.
    #[serde(default)]
    pub parallel: Option<u64>,
    /// `auto`, `code`, or `agent`.
    #[serde(default)]
    pub mode: Option<String>,
    /// Every other field the daemon sent.
    #[serde(default, flatten)]
    pub extra: Map<String, Value>,
}

impl RunSummary {
    /// Prompt stored on the run detail. The list view sends [`RunSummary::prompt_head`] instead.
    pub fn prompt(&self) -> Option<&str> {
        self.extra.get("prompt").and_then(Value::as_str)
    }
}

/// `GET /api/runs`.
#[derive(Debug, Clone, Deserialize)]
pub struct RunList {
    /// Runs, newest ordering as the daemon stores them.
    pub runs: Vec<RunSummary>,
    /// Bumps when a summary changes. Pass it to [`Client::runs_since`].
    pub seq: u64,
    /// Every id, present on a `since` response even when `runs` is a delta.
    #[serde(default)]
    pub all_ids: Vec<String>,
    /// `true` when this payload is a delta for `?since=`.
    #[serde(default)]
    pub delta: bool,
}

/// `GET /api/runs/{id}/events`.
#[derive(Debug, Clone, Deserialize)]
pub struct EventPage {
    /// How many events the run has. Pass this as `after` on the next poll.
    pub next: u64,
    /// Events after the cursor. Each one is the daemon's log entry.
    pub events: Vec<Value>,
}

/// Body of a `202` from start, approve, reject, resume, and cancel.
#[derive(Debug, Clone, Deserialize)]
pub struct Accepted {
    /// Run id the daemon accepted.
    pub id: String,
}

/// Body of `POST /api/runs`.
///
/// Send a prompt or a plan, and not both. The daemon rejects the request otherwise.
/// A role left out uses the provider saved in the project settings.
#[derive(Debug, Clone, Default, Serialize)]
pub struct StartRun {
    /// Run id. The daemon generates `run-` plus hex when this is omitted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Free-text request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// A plan to build instead of asking the master to write one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<Value>,
    /// Build as soon as the plan is ready, without waiting.
    #[serde(skip_serializing_if = "is_false")]
    pub yes: bool,
    /// Provider id per role: `master`, `mid`, `worker`, `reviewer`, `verifier`.
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub roles: Map<String, Value>,
    /// Model id per role. Omit a role to keep that provider's default.
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub models: Map<String, Value>,
    /// Pages built at once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parallel: Option<u64>,
    /// Per-call timeout, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
    /// `next`, or a template directory.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// Per-run USD cap.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_cost_usd: Option<f64>,
    /// `auto`, `code`, or `agent`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// `supervised`, `auto_edits`, `auto`, or `full_access`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<String>,
    /// Condition checked after each turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// Cap on goal checks. The daemon clamps this to 1..=20.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal_max_turns: Option<u32>,
    /// Let coding agents use Computer tools for this run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub computer_use: Option<bool>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl StartRun {
    /// A run from a prompt. It waits for approval unless [`StartRun::auto_approve`] is set.
    pub fn prompt(prompt: impl Into<String>) -> Self {
        Self {
            prompt: Some(prompt.into()),
            ..Self::default()
        }
    }

    /// A run from a plan object the caller already built.
    pub fn plan(plan: Value) -> Self {
        Self {
            plan: Some(plan),
            ..Self::default()
        }
    }

    /// Set `yes`, so the daemon builds without waiting for approval.
    pub fn auto_approve(mut self) -> Self {
        self.yes = true;
        self
    }
}

/// What this machine can do for Computer. `GET /api/computer/status`.
#[derive(Debug, Clone, Deserialize)]
pub struct ComputerStatus {
    /// Local computer use is on.
    pub enabled: bool,
    /// `host` (your screen) or `virtual` (the isolated desktop).
    #[serde(default)]
    pub mode: Option<String>,
    /// Display the agent is aimed at, when one is connected.
    #[serde(default)]
    pub display: Option<String>,
    /// How screenshots are taken.
    #[serde(default)]
    pub screenshot_backend: Option<String>,
    /// How the pointer is moved.
    #[serde(default)]
    pub pointer_backend: Option<String>,
    /// How keys are sent.
    #[serde(default)]
    pub keyboard_backend: Option<String>,
    /// What to install when a backend is missing.
    #[serde(default)]
    pub install_hint: Option<String>,
    /// Every other field the daemon sent.
    #[serde(default, flatten)]
    pub extra: Map<String, Value>,
}

/// A frame from `POST /api/computer/screen` or from an action that captured one.
#[derive(Debug, Clone, Deserialize)]
pub struct ComputerScreen {
    /// `image/png` for a full capture.
    pub mime: String,
    /// Base64 image bytes. Absent when a preview reports `unchanged`.
    #[serde(default)]
    pub data: Option<String>,
    /// Text map of the screen, when the daemon made one.
    #[serde(default)]
    pub info: Option<String>,
    /// Hash of a compact preview.
    #[serde(default)]
    pub hash: Option<String>,
    /// The compact preview matched `since_hash`.
    #[serde(default)]
    pub unchanged: bool,
}

/// One Computer session in `GET /api/computer/sessions`.
#[derive(Debug, Clone, Deserialize)]
pub struct ComputerSessionSummary {
    /// Session id.
    pub id: String,
    /// The task the agent was given.
    pub task: String,
    /// `running`, `done`, `failed`, `cancelled`, or `needs_you`.
    #[serde(default)]
    pub status: String,
    /// Provider driving the agent.
    #[serde(default)]
    pub harness: Option<String>,
    /// Model, when one was chosen.
    #[serde(default)]
    pub model: Option<String>,
    /// Tool steps so far.
    #[serde(default)]
    pub step_count: u64,
    /// Agents on the Computer Team.
    #[serde(default)]
    pub agent_count: u64,
    /// Failure text, when the session failed.
    #[serde(default)]
    pub error: Option<String>,
    /// Every other field the daemon sent.
    #[serde(default, flatten)]
    pub extra: Map<String, Value>,
}

/// One Computer agent session, including its steps and the latest screen.
#[derive(Debug, Clone, Deserialize)]
pub struct ComputerSession {
    /// Session id.
    pub id: String,
    /// The task the agent was given.
    pub task: String,
    /// `running`, `done`, `failed`, `cancelled`, or `needs_you`.
    #[serde(default)]
    pub status: String,
    /// Provider driving the agent.
    #[serde(default)]
    pub harness: Option<String>,
    /// Model, when one was chosen.
    #[serde(default)]
    pub model: Option<String>,
    /// What the agent said when it finished.
    #[serde(default)]
    pub final_reply: String,
    /// Text streamed so far.
    #[serde(default)]
    pub stream_text: Option<String>,
    /// Failure text.
    #[serde(default)]
    pub error: Option<String>,
    /// Set when the agent is waiting for a person.
    #[serde(default)]
    pub handoff: Option<Value>,
    /// Last screenshot the agent took.
    #[serde(default)]
    pub latest_screen: Option<ComputerScreen>,
    /// Agents, steps, and every other field the daemon sent.
    #[serde(default, flatten)]
    pub extra: Map<String, Value>,
}

/// Body of `POST /api/computer/sessions`. This starts the Computer agent.
#[derive(Debug, Clone, Serialize)]
pub struct ComputerTask {
    /// What the agent should do.
    pub task: String,
    /// Bot id. The daemon uses its default bot when this is omitted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<String>,
    /// Provider id, such as `grok` or `claude`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    /// Model id for that provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Continue a previous session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_session_id: Option<String>,
    /// Paths of files to hand the agent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<String>,
}

impl ComputerTask {
    /// A task for the default bot and provider.
    pub fn new(task: impl Into<String>) -> Self {
        Self {
            task: task.into(),
            bot_id: None,
            harness: None,
            model: None,
            parent_session_id: None,
            attachments: Vec::new(),
        }
    }

    /// Drive this session with `harness`.
    pub fn harness(mut self, harness: impl Into<String>) -> Self {
        self.harness = Some(harness.into());
        self
    }

    /// Drive this session with `model`.
    pub fn model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }
}

/// `POST /api/computer/act`.
#[derive(Debug, Clone, Deserialize)]
pub struct ComputerActResult {
    /// The action ran.
    pub ok: bool,
    /// What the daemon did.
    pub result: String,
    /// A new frame, when the action asked for one.
    #[serde(default)]
    pub screen: Option<ComputerScreen>,
}

/// HTTP client for one Taskmaster daemon.
///
/// The client is synchronous. A token set here is sent on every request,
/// including health and pair, which do not require one.
pub struct Client {
    base: String,
    token: Option<String>,
    agent: ureq::Agent,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base", &self.base)
            .field("token", &self.token.as_ref().map(|_| "<set>"))
            .finish()
    }
}

impl Client {
    /// Connect to `base_url` with a 30 second timeout.
    ///
    /// `base_url` is the origin only, such as `http://127.0.0.1:8737`. A
    /// trailing slash is dropped.
    pub fn connect(base_url: impl Into<String>) -> Self {
        Self::with_timeout(base_url, Duration::from_secs(30))
    }

    /// [`Client::connect`] with a caller-chosen timeout on connect, read, and write.
    pub fn with_timeout(base_url: impl Into<String>, timeout: Duration) -> Self {
        let agent = ureq::AgentBuilder::new().timeout(timeout).build();
        Self {
            base: base_url.into().trim_end_matches('/').to_string(),
            token: None,
            agent,
        }
    }

    /// Bearer token from [`Client::pair`] or from Connect.
    pub fn set_token(&mut self, token: impl Into<String>) {
        self.token = Some(token.into());
    }

    /// Token currently sent, when one is set.
    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    /// Drop the bearer token.
    pub fn clear_token(&mut self) {
        self.token = None;
    }

    /// `GET /api/health`.
    pub fn health(&self) -> Result<Health, Error> {
        self.call_json("GET", "/api/health", None)
    }

    /// `POST /api/pair`. Returns the device token. Does not store it; call
    /// [`Client::set_token`] with the result.
    ///
    /// `label` is a name the device calls itself. `kind` is `browser`, `phone`,
    /// `desktop`, `machine`, or `agent`. Either may be omitted.
    pub fn pair(&self, code: &str, label: Option<&str>, kind: Option<&str>) -> Result<String, Error> {
        let mut body = Map::new();
        body.insert("code".to_string(), Value::String(code.to_string()));
        if let Some(label) = label {
            body.insert("label".to_string(), Value::String(label.to_string()));
        }
        if let Some(kind) = kind {
            body.insert("kind".to_string(), Value::String(kind.to_string()));
        }
        let parsed: Value = self.call("POST", "/api/pair", Some(&Value::Object(body)))?;
        parsed
            .get("token")
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty())
            .map(str::to_string)
            .ok_or_else(|| Error::Decode("pair response had no token".to_string()))
    }

    /// `GET /api/computer/status`.
    pub fn computer_status(&self) -> Result<ComputerStatus, Error> {
        self.call_json("GET", "/api/computer/status", None)
    }

    /// `POST /api/computer/toggle`. Turns Local computer use on or off.
    pub fn computer_enable(&self, enabled: bool) -> Result<ComputerStatus, Error> {
        let body = serde_json::json!({ "enabled": enabled });
        self.call_json("POST", "/api/computer/toggle", Some(&body))
    }

    /// `POST /api/computer/mode`. `mode` is `host` or `virtual`.
    pub fn computer_mode(&self, mode: &str) -> Result<ComputerStatus, Error> {
        let body = serde_json::json!({ "mode": mode });
        self.call_json("POST", "/api/computer/mode", Some(&body))
    }

    /// `GET /api/computer/sessions`.
    pub fn computer_sessions(&self) -> Result<Vec<ComputerSessionSummary>, Error> {
        let listed: SessionList = self.call_json("GET", "/api/computer/sessions", None)?;
        Ok(listed.sessions)
    }

    /// `POST /api/computer/sessions`. Starts the Computer agent on `task`.
    pub fn computer_start(&self, task: &ComputerTask) -> Result<ComputerSession, Error> {
        let body = serde_json::to_value(task).map_err(|err| Error::Decode(err.to_string()))?;
        self.call_json("POST", "/api/computer/sessions", Some(&body))
    }

    /// `GET /api/computer/sessions/{id}`.
    pub fn computer_session(&self, id: &str) -> Result<ComputerSession, Error> {
        self.call_json("GET", &format!("/api/computer/sessions/{}", encode_segment(id)), None)
    }

    /// `POST /api/computer/sessions/{id}/resume`. `note` is the next instruction.
    pub fn computer_resume(&self, id: &str, note: Option<&str>) -> Result<ComputerSession, Error> {
        let body = match note {
            Some(note) => serde_json::json!({ "note": note }),
            None => serde_json::json!({}),
        };
        self.call_json("POST", &format!("/api/computer/sessions/{}/resume", encode_segment(id)), Some(&body))
    }

    /// `POST /api/computer/sessions/{id}/cancel`. Stops the agent.
    pub fn computer_cancel(&self, id: &str) -> Result<Value, Error> {
        self.call("POST", &format!("/api/computer/sessions/{}/cancel", encode_segment(id)), Some(&serde_json::json!({})))
    }

    /// `POST /api/computer/screen`. PNG bytes are base64 in [`ComputerScreen::data`].
    pub fn computer_screen(&self) -> Result<ComputerScreen, Error> {
        self.call_json("POST", "/api/computer/screen", Some(&serde_json::json!({})))
    }

    /// `POST /api/computer/act`.
    ///
    /// `action` is one of `click`, `click_text`, `type`, `press`, `scroll`, `open_url`,
    /// `open_app`, `switch_app`, `wait`, `batch`, and the other names the daemon accepts.
    /// Coordinates are a 0–1000 grid. `args` holds the fields for that action
    /// (`text`, `url`, `x`, `y`, `key`, …).
    pub fn computer_act(&self, action: &str, args: &[(&str, Value)]) -> Result<ComputerActResult, Error> {
        let mut body = Map::new();
        body.insert("action".to_string(), Value::String(action.to_string()));
        for (key, value) in args {
            body.insert((*key).to_string(), value.clone());
        }
        self.call_json("POST", "/api/computer/act", Some(&Value::Object(body)))
    }

    /// `GET /api/computer/routines`.
    pub fn computer_routines(&self) -> Result<Value, Error> {
        self.call("GET", "/api/computer/routines", None)
    }

    /// `POST /api/computer/routines/{id}/run`. Starts that saved routine now.
    pub fn computer_run_routine(&self, id: &str) -> Result<Value, Error> {
        self.call("POST", &format!("/api/computer/routines/{}/run", encode_segment(id)), Some(&serde_json::json!({})))
    }

    /// `GET /api/runs`.
    pub fn runs(&self) -> Result<RunList, Error> {
        self.call_json("GET", "/api/runs", None)
    }

    /// `GET /api/runs?since=`. `since` is a previous [`RunList::seq`].
    pub fn runs_since(&self, since: u64) -> Result<RunList, Error> {
        self.call_json("GET", &format!("/api/runs?since={since}"), None)
    }

    /// `GET /api/runs/{id}`.
    pub fn run(&self, id: &str) -> Result<RunSummary, Error> {
        self.call_json("GET", &format!("/api/runs/{}", encode_segment(id)), None)
    }

    /// `POST /api/runs`. The daemon answers `202` once the run is started.
    pub fn start(&self, run: &StartRun) -> Result<Accepted, Error> {
        let body = serde_json::to_value(run).map_err(|err| Error::Decode(err.to_string()))?;
        self.call_json("POST", "/api/runs", Some(&body))
    }

    /// `POST /api/runs/{id}/approve`. `note` is read by the master before workers start.
    pub fn approve(&self, id: &str, note: Option<&str>) -> Result<Accepted, Error> {
        self.call_json("POST", &format!("/api/runs/{}/approve", encode_segment(id)), Some(&note_body(note)))
    }

    /// `POST /api/runs/{id}/reject`. A prompt makes the run plan again.
    pub fn reject(&self, id: &str, prompt: Option<&str>) -> Result<Accepted, Error> {
        let body = match prompt {
            Some(prompt) => Value::Object(Map::from_iter([("prompt".to_string(), Value::String(prompt.to_string()))])),
            None => Value::Object(Map::new()),
        };
        self.call_json("POST", &format!("/api/runs/{}/reject", encode_segment(id)), Some(&body))
    }

    /// `POST /api/runs/{id}/resume`.
    pub fn resume(&self, id: &str) -> Result<Accepted, Error> {
        self.call_json("POST", &format!("/api/runs/{}/resume", encode_segment(id)), Some(&Value::Object(Map::new())))
    }

    /// `POST /api/runs/{id}/cancel`.
    pub fn cancel(&self, id: &str) -> Result<Accepted, Error> {
        self.call_json("POST", &format!("/api/runs/{}/cancel", encode_segment(id)), Some(&Value::Object(Map::new())))
    }

    /// `POST /api/runs/{id}/undo`. One commit that puts a merged run's files back.
    pub fn undo(&self, id: &str) -> Result<Value, Error> {
        self.call("POST", &format!("/api/runs/{}/undo", encode_segment(id)), Some(&Value::Object(Map::new())))
    }

    /// `GET /api/runs/{id}/events`. `after` is the previous [`EventPage::next`].
    pub fn events(&self, id: &str, after: Option<u64>) -> Result<EventPage, Error> {
        let id = encode_segment(id);
        let path = match after {
            Some(after) => format!("/api/runs/{id}/events?after={after}"),
            None => format!("/api/runs/{id}/events"),
        };
        self.call_json("GET", &path, None)
    }

    /// `GET /api/projects`.
    pub fn projects(&self) -> Result<Value, Error> {
        self.call("GET", "/api/projects", None)
    }

    /// `GET /api/providers`.
    pub fn providers(&self) -> Result<Value, Error> {
        self.call("GET", "/api/providers", None)
    }

    /// `GET /api/doctor`.
    pub fn doctor(&self) -> Result<Value, Error> {
        self.call("GET", "/api/doctor", None)
    }

    /// Send any daemon route.
    ///
    /// `path` starts with `/`, for example `/api/dictionary?q=button`. `body`
    /// is JSON for requests that have one. An empty success body becomes
    /// [`Value::Null`].
    pub fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, Error> {
        if !path.starts_with('/') || path.contains("://") || path.contains('\0') {
            return Err(Error::Transport(format!("path must start with /: {path}")));
        }
        let url = format!("{}{path}", self.base);
        let mut request = self.agent.request(method, &url);
        if let Some(token) = &self.token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let result = match body {
            Some(body) => request.send_json(body),
            None => request.call(),
        };
        match result {
            Ok(response) => read_value(response),
            Err(ureq::Error::Status(status, response)) => Err(status_error(status, response)),
            Err(err) => Err(Error::Transport(err.to_string())),
        }
    }

    fn call_json<T: DeserializeOwned>(&self, method: &str, path: &str, body: Option<&Value>) -> Result<T, Error> {
        let value = self.call(method, path, body)?;
        serde_json::from_value(value).map_err(|err| Error::Decode(err.to_string()))
    }
}

#[derive(Deserialize)]
struct SessionList {
    sessions: Vec<ComputerSessionSummary>,
}

fn note_body(note: Option<&str>) -> Value {
    match note {
        Some(note) => Value::Object(Map::from_iter([("note".to_string(), Value::String(note.to_string()))])),
        None => Value::Object(Map::new()),
    }
}

fn read_value(response: ureq::Response) -> Result<Value, Error> {
    let text = response.into_string().map_err(|err| Error::Transport(err.to_string()))?;
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|err| Error::Decode(err.to_string()))
}

fn status_error(status: u16, response: ureq::Response) -> Error {
    let text = response.into_string().unwrap_or_default();
    let message = serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|value| value.get("error").and_then(Value::as_str).map(str::to_string))
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                format!("HTTP {status}")
            } else {
                trimmed.to_string()
            }
        });
    Error::Status { status, message }
}

/// Percent-encode a path segment. Run ids are letters, digits, `_`, and `-`;
/// anything else is encoded so it cannot change the path.
fn encode_segment(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for byte in id.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_keeps_fields_it_does_not_name() {
        let raw = r#"{"id":"run-1","phase":"planning","needs_you":false,"active":true,"cancelled":false,"pages":[],"prompt":"hi","spent":{"cost_usd":0}}"#;
        let run: RunSummary = serde_json::from_str(raw).unwrap();
        assert_eq!(run.id, "run-1");
        assert_eq!(run.prompt(), Some("hi"));
        assert!(run.extra.get("spent").is_some());
    }

    #[test]
    fn start_omits_empty_fields() {
        let body = serde_json::to_value(StartRun::prompt("Add a button").auto_approve()).unwrap();
        assert_eq!(body["prompt"], "Add a button");
        assert_eq!(body["yes"], true);
        assert!(body.get("roles").is_none());
        assert!(body.get("plan").is_none());
    }

    #[test]
    fn encodes_a_slash_in_a_run_id() {
        assert_eq!(encode_segment("run/1"), "run%2F1");
    }
}
