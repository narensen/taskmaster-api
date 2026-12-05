# taskmaster-api

Clients for a [Taskmaster](https://github.com/narensen/Taskmaster) daemon running on your machine.

`tm serve .` listens on `http://127.0.0.1:8737`. `GET /api/health` and `POST /api/pair` need no token. Every other `/api` route needs `Authorization: Bearer <token>`. Pair with the code the daemon prints, or with a Connect token.

`0.1.0` covers health, pairing, projects, providers, doctor, and the run lifecycle: list, get, start, approve, reject, resume, cancel, undo, and events. `call(method, path, body)` sends any other route.

| Language | Directory | Package |
| --- | --- | --- |
| Rust | [`rust`](rust) | `cargo add taskmaster-api` |
| JavaScript | [`js`](js) | `npm install taskmaster-api` |
| Python | [`python`](python) | `pip install taskmaster-api` |

The package name is `taskmaster-api` on [crates.io](https://crates.io/crates/taskmaster-api), [npm](https://www.npmjs.com/package/taskmaster-api), and [PyPI](https://pypi.org/project/taskmaster-api/). `taskmaster` is already used by other projects on those indexes.

```bash
cargo test --manifest-path rust/Cargo.toml
npm test --prefix js
PYTHONPATH=python/src python3 python/tests/test_client.py
```

MIT © 2026 Naren Sengodan
