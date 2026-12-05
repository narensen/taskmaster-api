# taskmaster-api

Client for a [Taskmaster](https://github.com/narensen/Taskmaster) daemon running on your machine.

`tm serve .` listens on `http://127.0.0.1:8737`. `GET /api/health` and `POST /api/pair` need no token. Every other `/api` route needs `Authorization: Bearer <token>`.

```js
import { Taskmaster } from "taskmaster-api";

const tm = new Taskmaster();
tm.setToken(await tm.pair("ABCD", { label: "laptop", kind: "agent" }));

const accepted = await tm.start({ prompt: "Add a command palette", yes: true });
const page = await tm.events(accepted.id);
console.log(page.next);
```

`0.1.0` covers health, pairing, projects, providers, doctor, and the run lifecycle: list, get, start, approve, reject, resume, cancel, undo, and events. `call(method, path, body)` sends any other route and returns the JSON body.

```js
const doctor = await tm.doctor();
const dictionary = await tm.call("GET", "/api/dictionary?q=button");
```

Requires Node 18 or newer (uses `fetch`). The same client is published for Rust (`cargo add taskmaster-api`) and Python (`pip install taskmaster-api`).

MIT © 2026 Naren Sengodan
