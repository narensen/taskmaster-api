# taskmaster-api

Client for the [Taskmaster](https://github.com/narensen/Taskmaster) Computer agent running on your machine. This package loads the Rust client compiled for Linux x86_64 (glibc 2.34 or newer).

`tm serve .` listens on `http://127.0.0.1:8737`. Pair first. Computer stays off until `computerEnable(true)`.

```js
import { Taskmaster } from "taskmaster-api";

const tm = new Taskmaster();
tm.setToken(await tm.pair("ABCD", { label: "laptop", kind: "agent" }));
await tm.computerEnable(true);

const session = await tm.computerStart("Open Chrome and search for the weather");
await tm.computerResume(session.id, "Read the first forecast");
await tm.computerCancel(session.id);
```

`computerAct` sends one action on the 0–1000 screen grid. `computerMode("virtual")` aims the agent at the isolated desktop.

```js
const acted = await tm.computerAct("click_text", { text: "Search" });
console.log(acted.result);
```

Connect a provider, save an MCP server, or start a deck. `builtinMcpUrl()` is the daemon's own `/mcp`, which already has Computer and the document tools.

```js
for (const provider of ["claude", "agy", "grok", "codex", "opencode"]) {
  await tm.connectProvider(provider);
}
await tm.connectProvider("openrouter", "sk-...");
await tm.connectMcp({
  name: "linear",
  command: "npx",
  args: ["-y", "mcp-remote"],
  secret_env: { LINEAR_API_KEY: "..." },
});
const deck = await tm.makePptx("Q4 plan", "Three slides: goal, plan, ask");
console.log(await tm.docs());
```

Requires Node 18 or newer. Coding-run methods (`start`, `approve`, `events`) remain. `call(method, path, body)` sends any other route.

The same client is published for Rust (`cargo add taskmaster-api`) and Python (`pip install taskmaster-api`).

MIT © 2026 Naren Sengodan
