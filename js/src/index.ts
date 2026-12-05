/**
 * Client for a Taskmaster daemon running on this machine.
 *
 * The HTTP client is the Rust crate, compiled into `native/taskmaster-api.node`.
 * `tm serve .` listens on `http://127.0.0.1:8737`. Health and pair need no
 * token. Every other `/api` route needs `Authorization: Bearer <token>`.
 */
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

interface NativeClient {
  invoke(op: string, payload: string): Promise<string>;
  invokeSync(op: string, payload: string): string;
}

interface NativeModule {
  Taskmaster: new (baseUrl?: string, timeoutMs?: number) => NativeClient;
  meta(): string;
}

interface Envelope {
  ok: boolean;
  value?: unknown;
  status?: number;
  message?: string;
}

interface HostMeta {
  version: string;
  default_base_url: string;
  providers: string[];
  provider_info: Array<{ id: string; name: string; api_key: boolean }>;
}

const require = createRequire(import.meta.url);
const nativePath = join(dirname(fileURLToPath(import.meta.url)), "../native/taskmaster-api.node");
const native = require(nativePath) as NativeModule;
const host = JSON.parse(native.meta()) as HostMeta;

/** Daemon address when `tm serve` is started with no bind flag. */
export const DEFAULT_BASE_URL = host.default_base_url;

/** Package version. Independent of the Taskmaster app version. */
export const VERSION = host.version;

/** Provider ids Taskmaster installs and signs in, in the app's order. */
export const PROVIDERS = host.providers as unknown as readonly ["claude", "agy", "grok", "codex", "opencode", "openrouter"];

/** One id from {@link PROVIDERS}. */
export type ProviderId = (typeof PROVIDERS)[number];

/** How one provider connects. `apiKey` is true for OpenRouter and any future API provider. */
export interface ProviderInfo {
  id: string;
  name: string;
  apiKey: boolean;
}

/** The same providers as {@link PROVIDERS}, with display names and how each connects. */
export const PROVIDER_INFO: readonly ProviderInfo[] = host.provider_info.map((info) => ({
  id: info.id,
  name: info.name,
  apiKey: info.api_key,
}));

/** The daemon refused the request, or the response was not usable JSON. `status` is `0` when no HTTP response arrived. */
export class TaskmasterError extends Error {
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = "TaskmasterError";
    this.status = status;
  }
}

export interface TaskmasterOptions {
  /** Origin only, such as `http://127.0.0.1:8737`. */
  baseUrl?: string;
  /** Bearer token from {@link Taskmaster.pair} or from Connect. */
  token?: string;
  /** Abort the request after this many milliseconds. */
  timeoutMs?: number;
}

/** `GET /api/health`. */
export interface Health {
  ok: boolean;
  version: string;
  auth: { methods?: string[]; sign_in?: unknown };
  terminal?: boolean;
}

export interface PageView {
  id: string;
  route?: string | null;
  state?: string;
  tier?: string;
  repairs?: number;
}

/**
 * One run from `GET /api/runs` or `GET /api/runs/{id}`.
 * Fields this version does not name are still present.
 */
export interface RunSummary {
  id: string;
  phase: string;
  state?: string;
  needs_you?: boolean;
  state_reason?: string;
  active?: boolean;
  cancelled?: boolean;
  error?: string | null;
  branch?: string | null;
  merged?: boolean | null;
  prompt_head?: string | null;
  /** Full prompt. Present on the run detail, not on the list. */
  prompt?: string | null;
  pages?: PageView[];
  parallel?: number;
  mode?: string;
  [key: string]: unknown;
}

/** `GET /api/runs`. */
export interface RunList {
  runs: RunSummary[];
  seq: number;
  all_ids?: string[];
  delta?: boolean;
}

/** `GET /api/runs/{id}/events`. */
export interface EventPage {
  next: number;
  events: unknown[];
}

/** `202` from start, approve, reject, resume, and cancel. */
export interface Accepted {
  id: string;
}

/**
 * Body of `POST /api/runs`.
 * Send a prompt or a plan, and not both.
 */
