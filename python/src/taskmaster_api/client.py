"""HTTP client for one Taskmaster daemon.

``tm serve .`` listens on ``http://127.0.0.1:8737``. Health and pair need no
token. Every other ``/api`` route needs ``Authorization: Bearer <token>``.
"""

from __future__ import annotations

import json
import urllib.error
import urllib.request
from typing import Any, Mapping, Optional

DEFAULT_BASE_URL = "http://127.0.0.1:8737"
VERSION = "0.3.1"

# Provider ids Taskmaster installs and signs in, in the app's order.
# The five CLIs install and sign in. OpenRouter connects with an API key.
PROVIDERS = ("claude", "agy", "grok", "codex", "opencode", "openrouter")
PROVIDER_INFO = (
    {"id": "claude", "name": "Claude Code", "api_key": False},
    {"id": "agy", "name": "Antigravity", "api_key": False},
    {"id": "grok", "name": "Grok Build", "api_key": False},
    {"id": "codex", "name": "Codex", "api_key": False},
    {"id": "opencode", "name": "OpenCode", "api_key": False},
    {"id": "openrouter", "name": "OpenRouter", "api_key": True},
)


class TaskmasterError(Exception):
    """The daemon refused the request, or the response was not usable JSON.

    ``status`` is ``0`` when no HTTP response arrived.
    """

    def __init__(self, status: int, message: str) -> None:
        super().__init__(message)
        self.status = status
        self.message = message


