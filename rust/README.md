# taskmaster-api

Client for a [Taskmaster](https://github.com/narensen/Taskmaster) daemon running on your machine.

`tm serve .` listens on `http://127.0.0.1:8737`. `GET /api/health` and `POST /api/pair` need no token. Every other `/api` route needs `Authorization: Bearer <token>`.

```rust
use taskmaster_api::{Client, StartRun, DEFAULT_BASE_URL};

let mut tm = Client::connect(DEFAULT_BASE_URL);
let token = tm.pair("ABCD", Some("laptop"), Some("agent"))?;
tm.set_token(token);

let accepted = tm.start(&StartRun::prompt("Add a command palette").auto_approve())?;
let page = tm.events(&accepted.id, None)?;
println!("{}", page.next);
```

`0.1.0` types health, pairing, projects, providers, doctor, and the run lifecycle: list, get, start, approve, reject, resume, cancel, undo, and events. [`Client::call`](https://docs.rs/taskmaster-api) sends any other route and returns the JSON body.

```rust
let doctor = tm.doctor()?;
let dictionary = tm.call("GET", "/api/dictionary?q=button", None)?;
```

The same client is published for JavaScript (`npm install taskmaster-api`) and Python (`pip install taskmaster-api`).

MIT © 2026 Naren Sengodan