export interface StartRun {
  id?: string;
  prompt?: string;
  plan?: unknown;
  /** Build as soon as the plan is ready. */
  yes?: boolean;
  roles?: Record<string, string>;
  models?: Record<string, string | null>;
  parallel?: number;
  timeout_secs?: number;
  template?: string;
  max_cost_usd?: number;
  mode?: "auto" | "code" | "agent" | string;
  permission_mode?: "supervised" | "auto_edits" | "auto" | "full_access" | string;
  goal?: string;
  goal_max_turns?: number;
  computer_use?: boolean;
}

/** `GET /api/computer/status` and the toggle and mode replies. */
export interface ComputerStatus {
  enabled: boolean;
  /** `host` or `virtual`. */
  mode?: string;
  display?: string | null;
  screenshot_backend?: string | null;
  pointer_backend?: string | null;
  keyboard_backend?: string | null;
  install_hint?: string | null;
  [key: string]: unknown;
}

/** A screen frame. `data` is base64 PNG bytes. */
export interface ComputerScreen {
  mime: string;
  data?: string;
  info?: string;
  hash?: string;
  unchanged?: boolean;
}

/** One row from `GET /api/computer/sessions`. */
export interface ComputerSessionSummary {
  id: string;
  task: string;
  status?: string;
  harness?: string | null;
  model?: string | null;
  step_count?: number;
  agent_count?: number;
  error?: string | null;
  [key: string]: unknown;
}

/** A Computer agent session. */
export interface ComputerSession {
  id: string;
  task: string;
  status?: string;
  harness?: string | null;
  model?: string | null;
  final_reply?: string;
  stream_text?: string | null;
  error?: string | null;
  handoff?: unknown;
  latest_screen?: ComputerScreen | null;
  [key: string]: unknown;
}

/** Body of `POST /api/computer/sessions`. */
export interface ComputerTask {
  task: string;
  bot_id?: string;
  harness?: string;
  model?: string;
  parent_session_id?: string;
  attachments?: string[];
}

/** `POST /api/computer/act`. */
export interface ComputerActResult {
  ok: boolean;
  result: string;
  screen?: ComputerScreen;
}

/** One user MCP server from `GET /api/mcp`. Secrets are not returned; only their names are. */
export interface McpServer {
  name: string;
  command: string;
  args?: string[];
  env?: Record<string, string>;
  secret_env_keys?: string[];
  roles?: string[];
  enabled?: boolean;
  require_approval?: boolean;
  [key: string]: unknown;
}

/** Body of `POST /api/mcp`. Adds or replaces a user MCP server. */
export interface McpConnect {
  name: string;
  command: string;
  args?: string[];
  env?: Record<string, string>;
  /** Secret values. The daemon stores them and does not echo them. */
  secret_env?: Record<string, string>;
  roles?: string[];
  enabled?: boolean;
  require_approval?: boolean;
}

/** A document from `GET /api/computer/docs`. */
export interface Doc {
  id: string;
  filename?: string;
  kind?: string;
  title?: string;
  path?: string;
  download_url?: string;
  page_count?: number;
  [key: string]: unknown;
}

/**
 * HTTP client for one Taskmaster daemon.
 * This is the Rust client loaded into Node. A token set here is sent on every request.
 */
export class Taskmaster {
  readonly baseUrl: string;
  token?: string;
  readonly timeoutMs: number;
  private readonly inner: NativeClient;

  constructor(options: TaskmasterOptions = {}) {
    this.baseUrl = (options.baseUrl ?? DEFAULT_BASE_URL).replace(/\/$/, "");
    this.timeoutMs = options.timeoutMs ?? 30_000;
    this.inner = new native.Taskmaster(this.baseUrl, this.timeoutMs);
    if (options.token) this.setToken(options.token);
  }

  /** A new client with the same origin and a different token. */
  withToken(token: string): Taskmaster {
    return new Taskmaster({ baseUrl: this.baseUrl, token, timeoutMs: this.timeoutMs });
  }

