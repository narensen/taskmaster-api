# taskmaster-api

Client for a [Taskmaster](https://github.com/narensen/Taskmaster) daemon running on your machine.

`tm serve .` listens on `http://127.0.0.1:8737`. `GET /api/health` and `POST /api/pair` need no token. Every other `/api` route needs `Authorization: Bearer <token>`.

```python
from taskmaster_api import Taskmaster

tm = Taskmaster()
tm.set_token(tm.pair("ABCD", label="laptop", kind="agent"))

accepted = tm.start("Add a command palette", yes=True)
page = tm.events(accepted["id"])
print(page["next"])
```

`0.1.0` covers health, pairing, projects, providers, doctor, and the run lifecycle: list, get, start, approve, reject, resume, cancel, undo, and events. `call(method, path, body)` sends any other route and returns the JSON value.

```python
doctor = tm.doctor()
dictionary = tm.call("GET", "/api/dictionary?q=button")
```

The standard library is the only dependency. The same client is published for Rust (`cargo add taskmaster-api`) and JavaScript (`npm install taskmaster-api`).

MIT © 2026 Naren Sengodan
