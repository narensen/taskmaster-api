# taskmaster-api

Client for the [Taskmaster](https://github.com/narensen/Taskmaster) Computer agent running on your machine.

Computer is off until you turn it on. This client turns it on, starts an agent on a task, steers that session, stops it, and can send one screen action itself (`click_text`, `type`, `open_url`, and the other actions the daemon accepts).

`tm serve .` listens on `http://127.0.0.1:8737`. Pair with the code the daemon prints, or with a Connect token. Everything under `/api` except health and pair needs `Authorization: Bearer <token>`.

```python
from taskmaster_api import Taskmaster

tm = Taskmaster()
tm.set_token(tm.pair("ABCD", label="laptop", kind="agent"))
tm.computer_enable(True)
session = tm.computer_start("Open Chrome and search for the weather")
print(session["id"], session["status"])
```

`0.4.0` builds the Rust client into the JavaScript and Python packages. One implementation serves crates.io, npm, and PyPI. The published Node addon and Python wheel are Linux x86_64 and need glibc 2.34 or newer. `0.3.1` connects every provider Taskmaster knows: `claude`, `agy`, `grok`, `codex`, `opencode`, and `openrouter`. Computer stays the main surface.

```python
for provider in ("claude", "agy", "grok", "codex", "opencode"):
    tm.connect_provider(provider)
tm.connect_provider("openrouter", api_key="sk-...")
tm.connect_mcp("linear", "npx", args=["-y", "mcp-remote"], secret_env={"LINEAR_API_KEY": "..."})
session = tm.make_pptx("Q4 plan", "Three slides: goal, plan, ask")
print(tm.docs())
```

| Language | Directory | Package |
| --- | --- | --- |
| Rust | [`rust`](rust) | `cargo add taskmaster-api` |
| JavaScript | [`js`](js) | `npm install taskmaster-api` |
| Python | [`python`](python) | `pip install taskmaster-api` |

```bash
cargo test --manifest-path rust/Cargo.toml
npm test --prefix js
PYTHONPATH=python/src python3 python/tests/test_client.py
```

MIT © 2026 Naren Sengodan