  setToken(token: string): void {
    this.must("set_token", [token]);
    this.token = token;
  }

  clearToken(): void {
    this.must("clear_token", []);
    this.token = undefined;
  }

  /** `GET /api/health`. */
  health(): Promise<Health> {
    return this.ask("health");
  }

  /**
   * `POST /api/pair`. Returns the device token and does not store it.
   * `kind` is `browser`, `phone`, `desktop`, `machine`, or `agent`.
   */
  async pair(code: string, options: { label?: string; kind?: string } = {}): Promise<string> {
    const token = await this.ask<string>("pair", [code, options.label ?? null, options.kind ?? null]);
    if (typeof token !== "string" || token.length === 0) throw new TaskmasterError(0, "pair response had no token");
    return token;
  }

  /** `GET /api/computer/status`. */
  computerStatus(): Promise<ComputerStatus> {
    return this.ask("computer_status");
  }

  /** `POST /api/computer/toggle`. Turns Local computer use on or off. */
  computerEnable(enabled: boolean): Promise<ComputerStatus> {
    return this.ask("computer_enable", [enabled]);
  }

  /** `POST /api/computer/mode`. `mode` is `host` or `virtual`. */
  computerMode(mode: "host" | "virtual"): Promise<ComputerStatus> {
    return this.ask("computer_mode", [mode]);
  }

  /** `GET /api/computer/sessions`. */
  computerSessions(): Promise<ComputerSessionSummary[]> {
    return this.ask("computer_sessions");
  }

  /** `POST /api/computer/sessions`. Starts the Computer agent. */
  computerStart(task: ComputerTask | string): Promise<ComputerSession> {
    return this.ask("computer_start", [task]);
  }

  /** `GET /api/computer/sessions/{id}`. */
  computerSession(id: string): Promise<ComputerSession> {
    return this.ask("computer_session", [id]);
  }

  /** `POST /api/computer/sessions/{id}/resume`. `note` is the next instruction. */
  computerResume(id: string, note?: string): Promise<ComputerSession> {
    return this.ask("computer_resume", [id, note ?? null]);
  }

  /** `POST /api/computer/sessions/{id}/cancel`. Stops the agent. */
  computerCancel(id: string): Promise<unknown> {
    return this.ask("computer_cancel", [id]);
  }

  /** `POST /api/computer/screen`. */
  computerScreen(): Promise<ComputerScreen> {
    return this.ask("computer_screen");
  }

  /**
   * `POST /api/computer/act`.
   * Coordinates are a 0–1000 grid.
   */
  computerAct(action: string, args: Record<string, unknown> = {}): Promise<ComputerActResult> {
    return this.ask("computer_act", [action, args]);
  }

  /** `GET /api/computer/routines`. */
  computerRoutines(): Promise<unknown> {
    return this.ask("computer_routines");
  }

  /** `POST /api/computer/routines/{id}/run`. */
  computerRunRoutine(id: string): Promise<unknown> {
    return this.ask("computer_run_routine", [id]);
  }

  /** URL of the daemon's own MCP endpoint. */
  builtinMcpUrl(): string {
    return this.must("builtin_mcp_url") as string;
  }

  /** `GET /api/mcp`. */
  mcpServers(): Promise<McpServer[]> {
    return this.ask("mcp_servers");
  }

  /** `POST /api/mcp`. Adds or replaces a user MCP server. */
  connectMcp(server: McpConnect): Promise<McpServer> {
    return this.ask("connect_mcp", [server]);
  }

  /** `POST /api/mcp/{name}/remove`. */
  disconnectMcp(name: string): Promise<unknown> {
    return this.ask("disconnect_mcp", [name]);
  }

  /** `GET /api/computer/docs`. */
  docs(): Promise<Doc[]> {
    return this.ask("docs");
  }

  /** `GET /api/computer/docs/{id}`. */
  doc(id: string): Promise<Doc> {
    return this.ask("doc", [id]);
  }

  /** `POST /api/computer/files`. `dataBase64` is the file bytes. */
  uploadDoc(name: string, dataBase64: string): Promise<Doc> {
    return this.ask("upload_doc", [name, dataBase64]);
  }

