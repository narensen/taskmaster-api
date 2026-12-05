# taskmaster-api

Client for the [Taskmaster](https://github.com/narensen/Taskmaster) Computer agent running on your machine. The JavaScript and Python packages are this crate, compiled and loaded by a thin wrapper.

`tm serve .` listens on `http://127.0.0.1:8737`. Pair first. Computer stays off until `computer_enable(true)`.

```rust
use taskmaster_api::{Client, ComputerTask, DEFAULT_BASE_URL};

let mut tm = Client::connect(DEFAULT_BASE_URL);
tm.set_token(tm.pair("ABCD", Some("laptop"), Some("agent"))?);
tm.computer_enable(true)?;

let session = tm.computer_start(&ComputerTask::new("Open Chrome and search for the weather"))?;
let later = tm.computer_session(&session.id)?;
tm.computer_resume(&session.id, Some("Read the first forecast"))?;
tm.computer_cancel(&session.id)?;
```

`computer_act` sends one action on the 0–1000 screen grid. `computer_mode("virtual")` aims the agent at the isolated desktop.

```rust
let acted = tm.computer_act("click_text", &[("text", serde_json::json!("Search"))])?;
println!("{}", acted.result);
```

Connect a provider, save an MCP server, or start a deck. `builtin_mcp_url` is the daemon's own `/mcp`, which already has Computer and the document tools.

```rust
for provider in ["claude", "agy", "grok", "codex", "opencode"] {
    tm.connect_provider(provider, None)?;
}
tm.connect_provider("openrouter", Some("sk-..."))?;
let mut linear = taskmaster_api::McpConnect::new("linear", "npx");
linear.args = vec!["-y".into(), "mcp-remote".into()];
linear.secret_env.insert("LINEAR_API_KEY".into(), "...".into());
tm.connect_mcp(&linear)?;
let deck = tm.make_pptx("Q4 plan", Some("Three slides: goal, plan, ask"))?;
println!("{}", deck.id);
```

Coding-run methods (`start`, `approve`, `events`) remain. [`Client::call`](https://docs.rs/taskmaster-api) sends any other route.

The same client is published for JavaScript (`npm install taskmaster-api`) and Python (`pip install taskmaster-api`).

MIT © 2026 Naren Sengodan
