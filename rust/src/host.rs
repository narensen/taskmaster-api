//! One entry point for the Node and Python builds of this crate.
use std::panic::{catch_unwind, AssertUnwindSafe};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

use crate::{Client, ComputerTask, Error, McpConnect, StartRun, DEFAULT_BASE_URL, PROVIDERS, PROVIDER_INFO, VERSION};

impl Client {
    /// Run one client method.
    ///
    /// `op` is the snake_case method name. `payload` is a JSON array of arguments.
    /// The Node addon and the Python extension both call this, then [`host_envelope`].
    pub fn invoke(&mut self, op: &str, payload: &str) -> Result<Value, Error> {
        let args = parse_args(payload)?;
        match op {
            "health" => as_json(self.health()?),
            "pair" => {
                let code = req_str(&args, 0, op)?;
                let label = opt_str(&args, 1)?;
                let kind = opt_str(&args, 2)?;
                Ok(Value::String(self.pair(&code, label.as_deref(), kind.as_deref())?))
            }
            "set_token" => {
                self.set_token(req_str(&args, 0, op)?);
                Ok(Value::Null)
            }
            "token" => Ok(self.token().map_or(Value::Null, |token| Value::String(token.to_string()))),
            "clear_token" => {
                self.clear_token();
                Ok(Value::Null)
            }
            "computer_status" => as_json(self.computer_status()?),
            "computer_enable" => as_json(self.computer_enable(req_bool(&args, 0, op)?)?),
            "computer_mode" => as_json(self.computer_mode(&req_str(&args, 0, op)?)?),
            "computer_sessions" => as_json(self.computer_sessions()?),
            "computer_start" => as_json(self.computer_start(&computer_task(&args, op)?)?),
            "computer_session" => as_json(self.computer_session(&req_str(&args, 0, op)?)?),
            "computer_resume" => as_json(self.computer_resume(&req_str(&args, 0, op)?, opt_str(&args, 1)?.as_deref())?),
            "computer_cancel" => self.computer_cancel(&req_str(&args, 0, op)?),
            "computer_screen" => as_json(self.computer_screen()?),
            "computer_act" => {
                let action = req_str(&args, 0, op)?;
                let fields = object_pairs(args.get(1));
                let borrowed: Vec<(&str, Value)> = fields.iter().map(|(key, value)| (key.as_str(), value.clone())).collect();
                as_json(self.computer_act(&action, &borrowed)?)
            }
            "computer_routines" => self.computer_routines(),
            "computer_run_routine" => self.computer_run_routine(&req_str(&args, 0, op)?),
            "builtin_mcp_url" => Ok(Value::String(self.builtin_mcp_url())),
            "mcp_servers" => as_json(self.mcp_servers()?),
            "connect_mcp" => as_json(self.connect_mcp(&decode_at::<McpConnect>(&args, 0, op)?)?),
            "disconnect_mcp" => self.disconnect_mcp(&req_str(&args, 0, op)?),
            "docs" => as_json(self.docs()?),
            "doc" => as_json(self.doc(&req_str(&args, 0, op)?)?),
            "upload_doc" => as_json(self.upload_doc(&req_str(&args, 0, op)?, &req_str(&args, 1, op)?)?),
            "open_doc" => self.open_doc(&req_str(&args, 0, op)?),
            "make_pptx" => as_json(self.make_pptx(&req_str(&args, 0, op)?, opt_str(&args, 1)?.as_deref())?),
            "make_docx" => as_json(self.make_docx(&req_str(&args, 0, op)?, opt_str(&args, 1)?.as_deref())?),
            "setup" => self.setup(),
            "connect_provider" => self.connect_provider(&req_str(&args, 0, op)?, opt_str(&args, 1)?.as_deref()),
            "runs" => as_json(self.runs()?),
            "runs_since" => as_json(self.runs_since(req_u64(&args, 0, op)?)?),
            "run" => as_json(self.run(&req_str(&args, 0, op)?)?),
            "start" => as_json(self.start(&decode_at::<StartRun>(&args, 0, op)?)?),
            "approve" => as_json(self.approve(&req_str(&args, 0, op)?, opt_str(&args, 1)?.as_deref())?),
            "reject" => as_json(self.reject(&req_str(&args, 0, op)?, opt_str(&args, 1)?.as_deref())?),
            "resume" => as_json(self.resume(&req_str(&args, 0, op)?)?),
            "cancel" => as_json(self.cancel(&req_str(&args, 0, op)?)?),
            "undo" => self.undo(&req_str(&args, 0, op)?),
            "events" => as_json(self.events(&req_str(&args, 0, op)?, opt_u64(&args, 1)?)?),
            "projects" => self.projects(),
            "providers" => self.providers(),
            "doctor" => self.doctor(),
            "call" => {
                let method = req_str(&args, 0, op)?;
                let path = req_str(&args, 1, op)?;
                let body = args.get(2).filter(|value| !value.is_null());
                self.call(&method, &path, body)
            }
            _ => Err(Error::Decode(format!("unknown operation `{op}`"))),
        }
    }
}