class Taskmaster:
    """Synchronous client. A token set here is sent on every request."""

    def __init__(self, base_url: str = DEFAULT_BASE_URL, token: Optional[str] = None, timeout: float = 30) -> None:
        self.base_url = base_url.rstrip("/")
        self.token = token
        self.timeout = timeout

    def with_token(self, token: str) -> "Taskmaster":
        """A new client with the same origin and a different token."""
        return Taskmaster(self.base_url, token, self.timeout)

    def set_token(self, token: str) -> None:
        self.token = token

    def clear_token(self) -> None:
        self.token = None

    def health(self) -> dict[str, Any]:
        """``GET /api/health``."""
        return self._object(self.call("GET", "/api/health"))

    def pair(self, code: str, label: Optional[str] = None, kind: Optional[str] = None) -> str:
        """``POST /api/pair``. Returns the device token and does not store it.

        ``kind`` is ``browser``, ``phone``, ``desktop``, ``machine``, or ``agent``.
        """
        body: dict[str, str] = {"code": code}
        if label:
            body["label"] = label
        if kind:
            body["kind"] = kind
        parsed = self._object(self.call("POST", "/api/pair", body))
        token = parsed.get("token")
        if not isinstance(token, str) or not token:
            raise TaskmasterError(0, "pair response had no token")
        return token

    def computer_status(self) -> dict[str, Any]:
        """``GET /api/computer/status``."""
        return self._object(self.call("GET", "/api/computer/status"))

    def computer_enable(self, enabled: bool) -> dict[str, Any]:
        """``POST /api/computer/toggle``. Turns Local computer use on or off."""
        return self._object(self.call("POST", "/api/computer/toggle", {"enabled": enabled}))

    def computer_mode(self, mode: str) -> dict[str, Any]:
        """``POST /api/computer/mode``. ``mode`` is ``host`` or ``virtual``."""
        return self._object(self.call("POST", "/api/computer/mode", {"mode": mode}))

    def computer_sessions(self) -> list[Any]:
        """``GET /api/computer/sessions``."""
        listed = self._object(self.call("GET", "/api/computer/sessions"))
        sessions = listed.get("sessions")
        if not isinstance(sessions, list):
            raise TaskmasterError(0, "sessions response had no list")
        return sessions

    def computer_start(
        self,
        task: str,
        *,
        bot_id: Optional[str] = None,
        harness: Optional[str] = None,
        model: Optional[str] = None,
        parent_session_id: Optional[str] = None,
        attachments: Optional[list[str]] = None,
    ) -> dict[str, Any]:
        """``POST /api/computer/sessions``. Starts the Computer agent on ``task``."""
        body: dict[str, Any] = {"task": task}
        if bot_id is not None:
            body["bot_id"] = bot_id
        if harness is not None:
            body["harness"] = harness
        if model is not None:
            body["model"] = model
        if parent_session_id is not None:
            body["parent_session_id"] = parent_session_id
        if attachments:
            body["attachments"] = attachments
        return self._object(self.call("POST", "/api/computer/sessions", body))

    def computer_session(self, session_id: str) -> dict[str, Any]:
        """``GET /api/computer/sessions/{id}``."""
        return self._object(self.call("GET", f"/api/computer/sessions/{_segment(session_id)}"))

    def computer_resume(self, session_id: str, note: Optional[str] = None) -> dict[str, Any]:
        """``POST /api/computer/sessions/{id}/resume``. ``note`` is the next instruction."""
        body: dict[str, Any] = {"note": note} if note else {}
        return self._object(self.call("POST", f"/api/computer/sessions/{_segment(session_id)}/resume", body))

    def computer_cancel(self, session_id: str) -> Any:
        """``POST /api/computer/sessions/{id}/cancel``. Stops the agent."""
        return self.call("POST", f"/api/computer/sessions/{_segment(session_id)}/cancel", {})

    def computer_screen(self) -> dict[str, Any]:
        """``POST /api/computer/screen``. ``data`` is base64 PNG bytes."""
        return self._object(self.call("POST", "/api/computer/screen", {}))

    def computer_act(self, action: str, **args: Any) -> dict[str, Any]:
        """``POST /api/computer/act``.

        ``action`` is ``click``, ``click_text``, ``type``, ``press``, ``open_url``,
        ``open_app``, and the other names the daemon accepts. Coordinates are a
        0–1000 grid.
        """
        return self._object(self.call("POST", "/api/computer/act", {"action": action, **args}))

    def computer_routines(self) -> Any:
        """``GET /api/computer/routines``."""
        return self.call("GET", "/api/computer/routines")

    def computer_run_routine(self, routine_id: str) -> Any:
        """``POST /api/computer/routines/{id}/run``."""
        return self.call("POST", f"/api/computer/routines/{_segment(routine_id)}/run", {})

    def builtin_mcp_url(self) -> str:
        """URL of the daemon's own MCP endpoint.

        Agents already get this server. It carries the dictionary, Computer,
        and the document tools. ``connect_mcp`` adds another server.
        """
        return f"{self.base_url}/mcp"

    def mcp_servers(self) -> list[Any]:
        """``GET /api/mcp``. User MCP servers saved for this project."""
        listed = self._object(self.call("GET", "/api/mcp"))
        servers = listed.get("servers")
        if not isinstance(servers, list):
            raise TaskmasterError(0, "mcp response had no list")
        return servers

    def connect_mcp(
        self,
        name: str,
        command: str,
        *,
        args: Optional[list[str]] = None,
        env: Optional[Mapping[str, str]] = None,
        secret_env: Optional[Mapping[str, str]] = None,
        roles: Optional[list[str]] = None,
        enabled: Optional[bool] = None,
        require_approval: Optional[bool] = None,
    ) -> dict[str, Any]:
        """``POST /api/mcp``. Adds or replaces a user MCP server.

        ``secret_env`` values go to the OS keychain. The daemon does not echo them.
        """
        body: dict[str, Any] = {"name": name, "command": command}
        if args:
            body["args"] = args
        if env:
            body["env"] = dict(env)
        if secret_env:
            body["secret_env"] = dict(secret_env)
        if roles:
            body["roles"] = roles
        if enabled is not None:
            body["enabled"] = enabled
        if require_approval is not None:
            body["require_approval"] = require_approval
        saved = self._object(self.call("POST", "/api/mcp", body))
        server = saved.get("server")
        if not isinstance(server, dict):
            raise TaskmasterError(0, "mcp response had no server")
        return server

    def disconnect_mcp(self, name: str) -> Any:
        """``POST /api/mcp/{name}/remove``."""
        return self.call("POST", f"/api/mcp/{_segment(name)}/remove", {})

    def docs(self) -> list[Any]:
        """``GET /api/computer/docs``."""
        listed = self._object(self.call("GET", "/api/computer/docs"))
        docs = listed.get("docs")
        if not isinstance(docs, list):
            raise TaskmasterError(0, "docs response had no list")
        return docs

    def doc(self, doc_id: str) -> dict[str, Any]:
        """``GET /api/computer/docs/{id}``."""
        return self._object(self.call("GET", f"/api/computer/docs/{_segment(doc_id)}"))

    def upload_doc(self, name: str, data_base64: str) -> dict[str, Any]:
        """``POST /api/computer/files``. ``data_base64`` is the file bytes."""
        return self._object(self.call("POST", "/api/computer/files", {"name": name, "data_base64": data_base64}))

    def open_doc(self, doc_id: str) -> Any:
        """``POST /api/computer/docs/{id}/open``. Opens the file in the host's default app."""
        return self.call("POST", f"/api/computer/docs/{_segment(doc_id)}/open", {})

    def make_pptx(self, title: str, brief: Optional[str] = None) -> dict[str, Any]:
        """Start a Computer session that builds a PowerPoint with ``doc_create_pptx``."""
        return self.computer_start(_document_task("PowerPoint", "doc_create_pptx", title, brief))

    def make_docx(self, title: str, brief: Optional[str] = None) -> dict[str, Any]:
        """Start a Computer session that builds a Word document with ``doc_create_docx``."""
        return self.computer_start(_document_task("Word document", "doc_create_docx", title, brief))

    def setup(self) -> dict[str, Any]:
        """``GET /api/setup``. Each provider's install and sign-in state, plus runtimes and jobs."""
        return self._object(self.call("GET", "/api/setup"))

    def connect_provider(self, provider_id: str, api_key: Optional[str] = None) -> Any:
        """Connect any Taskmaster provider in one call.

        The ids are ``PROVIDERS``: ``claude``, ``agy``, ``grok``, ``codex``,
        ``opencode``, and ``openrouter``. Any other id the daemon knows is
        accepted the same way.

        A CLI is installed when it is missing, or signed in when it is already
        installed. One that is installed and signed in returns
        ``{"ok": true, "connected": true}``. ``openrouter``, and any provider
        whose setup row has ``version`` ``api``, saves ``api_key`` instead.
        """
        segment = _segment(provider_id)
        setup = self.setup()
        match = _setup_provider(setup, provider_id)
        if _provider_uses_api_key(provider_id, match):
            if api_key is not None:
                return self.call("POST", f"/api/setup/providers/{segment}/key", {"api_key": api_key})
            if match is not None and match.get("signed_in") is True:
                return {"ok": True, "connected": True, "id": provider_id}
            raise TaskmasterError(0, f"{provider_id} connects with an API key. Pass the key to connect_provider.")
        if api_key is not None:
            raise TaskmasterError(0, f"{provider_id} signs in through its own CLI. Omit the API key to install or sign in.")
        installed = bool(match and match.get("installed") is True)
        if installed and match is not None and match.get("signed_in") is True:
            return {"ok": True, "connected": True, "id": provider_id}
        action = "login" if installed else "install"
        return self.call("POST", f"/api/setup/providers/{segment}/{action}", {})

    def runs(self) -> dict[str, Any]:
        """``GET /api/runs``. The body is ``{"runs": [...], "seq": n}``."""
        return self._object(self.call("GET", "/api/runs"))

    def runs_since(self, since: int) -> dict[str, Any]:
        """``GET /api/runs?since=``. ``since`` is a previous ``seq``."""
        return self._object(self.call("GET", f"/api/runs?since={since}"))

    def run(self, run_id: str) -> dict[str, Any]:
        """``GET /api/runs/{id}``."""
        return self._object(self.call("GET", f"/api/runs/{_segment(run_id)}"))

    def start(
        self,
        prompt: Optional[str] = None,
        plan: Optional[Any] = None,
        *,
        yes: bool = False,
        run_id: Optional[str] = None,
        roles: Optional[Mapping[str, str]] = None,
        models: Optional[Mapping[str, Optional[str]]] = None,
        parallel: Optional[int] = None,
        timeout_secs: Optional[int] = None,
        template: Optional[str] = None,
        max_cost_usd: Optional[float] = None,
        mode: Optional[str] = None,
        permission_mode: Optional[str] = None,
        goal: Optional[str] = None,
        goal_max_turns: Optional[int] = None,
        computer_use: Optional[bool] = None,
    ) -> dict[str, Any]:
        """``POST /api/runs``. Send a prompt or a plan, and not both.

        The daemon answers ``202`` once the run is started. ``yes`` builds
        without waiting for approval.
        """
        body: dict[str, Any] = {}
        if run_id is not None:
            body["id"] = run_id
        if prompt is not None:
            body["prompt"] = prompt
        if plan is not None:
            body["plan"] = plan
        if yes:
            body["yes"] = True
        if roles:
            body["roles"] = dict(roles)
        if models:
            body["models"] = dict(models)
        if parallel is not None:
            body["parallel"] = parallel
        if timeout_secs is not None:
            body["timeout_secs"] = timeout_secs
        if template is not None:
            body["template"] = template
        if max_cost_usd is not None:
            body["max_cost_usd"] = max_cost_usd
        if mode is not None:
            body["mode"] = mode
        if permission_mode is not None:
            body["permission_mode"] = permission_mode
        if goal is not None:
            body["goal"] = goal
        if goal_max_turns is not None:
            body["goal_max_turns"] = goal_max_turns
        if computer_use is not None:
            body["computer_use"] = computer_use
        return self._object(self.call("POST", "/api/runs", body))

    def approve(self, run_id: str, note: Optional[str] = None) -> dict[str, Any]:
        """``POST /api/runs/{id}/approve``. ``note`` is read by the master first."""
        body: dict[str, Any] = {"note": note} if note else {}
        return self._object(self.call("POST", f"/api/runs/{_segment(run_id)}/approve", body))

    def reject(self, run_id: str, prompt: Optional[str] = None) -> dict[str, Any]:
        """``POST /api/runs/{id}/reject``. A prompt makes the run plan again."""
        body: dict[str, Any] = {"prompt": prompt} if prompt else {}
        return self._object(self.call("POST", f"/api/runs/{_segment(run_id)}/reject", body))

    def resume(self, run_id: str) -> dict[str, Any]:
        """``POST /api/runs/{id}/resume``."""
        return self._object(self.call("POST", f"/api/runs/{_segment(run_id)}/resume", {}))

    def cancel(self, run_id: str) -> dict[str, Any]:
        """``POST /api/runs/{id}/cancel``."""
        return self._object(self.call("POST", f"/api/runs/{_segment(run_id)}/cancel", {}))

    def undo(self, run_id: str) -> Any:
        """``POST /api/runs/{id}/undo``."""
        return self.call("POST", f"/api/runs/{_segment(run_id)}/undo", {})

    def events(self, run_id: str, after: Optional[int] = None) -> dict[str, Any]:
        """``GET /api/runs/{id}/events``. ``after`` is the previous ``next``."""
        query = "" if after is None else f"?after={after}"
        return self._object(self.call("GET", f"/api/runs/{_segment(run_id)}/events{query}"))

    def projects(self) -> Any:
        """``GET /api/projects``."""
        return self.call("GET", "/api/projects")

    def providers(self) -> Any:
        """``GET /api/providers``."""
        return self.call("GET", "/api/providers")

    def doctor(self) -> Any:
        """``GET /api/doctor``."""
        return self.call("GET", "/api/doctor")

    def call(self, method: str, path: str, body: Optional[Any] = None) -> Any:
        """Send any daemon route.

        ``path`` starts with ``/``. ``body`` is JSON for requests that have one.
        An empty success body becomes ``None``.
        """
        if not path.startswith("/") or "://" in path or "\0" in path:
            raise TaskmasterError(0, f"path must start with /: {path}")
        data = None if body is None else json.dumps(body).encode("utf-8")
        request = urllib.request.Request(self.base_url + path, data=data, method=method)
        if body is not None:
            request.add_header("Content-Type", "application/json")
        if self.token:
            request.add_header("Authorization", f"Bearer {self.token}")
        try:
            with urllib.request.urlopen(request, timeout=self.timeout) as response:
                raw = response.read()
        except urllib.error.HTTPError as exc:
            raw = exc.read()
            raise TaskmasterError(exc.code, _error_message(raw, exc.code)) from None
        except urllib.error.URLError as exc:
            raise TaskmasterError(0, str(exc.reason)) from None
        if not raw or not raw.strip():
            return None
        try:
            return json.loads(raw.decode("utf-8"))
        except json.JSONDecodeError as exc:
            raise TaskmasterError(0, "response was not JSON") from exc

    @staticmethod
    def _object(value: Any) -> dict[str, Any]:
        if not isinstance(value, dict):
            raise TaskmasterError(0, "response was not a JSON object")
        return value


