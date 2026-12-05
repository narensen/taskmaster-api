"""The client against a tiny local daemon stand-in."""

import json
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from taskmaster_api import Taskmaster, TaskmasterError


class Handler(BaseHTTPRequestHandler):
    def do_GET(self) -> None:  # noqa: N802
        self._handle("GET", b"")

    def do_POST(self) -> None:  # noqa: N802
        length = int(self.headers.get("Content-Length", "0"))
        self._handle("POST", self.rfile.read(length) if length else b"")

    def log_message(self, fmt: str, *args: object) -> None:
        return

    def _handle(self, method: str, raw: bytes) -> None:
        body = raw.decode("utf-8")
        path = self.path
        authed = self.headers.get("Authorization") == "Bearer tok-1"
        if method == "GET" and path == "/api/health":
            self._send(200, {"ok": True, "version": "2.1.0", "auth": {"methods": ["pairing"]}, "terminal": True})
            return
        if method == "POST" and path == "/api/pair":
            if '"good"' in body:
                self._send(200, {"token": "tok-1"})
            else:
                self._send(401, {"error": "that code was refused"})
            return
        if not authed and (path.startswith("/api/runs") or path == "/api/doctor" or path.startswith("/api/computer")):
            self._send(401, {"error": "a token is required"})
            return
        if method == "GET" and path == "/api/runs":
            self._send(200, {"runs": [{"id": "run-1", "phase": "awaiting_approval", "needs_you": True, "pages": []}], "seq": 3})
            return
        if method == "GET" and path == "/api/runs/run-1":
            self._send(200, {"id": "run-1", "phase": "awaiting_approval", "prompt": "Add a button", "pages": []})
            return
        if method == "POST" and path == "/api/runs" and "Add a button" in body and '"yes": true' in body:
            self._send(202, {"id": "run-1"})
            return
        if method == "POST" and path == "/api/runs/run-1/approve" and "ship it" in body:
            self._send(202, {"id": "run-1"})
            return
        if method == "GET" and path == "/api/runs/run-1/events?after=1":
            self._send(200, {"next": 2, "events": [{"kind": "done"}]})
            return
        if method == "GET" and path == "/api/doctor":
            self._send(200, {"ok": True})
            return
        if method == "GET" and path == "/api/computer/status":
            self._send(200, {"enabled": False, "mode": "host", "install_hint": "turn it on"})
            return
        if method == "POST" and path == "/api/computer/toggle" and '"enabled": true' in body:
            self._send(200, {"enabled": True, "mode": "host"})
            return
        if method == "POST" and path == "/api/computer/sessions" and "weather" in body:
            self._send(200, {"id": "cs-1", "task": "Open Chrome and search for the weather", "status": "running", "harness": "grok", "final_reply": ""})
            return
        if method == "GET" and path == "/api/computer/sessions":
            self._send(200, {"sessions": [{"id": "cs-1", "task": "Open Chrome and search for the weather", "status": "running", "step_count": 1, "agent_count": 1}]})
            return
        if method == "GET" and path == "/api/computer/sessions/cs-1":
            self._send(200, {"id": "cs-1", "task": "Open Chrome and search for the weather", "status": "done", "final_reply": "It is 72 F.", "latest_screen": None})
            return
        if method == "POST" and path == "/api/computer/sessions/cs-1/resume" and "forecast" in body:
            self._send(200, {"id": "cs-1", "task": "Open Chrome and search for the weather", "status": "running", "final_reply": ""})
            return
        if method == "POST" and path == "/api/computer/sessions/cs-1/cancel":
            self._send(200, {"ok": True})
            return
        if method == "POST" and path == "/api/computer/act" and "click_text" in body and "Search" in body:
            self._send(200, {"ok": True, "result": "clicked Search"})
            return
        self._send(404, {"error": "no such route"})

    def _send(self, status: int, payload: object) -> None:
        raw = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)


class ClientTest(unittest.TestCase):
    def test_talks_to_the_daemon_surface(self) -> None:
        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        port = server.server_address[1]
        tm = Taskmaster(f"http://127.0.0.1:{port}", timeout=2)
        try:
            health = tm.health()
            self.assertTrue(health["ok"])
            self.assertEqual(health["version"], "2.1.0")
            self.assertEqual(health["auth"]["methods"], ["pairing"])

            with self.assertRaises(TaskmasterError) as refused:
                tm.pair("nope")
            self.assertEqual(refused.exception.status, 401)
            self.assertEqual(refused.exception.message, "that code was refused")

            token = tm.pair("good", label="laptop", kind="agent")
            self.assertEqual(token, "tok-1")
            tm.set_token(token)

            listing = tm.runs()
            self.assertEqual(listing["seq"], 3)
            self.assertEqual(listing["runs"][0]["id"], "run-1")
            self.assertTrue(listing["runs"][0]["needs_you"])
            self.assertEqual(tm.run("run-1")["prompt"], "Add a button")

            accepted = tm.start("Add a button", yes=True)
            self.assertEqual(accepted["id"], "run-1")
            self.assertEqual(tm.approve("run-1", "ship it")["id"], "run-1")

            page = tm.events("run-1", after=1)
            self.assertEqual(page["next"], 2)
            self.assertEqual(len(page["events"]), 1)
            self.assertEqual(tm.doctor(), {"ok": True})

            status = tm.computer_status()
            self.assertFalse(status["enabled"])
            self.assertEqual(status["mode"], "host")
            self.assertTrue(tm.computer_enable(True)["enabled"])
            started = tm.computer_start("Open Chrome and search for the weather")
            self.assertEqual(started["id"], "cs-1")
            self.assertEqual(started["status"], "running")
            self.assertEqual(tm.computer_sessions()[0]["step_count"], 1)
            self.assertEqual(tm.computer_session("cs-1")["final_reply"], "It is 72 F.")
            self.assertEqual(tm.computer_resume("cs-1", "Read the forecast")["status"], "running")
            self.assertEqual(tm.computer_cancel("cs-1"), {"ok": True})
            acted = tm.computer_act("click_text", text="Search")
            self.assertTrue(acted["ok"])
            self.assertEqual(acted["result"], "clicked Search")

            tm.clear_token()
            with self.assertRaises(TaskmasterError) as missing:
                tm.runs()
            self.assertEqual(missing.exception.status, 401)
            self.assertEqual(missing.exception.message, "a token is required")

            with self.assertRaises(TaskmasterError) as bad_path:
                tm.call("GET", "api/health")
            self.assertIn("path must start with /", bad_path.exception.message)
        finally:
            server.shutdown()
            thread.join(timeout=2)
            server.server_close()


if __name__ == "__main__":
    unittest.main()
