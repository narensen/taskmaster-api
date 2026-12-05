# taskmaster-api

Client for the [Taskmaster](https://github.com/narensen/Taskmaster) Computer agent running on your machine. This package loads the Rust client compiled for Linux x86_64 (glibc 2.34 or newer).

`tm serve .` listens on `http://127.0.0.1:8737`. Pair first. Computer stays off until `computer_enable(True)`.

```python
from taskmaster_api import Taskmaster

tm = Taskmaster()
tm.set_token(tm.pair("ABCD", label="laptop", kind="agent"))
tm.computer_enable(True)

session = tm.computer_start("Open Chrome and search for the weather")
tm.computer_resume(session["id"], "Read the first forecast")
tm.computer_cancel(session["id"])
```

`computer_act` sends one action on the 0–1000 screen grid. `computer_mode("virtual")` aims the agent at the isolated desktop.

```python
acted = tm.computer_act("open_url", url="https://example.com", capture_after=True)
print(acted["result"])
```

Connect a provider, save an MCP server, or start a deck. `builtin_mcp_url()` is the daemon's own `/mcp`, which already has Computer and the document tools.

```python
for provider in ("claude", "agy", "grok", "codex", "opencode"):
    tm.connect_provider(provider)
tm.connect_provider("openrouter", api_key="sk-...")
tm.connect_mcp("linear", "npx", args=["-y", "mcp-remote"], secret_env={"LINEAR_API_KEY": "..."})
session = tm.make_pptx("Q4 plan", "Three slides: goal, plan, ask")
print(tm.docs())
```

The standard library is the only dependency. Coding-run methods (`start`, `approve`, `events`) remain. `call(method, path, body)` sends any other route.

The same client is published for Rust (`cargo add taskmaster-api`) and JavaScript (`npm install taskmaster-api`).

MIT © 2026 Naren Sengodan
