//! Python extension. The HTTP client is the `taskmaster-api` crate.
use std::time::Duration;

use pyo3::prelude::*;
use taskmaster_api::{host_call, host_meta, Client, DEFAULT_BASE_URL};

#[pyclass]
struct Native {
    inner: Client,
}

#[pymethods]
impl Native {
    #[new]
    fn new(base_url: &str, timeout_ms: u64) -> Self {
        let base = if base_url.is_empty() { DEFAULT_BASE_URL.to_string() } else { base_url.to_string() };
        let inner = if timeout_ms == 0 { Client::connect(base) } else { Client::with_timeout(base, Duration::from_millis(timeout_ms)) };
        Self { inner }
    }

    fn invoke(&mut self, py: Python<'_>, op: &str, payload: &str) -> String {
        // The test server, and any other Python thread, runs while this request is in flight.
        py.detach(|| host_call(&mut self.inner, op, payload))
    }
}

/// Package version, default origin, and the provider list.
#[pyfunction]
fn meta() -> String {
    host_meta().to_string()
}

#[pymodule]
fn native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Native>()?;
    m.add_function(wrap_pyfunction!(meta, m)?)?;
    Ok(())
}