def _setup_provider(setup: Mapping[str, Any], provider_id: str) -> Optional[dict[str, Any]]:
    providers = setup.get("providers")
    if not isinstance(providers, list):
        return None
    for item in providers:
        if isinstance(item, dict) and item.get("id") == provider_id:
            return item
    return None


def _provider_uses_api_key(provider_id: str, provider: Optional[Mapping[str, Any]]) -> bool:
    for info in PROVIDER_INFO:
        if info["id"] == provider_id:
            return bool(info["api_key"])
    return provider is not None and provider.get("version") == "api"


def _document_task(kind: str, tool: str, title: str, brief: Optional[str]) -> str:
    task = f"Make a {kind} with {tool}. Title: {title}. Use one cohesive theme on every page."
    if brief:
        task = f"{task} {brief}"
    return task


def _segment(run_id: str) -> str:
    from urllib.parse import quote

    return quote(run_id, safe="")


def _error_message(raw: bytes, status: int) -> str:
    text = raw.decode("utf-8", errors="replace").strip()
    if not text:
        return f"HTTP {status}"
    try:
        parsed = json.loads(text)
    except json.JSONDecodeError:
        return text
    if isinstance(parsed, dict):
        message = parsed.get("error")
        if isinstance(message, str) and message:
            return message
    return text
