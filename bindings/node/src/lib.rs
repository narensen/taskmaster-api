//! Node addon. The HTTP client is the `taskmaster-api` crate.
use std::sync::{Arc, Mutex};

use napi::bindgen_prelude::AsyncTask;
use napi::{Env, Result, Task};
use napi_derive::napi;
use taskmaster_api::{host_call, host_meta, Client, DEFAULT_BASE_URL};

#[napi]
pub struct Taskmaster {
    inner: Arc<Mutex<Client>>,
}

/// One client call, run off the Node event loop so a local server can answer.
pub struct InvokeTask {
    client: Arc<Mutex<Client>>,
    op: String,
    payload: String,
}

impl Task for InvokeTask {
    type Output = String;
    type JsValue = String;

    fn compute(&mut self) -> Result<Self::Output> {
        let mut client = self.client.lock().unwrap_or_else(|err| err.into_inner());
        Ok(host_call(&mut client, &self.op, &self.payload))
    }

    fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(output)
    }
}

#[napi]
impl Taskmaster {
    /// `baseUrl` is the daemon origin. `timeoutMs` is the connect and read timeout.
    #[napi(constructor)]
    pub fn new(base_url: Option<String>, timeout_ms: Option<u32>) -> Self {
        let base = base_url.filter(|value| !value.is_empty()).unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        let inner = match timeout_ms {
            Some(ms) if ms > 0 => Client::with_timeout(base, std::time::Duration::from_millis(u64::from(ms))),
            _ => Client::connect(base),
        };
        Self { inner: Arc::new(Mutex::new(inner)) }
    }

    /// Run one Rust client method off the event loop. `payload` is a JSON array.
    /// The promise resolves to a JSON envelope.
    #[napi]
    pub fn invoke(&self, op: String, payload: String) -> AsyncTask<InvokeTask> {
        AsyncTask::new(InvokeTask {
            client: Arc::clone(&self.inner),
            op,
            payload,
        })
    }

    /// Same as [`Taskmaster::invoke`] on this thread. Used for token and URL helpers that do no I/O.
    #[napi]
    pub fn invoke_sync(&self, op: String, payload: String) -> String {
        let mut client = self.inner.lock().unwrap_or_else(|err| err.into_inner());
        host_call(&mut client, &op, &payload)
    }
}

/// Package version, default origin, and the provider list.
#[napi]
pub fn meta() -> String {
    host_meta().to_string()
}
