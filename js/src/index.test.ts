import assert from "node:assert/strict";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import test from "node:test";

import { PROVIDERS, Taskmaster, TaskmasterError } from "./index.ts";

async function readBody(req: IncomingMessage): Promise<string> {
  const chunks: Buffer[] = [];
  for await (const chunk of req) chunks.push(chunk as Buffer);
  return Buffer.concat(chunks).toString("utf8");
}

function send(res: ServerResponse, status: number, body: unknown): void {
  const payload = JSON.stringify(body);
  res.writeHead(status, { "Content-Type": "application/json", "Content-Length": Buffer.byteLength(payload) });
  res.end(payload);
}

async function withDaemon(run: (baseUrl: string) => Promise<void>): Promise<void> {
  const server = createServer(async (req, res) => {
    const body = await readBody(req);
    const url = req.url ?? "/";
    const authed = req.headers.authorization === "Bearer tok-1";
    if (req.method === "GET" && url === "/api/health") {
      send(res, 200, { ok: true, version: "2.1.0", auth: { methods: ["pairing"] }, terminal: true });
      return;
    }
    if (req.method === "POST" && url === "/api/pair") {
      send(res, body.includes('"good"') ? 200 : 401, body.includes('"good"') ? { token: "tok-1" } : { error: "that code was refused" });
      return;
    }
    if (
      !authed &&
      (url.startsWith("/api/runs") ||
        url === "/api/doctor" ||
        url.startsWith("/api/computer") ||
        url.startsWith("/api/mcp") ||
        url.startsWith("/api/setup"))
    ) {
      send(res, 401, { error: "a token is required" });
      return;
    }
    if (req.method === "GET" && url === "/api/runs") {
      send(res, 200, { runs: [{ id: "run-1", phase: "awaiting_approval", needs_you: true, pages: [] }], seq: 3 });
      return;
    }
    if (req.method === "GET" && url === "/api/runs/run-1") {
      send(res, 200, { id: "run-1", phase: "awaiting_approval", prompt: "Add a button", pages: [] });
      return;
    }
    if (req.method === "POST" && url === "/api/runs" && body.includes("Add a button") && body.includes('"yes":true')) {
      send(res, 202, { id: "run-1" });
      return;
    }
    if (req.method === "POST" && url === "/api/runs/run-1/approve" && body.includes("ship it")) {
      send(res, 202, { id: "run-1" });
      return;
    }
    if (req.method === "GET" && url === "/api/runs/run-1/events?after=1") {
      send(res, 200, { next: 2, events: [{ kind: "done" }] });
      return;
    }
    if (req.method === "GET" && url === "/api/doctor") {
      send(res, 200, { ok: true });
      return;
    }
    if (req.method === "GET" && url === "/api/computer/status") {
      send(res, 200, { enabled: false, mode: "host", install_hint: "turn it on" });
      return;
    }
    if (req.method === "POST" && url === "/api/computer/toggle" && body.includes('"enabled":true')) {
      send(res, 200, { enabled: true, mode: "host" });
      return;
    }
    if (req.method === "POST" && url === "/api/computer/sessions" && body.includes("weather")) {
      send(res, 200, { id: "cs-1", task: "Open Chrome and search for the weather", status: "running", harness: "grok", final_reply: "" });
      return;
    }
    if (req.method === "POST" && url === "/api/computer/sessions" && body.includes("doc_create_pptx")) {
      send(res, 200, { id: "cs-doc", task: "Make a PowerPoint with doc_create_pptx. Title: Q4 plan.", status: "running", final_reply: "" });
      return;
    }
    if (req.method === "POST" && url === "/api/computer/sessions" && body.includes("doc_create_docx")) {
      send(res, 200, { id: "cs-docx", task: "Make a Word document with doc_create_docx. Title: Notes.", status: "running", final_reply: "" });
      return;
    }
    if (req.method === "GET" && url === "/api/computer/sessions") {
      send(res, 200, { sessions: [{ id: "cs-1", task: "Open Chrome and search for the weather", status: "running", step_count: 1, agent_count: 1 }] });
      return;
    }
    if (req.method === "GET" && url === "/api/computer/sessions/cs-1") {
      send(res, 200, { id: "cs-1", task: "Open Chrome and search for the weather", status: "done", final_reply: "It is 72 F.", latest_screen: null });
      return;
    }
    if (req.method === "POST" && url === "/api/computer/sessions/cs-1/resume" && body.includes("forecast")) {
      send(res, 200, { id: "cs-1", task: "Open Chrome and search for the weather", status: "running", final_reply: "" });
      return;
    }
    if (req.method === "POST" && url === "/api/computer/sessions/cs-1/cancel") {
      send(res, 200, { ok: true });
      return;
    }
    if (req.method === "POST" && url === "/api/computer/act" && body.includes("click_text") && body.includes("Search")) {
      send(res, 200, { ok: true, result: "clicked Search" });
      return;
    }
    if (req.method === "GET" && url === "/api/mcp") {
      send(res, 200, { servers: [{ name: "linear", command: "npx", enabled: true }] });
      return;
    }
    if (req.method === "POST" && url === "/api/mcp" && body.includes("linear") && body.includes("npx")) {
      send(res, 200, { server: { name: "linear", command: "npx", enabled: true } });
      return;
    }
    if (req.method === "POST" && url === "/api/mcp/linear/remove") {
      send(res, 200, { removed: true });
      return;
    }
    if (req.method === "GET" && url === "/api/computer/docs") {
      send(res, 200, { docs: [{ id: "doc-1", filename: "Deck.pptx", kind: "pptx", title: "Deck" }] });
      return;
    }
    if (req.method === "GET" && url === "/api/computer/docs/doc-1") {
      send(res, 200, { id: "doc-1", filename: "Deck.pptx", kind: "pptx", title: "Deck" });
      return;
    }
    if (req.method === "POST" && url === "/api/computer/files" && body.includes("Deck.pptx")) {
      send(res, 200, { id: "doc-1", filename: "Deck.pptx", kind: "pptx", title: "Deck" });
      return;
    }
    if (req.method === "POST" && url === "/api/computer/docs/doc-1/open") {
      send(res, 200, { ok: true, path: "/tmp/Deck.pptx" });
      return;
    }
    if (req.method === "GET" && url === "/api/setup") {
      send(res, 200, {
        providers: [
          { id: "claude", installed: false, signed_in: false },
          { id: "agy", installed: true, signed_in: true },
          { id: "grok", installed: true, signed_in: false },
          { id: "codex", installed: true, signed_in: false },
          { id: "opencode", installed: false, signed_in: false },
          { id: "openrouter", installed: true, signed_in: false, version: "api" },
          { id: "customcli", installed: false, signed_in: false },
          { id: "futureapi", installed: true, signed_in: false, version: "api" },
        ],
      });
      return;
    }
    if (req.method === "POST" && url === "/api/setup/providers/claude/install") {
      send(res, 202, { id: "job-claude", state: "running", action: "install" });
      return;
    }
    if (req.method === "POST" && url === "/api/setup/providers/opencode/install") {
      send(res, 202, { id: "job-opencode", state: "running", action: "install" });
      return;
    }
    if (req.method === "POST" && url === "/api/setup/providers/customcli/install") {
      send(res, 202, { id: "job-custom", state: "running", action: "install" });
      return;
    }
    if (req.method === "POST" && url === "/api/setup/providers/grok/login") {
      send(res, 202, { id: "job-1", state: "running", action: "login" });
      return;
    }
    if (req.method === "POST" && url === "/api/setup/providers/codex/login") {
      send(res, 202, { id: "job-codex", state: "running", action: "login" });
      return;
    }
    if (req.method === "POST" && url === "/api/setup/providers/openrouter/key" && body.includes("api_key")) {
      send(res, 200, { ok: true, configured: true });
      return;
    }
    if (req.method === "POST" && url === "/api/setup/providers/futureapi/key" && body.includes("api_key")) {
      send(res, 200, { ok: true, configured: true });
      return;
    }
    send(res, 404, { error: "no such route" });
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("no port");
  try {
    await run(`http://127.0.0.1:${address.port}`);
  } finally {
    await new Promise<void>((resolve, reject) => server.close((err) => (err ? reject(err) : resolve())));
  }
}

test("talks to the daemon surface", async () => {
  await withDaemon(async (baseUrl) => {
    const tm = new Taskmaster({ baseUrl, timeoutMs: 2000 });
    const health = await tm.health();
    assert.equal(health.ok, true);
    assert.equal(health.version, "2.1.0");
    assert.deepEqual(health.auth.methods, ["pairing"]);

    await assert.rejects(tm.pair("nope"), (err: unknown) => {
      assert.ok(err instanceof TaskmasterError);
      assert.equal(err.status, 401);
      assert.equal(err.message, "that code was refused");
      return true;
    });

    const token = await tm.pair("good", { label: "laptop", kind: "agent" });
    assert.equal(token, "tok-1");
    tm.setToken(token);

    const list = await tm.runs();
    assert.equal(list.seq, 3);
    assert.equal(list.runs[0].id, "run-1");
    assert.equal(list.runs[0].needs_you, true);

    const detail = await tm.run("run-1");
    assert.equal(detail.prompt, "Add a button");

    const accepted = await tm.start({ prompt: "Add a button", yes: true });
    assert.equal(accepted.id, "run-1");
    assert.equal((await tm.approve("run-1", "ship it")).id, "run-1");

    const page = await tm.events("run-1", 1);
    assert.equal(page.next, 2);
    assert.equal(page.events.length, 1);
    assert.deepEqual(await tm.doctor(), { ok: true });

    const status = await tm.computerStatus();
    assert.equal(status.enabled, false);
    assert.equal(status.mode, "host");
    assert.equal((await tm.computerEnable(true)).enabled, true);
    const started = await tm.computerStart("Open Chrome and search for the weather");
    assert.equal(started.id, "cs-1");
    assert.equal(started.status, "running");
    assert.equal((await tm.computerSessions())[0].step_count, 1);
    assert.equal((await tm.computerSession("cs-1")).final_reply, "It is 72 F.");
    assert.equal((await tm.computerResume("cs-1", "Read the forecast")).status, "running");
    assert.deepEqual(await tm.computerCancel("cs-1"), { ok: true });
    const acted = await tm.computerAct("click_text", { text: "Search" });
    assert.equal(acted.ok, true);
    assert.equal(acted.result, "clicked Search");

    assert.equal(tm.builtinMcpUrl(), `${baseUrl}/mcp`);
    const servers = await tm.mcpServers();
    assert.equal(servers[0].name, "linear");
    assert.equal(servers[0].enabled, true);
    const saved = await tm.connectMcp({ name: "linear", command: "npx", args: ["-y", "mcp-remote"] });
    assert.equal(saved.command, "npx");
    assert.deepEqual(await tm.disconnectMcp("linear"), { removed: true });
    const docs = await tm.docs();
    assert.equal(docs[0].id, "doc-1");
    assert.equal(docs[0].kind, "pptx");
    assert.equal((await tm.doc("doc-1")).filename, "Deck.pptx");
    assert.equal((await tm.uploadDoc("Deck.pptx", "QQ==")).id, "doc-1");
    assert.deepEqual(await tm.openDoc("doc-1"), { ok: true, path: "/tmp/Deck.pptx" });
    const deck = await tm.makePptx("Q4 plan", "Three slides: goal, plan, ask");
    assert.equal(deck.id, "cs-doc");
    assert.match(deck.task, /doc_create_pptx/);
    assert.equal((await tm.makeDocx("Notes")).id, "cs-docx");
    assert.deepEqual(PROVIDERS, ["claude", "agy", "grok", "codex", "opencode", "openrouter"]);
    const job = (await tm.connectProvider("grok")) as { id: string; action: string };
    assert.equal(job.id, "job-1");
    assert.equal(job.action, "login");
    assert.equal(((await tm.connectProvider("claude")) as { action: string }).action, "install");
    assert.equal(((await tm.connectProvider("opencode")) as { action: string }).action, "install");
    assert.equal(((await tm.connectProvider("codex")) as { action: string }).action, "login");
    assert.deepEqual(await tm.connectProvider("agy"), { ok: true, connected: true, id: "agy" });
    assert.equal(((await tm.connectProvider("customcli")) as { action: string }).action, "install");
    assert.deepEqual(await tm.connectProvider("openrouter", "sk-test"), { ok: true, configured: true });
    assert.deepEqual(await tm.connectProvider("futureapi", "sk-test"), { ok: true, configured: true });
    await assert.rejects(tm.connectProvider("grok", "sk-test"), /CLI/);
    await assert.rejects(tm.connectProvider("openrouter"), /API key/);

    tm.clearToken();
    await assert.rejects(tm.runs(), (err: unknown) => {
      assert.ok(err instanceof TaskmasterError);
      assert.equal(err.status, 401);
      assert.equal(err.message, "a token is required");
      return true;
    });

    await assert.rejects(tm.call("GET", "api/health"), /path must start with \//);
  });
});
