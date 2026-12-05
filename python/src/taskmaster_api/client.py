"""Thin Python wrapper. Every call runs in the compiled Rust client."""

from __future__ import annotations

import json
from typing import Any, Mapping, Optional

from .native import Native, meta

_META = json.loads(meta())
DEFAULT_BASE_URL = _META["default_base_url"]
VERSION = _META["version"]
PROVIDERS = tuple(_META["providers"])
PROVIDER_INFO = tuple(_META["provider_info"])


class TaskmasterError(Exception):
    """The daemon refused the request, or the response was not usable JSON.

    ``status`` is ``0`` when no HTTP response arrived.
    """

    def __init__(self, status: int, message: str) -> None:
        super().__init__(message)
        self.status = status
        self.message = message


class Taskmaster:
    """The Rust client, loaded into Python. A token set here is sent on every request."""

    def __init__(self, base_url: str = DEFAULT_BASE_URL, token: Optional[str] = None, timeout: float = 30) -> None:
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout
        self._native = Native(self.base_url, int(timeout * 1000))
        self.token: Optional[str] = None
        if token:
            self.set_token(token)

    def _invoke(self, op: str, args: list[Any]) -> Any:
        parsed = json.loads(self._native.invoke(op, json.dumps(args)))
        if not parsed.get("ok"):
            raise TaskmasterError(int(parsed.get("status") or 0), str(parsed.get("message") or "request failed"))
        return parsed.get("value")

    def with_token(self, token: str) -> "Taskmaster":
        """A new client with the same origin and a different token."""
        return Taskmaster(self.base_url, token, self.timeout)

    def set_token(self, token: str) -> None:
        self._invoke("set_token", [token])
        self.token = token

    def clear_token(self) -> None:
        self._invoke("clear_token", [])
        self.token = None

    def health(self) -> dict[str, Any]:
        """``GET /api/health``."""
        return self._invoke("health", [])

    def pair(self, code: str, label: Optional[str] = None, kind: Optional[str] = None) -> str:
        """``POST /api/pair``. Returns the device token and does not store it."""
        token = self._invoke("pair", [code, label, kind])
        if not isinstance(token, str) or not token:
            raise TaskmasterError(0, "pair response had no token")
        return token

    def computer_status(self) -> dict[str, Any]:
        """``GET /api/computer/status``."""
        return self._invoke("computer_status", [])

    def computer_enable(self, enabled: bool) -> dict[str, Any]:
        """``POST /api/computer/toggle``."""
        return self._invoke("computer_enable", [enabled])

    def computer_mode(self, mode: str) -> dict[str, Any]:
        """``POST /api/computer/mode``."""
        return self._invoke("computer_mode", [mode])

    def computer_sessions(self) -> list[Any]:
        """``GET /api/computer/sessions``."""
        sessions = self._invoke("computer_sessions", [])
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
        """``POST /api/computer/sessions``."""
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
        return self._invoke("computer_start", [body])

    def computer_session(self, session_id: str) -> dict[str, Any]:
        """``GET /api/computer/sessions/{id}``."""
        return self._invoke("computer_session", [session_id])

    def computer_resume(self, session_id: str, note: Optional[str] = None) -> dict[str, Any]:
        """``POST /api/computer/sessions/{id}/resume``."""
        return self._invoke("computer_resume", [session_id, note])

    def computer_cancel(self, session_id: str) -> Any:
        """``POST /api/computer/sessions/{id}/cancel``."""
        return self._invoke("computer_cancel", [session_id])

    def computer_screen(self) -> dict[str, Any]:
        """``POST /api/computer/screen``."""
        return self._invoke("computer_screen", [])

    def computer_act(self, action: str, **args: Any) -> dict[str, Any]:
        """``POST /api/computer/act``. Coordinates are a 0–1000 grid."""
        return self._invoke("computer_act", [action, args])

    def computer_routines(self) -> Any:
        """``GET /api/computer/routines``."""
        return self._invoke("computer_routines", [])

    def computer_run_routine(self, routine_id: str) -> Any:
        """``POST /api/computer/routines/{id}/run``."""
        return self._invoke("computer_run_routine", [routine_id])

    def builtin_mcp_url(self) -> str:
        """URL of the daemon's own ``/mcp`` endpoint."""
        return self._invoke("builtin_mcp_url", [])

    def mcp_servers(self) -> list[Any]:
        """``GET /api/mcp``."""
        servers = self._invoke("mcp_servers", [])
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
        """``POST /api/mcp``. Secret values are not echoed."""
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
        return self._invoke("connect_mcp", [body])

    def disconnect_mcp(self, name: str) -> Any:
        """``POST /api/mcp/{name}/remove``."""
        return self._invoke("disconnect_mcp", [name])

    def docs(self) -> list[Any]:
        """``GET /api/computer/docs``."""
        docs = self._invoke("docs", [])
        if not isinstance(docs, list):
            raise TaskmasterError(0, "docs response had no list")
        return docs

    def doc(self, doc_id: str) -> dict[str, Any]:
        """``GET /api/computer/docs/{id}``."""
        return self._invoke("doc", [doc_id])

    def upload_doc(self, name: str, data_base64: str) -> dict[str, Any]:
        """``POST /api/computer/files``."""
        return self._invoke("upload_doc", [name, data_base64])

    def open_doc(self, doc_id: str) -> Any:
        """``POST /api/computer/docs/{id}/open``."""
        return self._invoke("open_doc", [doc_id])

    def make_pptx(self, title: str, brief: Optional[str] = None) -> dict[str, Any]:
        """Start a Computer session that builds a PowerPoint."""
        return self._invoke("make_pptx", [title, brief])

    def make_docx(self, title: str, brief: Optional[str] = None) -> dict[str, Any]:
        """Start a Computer session that builds a Word document."""
        return self._invoke("make_docx", [title, brief])

    def setup(self) -> dict[str, Any]:
        """``GET /api/setup``."""
        return self._invoke("setup", [])

    def connect_provider(self, provider_id: str, api_key: Optional[str] = None) -> Any:
        """Install, sign in, or save an API key for any Taskmaster provider."""
        return self._invoke("connect_provider", [provider_id, api_key])

    def runs(self) -> dict[str, Any]:
        """``GET /api/runs``."""
        return self._invoke("runs", [])

    def runs_since(self, since: int) -> dict[str, Any]:
        """``GET /api/runs?since=``."""
        return self._invoke("runs_since", [since])

    def run(self, run_id: str) -> dict[str, Any]:
        """``GET /api/runs/{id}``."""
        return self._invoke("run", [run_id])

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
        """``POST /api/runs``. Send a prompt or a plan, and not both."""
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
        return self._invoke("start", [body])

    def approve(self, run_id: str, note: Optional[str] = None) -> dict[str, Any]:
        """``POST /api/runs/{id}/approve``."""
        return self._invoke("approve", [run_id, note])

    def reject(self, run_id: str, prompt: Optional[str] = None) -> dict[str, Any]:
        """``POST /api/runs/{id}/reject``."""
        return self._invoke("reject", [run_id, prompt])

    def resume(self, run_id: str) -> dict[str, Any]:
        """``POST /api/runs/{id}/resume``."""
        return self._invoke("resume", [run_id])

    def cancel(self, run_id: str) -> dict[str, Any]:
        """``POST /api/runs/{id}/cancel``."""
        return self._invoke("cancel", [run_id])

    def undo(self, run_id: str) -> Any:
        """``POST /api/runs/{id}/undo``."""
        return self._invoke("undo", [run_id])

    def events(self, run_id: str, after: Optional[int] = None) -> dict[str, Any]:
        """``GET /api/runs/{id}/events``."""
        return self._invoke("events", [run_id, after])

    def projects(self) -> Any:
        """``GET /api/projects``."""
        return self._invoke("projects", [])

    def providers(self) -> Any:
        """``GET /api/providers``."""
        return self._invoke("providers", [])

    def doctor(self) -> Any:
        """``GET /api/doctor``."""
        return self._invoke("doctor", [])

    def call(self, method: str, path: str, body: Optional[Any] = None) -> Any:
        """Send any daemon route. ``path`` starts with ``/``."""
        return self._invoke("call", [method, path, body])