/// JSON description of the package the hosted builds show as constants.
pub fn host_meta() -> Value {
    let provider_info = PROVIDER_INFO
        .iter()
        .map(|info| serde_json::json!({ "id": info.id, "name": info.name, "api_key": info.api_key }))
        .collect::<Vec<_>>();
    serde_json::json!({
        "version": VERSION,
        "default_base_url": DEFAULT_BASE_URL,
        "providers": PROVIDERS,
        "provider_info": provider_info,
    })
}

/// `{"ok":true,"value":...}` or `{"ok":false,"status":N,"message":"..."}`.
pub fn host_envelope(result: Result<Value, Error>) -> String {
    match result {
        Ok(value) => serde_json::json!({ "ok": true, "value": value }).to_string(),
        Err(err) => {
            let (status, message) = match err {
                Error::Status { status, message } => (status, message),
                Error::Transport(message) | Error::Decode(message) => (0, message),
            };
            serde_json::json!({ "ok": false, "status": status, "message": message }).to_string()
        }
    }
}

/// [`Client::invoke`] plus a panic catch, encoded as [`host_envelope`].
pub fn host_call(client: &mut Client, op: &str, payload: &str) -> String {
    let result = catch_unwind(AssertUnwindSafe(|| client.invoke(op, payload)));
    match result {
        Ok(value) => host_envelope(value),
        Err(_) => host_envelope(Err(Error::Transport("the client panicked".to_string()))),
    }
}

fn as_json<T: Serialize>(value: T) -> Result<Value, Error> {
    serde_json::to_value(value).map_err(|err| Error::Decode(err.to_string()))
}

fn parse_args(payload: &str) -> Result<Vec<Value>, Error> {
    if payload.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(payload).map_err(|err| Error::Decode(format!("arguments were not a JSON array: {err}")))
}

fn req_str(args: &[Value], index: usize, op: &str) -> Result<String, Error> {
    match args.get(index) {
        Some(Value::String(text)) => Ok(text.clone()),
        _ => Err(Error::Decode(format!("{op} argument {index} must be a string"))),
    }
}

fn opt_str(args: &[Value], index: usize) -> Result<Option<String>, Error> {
    match args.get(index) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(Error::Decode(format!("argument {index} must be a string or null"))),
    }
}

fn req_bool(args: &[Value], index: usize, op: &str) -> Result<bool, Error> {
    match args.get(index).and_then(Value::as_bool) {
        Some(value) => Ok(value),
        None => Err(Error::Decode(format!("{op} argument {index} must be a boolean"))),
    }
}

fn req_u64(args: &[Value], index: usize, op: &str) -> Result<u64, Error> {
    match args.get(index).and_then(Value::as_u64) {
        Some(value) => Ok(value),
        None => Err(Error::Decode(format!("{op} argument {index} must be a number"))),
    }
}

fn opt_u64(args: &[Value], index: usize) -> Result<Option<u64>, Error> {
    match args.get(index) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_u64().map(Some).ok_or_else(|| Error::Decode(format!("argument {index} must be a number or null"))),
    }
}

fn decode_at<T: DeserializeOwned>(args: &[Value], index: usize, op: &str) -> Result<T, Error> {
    let value = args.get(index).cloned().ok_or_else(|| Error::Decode(format!("{op} is missing argument {index}")))?;
    serde_json::from_value(value).map_err(|err| Error::Decode(err.to_string()))
}

fn computer_task(args: &[Value], op: &str) -> Result<ComputerTask, Error> {
    match args.first() {
        Some(Value::String(task)) => Ok(ComputerTask::new(task)),
        Some(Value::Object(_)) => decode_at(args, 0, op),
        _ => Err(Error::Decode(format!("{op} argument 0 must be a task string or object"))),
    }
}

fn object_pairs(value: Option<&Value>) -> Vec<(String, Value)> {
    match value {
        Some(Value::Object(map)) => map.iter().map(|(key, item)| (key.clone(), item.clone())).collect(),
        _ => Vec::new(),
    }
}