  /** `POST /api/computer/docs/{id}/open`. */
  openDoc(id: string): Promise<unknown> {
    return this.ask("open_doc", [id]);
  }

  /** Starts a Computer session that builds a PowerPoint with `doc_create_pptx`. */
  makePptx(title: string, brief?: string): Promise<ComputerSession> {
    return this.ask("make_pptx", [title, brief ?? null]);
  }

  /** Starts a Computer session that builds a Word document with `doc_create_docx`. */
  makeDocx(title: string, brief?: string): Promise<ComputerSession> {
    return this.ask("make_docx", [title, brief ?? null]);
  }

  /** `GET /api/setup`. */
  setup(): Promise<unknown> {
    return this.ask("setup");
  }

  /**
   * Connect any Taskmaster provider in one call.
   * `claude`, `agy`, `grok`, `codex`, and `opencode` install or sign in.
   * `openrouter` saves `apiKey`.
   */
  connectProvider(id: string, apiKey?: string): Promise<unknown> {
    return this.ask("connect_provider", [id, apiKey ?? null]);
  }

  /** `GET /api/runs`. */
  runs(): Promise<RunList> {
    return this.ask("runs");
  }

  /** `GET /api/runs?since=`. */
  runsSince(since: number): Promise<RunList> {
    return this.ask("runs_since", [since]);
  }

  /** `GET /api/runs/{id}`. */
  run(id: string): Promise<RunSummary> {
    return this.ask("run", [id]);
  }

  /** `POST /api/runs`. The daemon answers `202` once the run is started. */
  start(run: StartRun): Promise<Accepted> {
    return this.ask("start", [run]);
  }

  /** `POST /api/runs/{id}/approve`. */
  approve(id: string, note?: string): Promise<Accepted> {
    return this.ask("approve", [id, note ?? null]);
  }

  /** `POST /api/runs/{id}/reject`. */
  reject(id: string, prompt?: string): Promise<Accepted> {
    return this.ask("reject", [id, prompt ?? null]);
  }

  /** `POST /api/runs/{id}/resume`. */
  resume(id: string): Promise<Accepted> {
    return this.ask("resume", [id]);
  }

  /** `POST /api/runs/{id}/cancel`. */
  cancel(id: string): Promise<Accepted> {
    return this.ask("cancel", [id]);
  }

  /** `POST /api/runs/{id}/undo`. */
  undo(id: string): Promise<unknown> {
    return this.ask("undo", [id]);
  }

  /** `GET /api/runs/{id}/events`. */
  events(id: string, after?: number): Promise<EventPage> {
    return this.ask("events", [id, after ?? null]);
  }

  /** `GET /api/projects`. */
  projects(): Promise<unknown> {
    return this.ask("projects");
  }

  /** `GET /api/providers`. */
  providers(): Promise<unknown> {
    return this.ask("providers");
  }

  /** `GET /api/doctor`. */
  doctor(): Promise<unknown> {
    return this.ask("doctor");
  }

  /**
   * Send any daemon route.
   * `path` starts with `/`. `body` is JSON for requests that have one.
   */
  call(method: string, path: string, body?: unknown): Promise<unknown> {
    return this.callOp("call", [method, path, body ?? null]);
  }

  private ask<T>(op: string, args: unknown[] = []): Promise<T> {
    return this.callOp(op, args);
  }

  private async callOp<T>(op: string, args: unknown[]): Promise<T> {
    const raw = await this.inner.invoke(op, JSON.stringify(args));
    return this.unwrap(raw) as T;
  }

  private must(op: string, args: unknown[] = []): unknown {
    return this.unwrap(this.inner.invokeSync(op, JSON.stringify(args)));
  }

  private unwrap(raw: string): unknown {
    const parsed = JSON.parse(raw) as Envelope;
    if (!parsed.ok) throw new TaskmasterError(parsed.status ?? 0, parsed.message || "request failed");
    return parsed.value;
  }
}
