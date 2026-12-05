/**
 * Client for a Taskmaster daemon running on this machine.
 *
 * `tm serve .` listens on `http://127.0.0.1:8737`. Health and pair need no
 * token. Every other `/api` route needs `Authorization: Bearer <token>`.
 */

/** Daemon address when `tm serve` is started with no bind flag. */
export const DEFAULT_BASE_URL = "http://127.0.0.1:8737";

/** Package version. Independent of the Taskmaster app version. */
export const VERSION = "0.2.0";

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
  /** Override `fetch`. Tests pass a stub here. */
  fetch?: typeof fetch;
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

type FetchImpl = typeof fetch;

/**
 * HTTP client for one Taskmaster daemon.
 * A token set here is sent on every request.
 */
export class Taskmaster {
  readonly baseUrl: string;
  token?: string;
  readonly timeoutMs: number;
  private readonly fetchImpl: FetchImpl;

  constructor(options: TaskmasterOptions = {}) {
    this.baseUrl = (options.baseUrl ?? DEFAULT_BASE_URL).replace(/\/$/, "");
    this.token = options.token;
    this.timeoutMs = options.timeoutMs ?? 30_000;
    this.fetchImpl = options.fetch ?? fetch;
  }

  /** A new client with the same origin and a different token. */
  withToken(token: string): Taskmaster {
    return new Taskmaster({
      baseUrl: this.baseUrl,
      token,
      fetch: this.fetchImpl,
      timeoutMs: this.timeoutMs,
    });
  }

  setToken(token: string): void {
    this.token = token;
  }

  clearToken(): void {
    this.token = undefined;
  }

  /** `GET /api/health`. */
  health(): Promise<Health> {
    return this.call("GET", "/api/health") as Promise<Health>;
  }

  /**
   * `POST /api/pair`. Returns the device token and does not store it.
   * `kind` is `browser`, `phone`, `desktop`, `machine`, or `agent`.
   */
  async pair(code: string, options: { label?: string; kind?: string } = {}): Promise<string> {
    const body: Record<string, string> = { code };
    if (options.label) body.label = options.label;
    if (options.kind) body.kind = options.kind;
    const parsed = (await this.call("POST", "/api/pair", body)) as { token?: unknown };
    if (!parsed || typeof parsed.token !== "string" || parsed.token.length === 0) {
      throw new TaskmasterError(0, "pair response had no token");
    }
    return parsed.token;
  }

  /** `GET /api/computer/status`. */
  computerStatus(): Promise<ComputerStatus> {
    return this.call("GET", "/api/computer/status") as Promise<ComputerStatus>;
  }

  /** `POST /api/computer/toggle`. Turns Local computer use on or off. */
  computerEnable(enabled: boolean): Promise<ComputerStatus> {
    return this.call("POST", "/api/computer/toggle", { enabled }) as Promise<ComputerStatus>;
  }

  /** `POST /api/computer/mode`. `mode` is `host` or `virtual`. */
  computerMode(mode: "host" | "virtual"): Promise<ComputerStatus> {
    return this.call("POST", "/api/computer/mode", { mode }) as Promise<ComputerStatus>;
  }

  /** `GET /api/computer/sessions`. */
  async computerSessions(): Promise<ComputerSessionSummary[]> {
    const listed = (await this.call("GET", "/api/computer/sessions")) as { sessions?: ComputerSessionSummary[] };
    return listed.sessions ?? [];
  }

  /** `POST /api/computer/sessions`. Starts the Computer agent. */
  computerStart(task: ComputerTask | string): Promise<ComputerSession> {
    const body = typeof task === "string" ? { task } : task;
    return this.call("POST", "/api/computer/sessions", body) as Promise<ComputerSession>;
  }

  /** `GET /api/computer/sessions/{id}`. */
  computerSession(id: string): Promise<ComputerSession> {
    return this.call("GET", `/api/computer/sessions/${encodeURIComponent(id)}`) as Promise<ComputerSession>;
  }

  /** `POST /api/computer/sessions/{id}/resume`. `note` is the next instruction. */
  computerResume(id: string, note?: string): Promise<ComputerSession> {
    const body = note ? { note } : {};
    return this.call("POST", `/api/computer/sessions/${encodeURIComponent(id)}/resume`, body) as Promise<ComputerSession>;
  }

  /** `POST /api/computer/sessions/{id}/cancel`. Stops the agent. */
  computerCancel(id: string): Promise<unknown> {
    return this.call("POST", `/api/computer/sessions/${encodeURIComponent(id)}/cancel`, {});
  }

  /** `POST /api/computer/screen`. */
  computerScreen(): Promise<ComputerScreen> {
    return this.call("POST", "/api/computer/screen", {}) as Promise<ComputerScreen>;
  }

  /**
   * `POST /api/computer/act`.
   * `action` is `click`, `click_text`, `type`, `press`, `open_url`, `open_app`, and the other names the daemon accepts.
   * Coordinates are a 0–1000 grid.
   */
  computerAct(action: string, args: Record<string, unknown> = {}): Promise<ComputerActResult> {
    return this.call("POST", "/api/computer/act", { ...args, action }) as Promise<ComputerActResult>;
  }

  /** `GET /api/computer/routines`. */
  computerRoutines(): Promise<unknown> {
    return this.call("GET", "/api/computer/routines");
  }

  /** `POST /api/computer/routines/{id}/run`. */
  computerRunRoutine(id: string): Promise<unknown> {
    return this.call("POST", `/api/computer/routines/${encodeURIComponent(id)}/run`, {});
  }

  /** `GET /api/runs`. */
  runs(): Promise<RunList> {
    return this.call("GET", "/api/runs") as Promise<RunList>;
  }

  /** `GET /api/runs?since=`. `since` is a previous {@link RunList.seq}. */
  runsSince(since: number): Promise<RunList> {
    return this.call("GET", `/api/runs?since=${since}`) as Promise<RunList>;
  }

  /** `GET /api/runs/{id}`. */
  run(id: string): Promise<RunSummary> {
    return this.call("GET", `/api/runs/${encodeURIComponent(id)}`) as Promise<RunSummary>;
  }

  /** `POST /api/runs`. The daemon answers `202` once the run is started. */
  start(run: StartRun): Promise<Accepted> {
    return this.call("POST", "/api/runs", run) as Promise<Accepted>;
  }

  /** `POST /api/runs/{id}/approve`. `note` is read by the master before workers start. */
  approve(id: string, note?: string): Promise<Accepted> {
    const body = note ? { note } : {};
    return this.call("POST", `/api/runs/${encodeURIComponent(id)}/approve`, body) as Promise<Accepted>;
  }

  /** `POST /api/runs/{id}/reject`. A prompt makes the run plan again. */
  reject(id: string, prompt?: string): Promise<Accepted> {
    const body = prompt ? { prompt } : {};
    return this.call("POST", `/api/runs/${encodeURIComponent(id)}/reject`, body) as Promise<Accepted>;
  }

  /** `POST /api/runs/{id}/resume`. */
  resume(id: string): Promise<Accepted> {
    return this.call("POST", `/api/runs/${encodeURIComponent(id)}/resume`, {}) as Promise<Accepted>;
  }

  /** `POST /api/runs/{id}/cancel`. */
  cancel(id: string): Promise<Accepted> {
    return this.call("POST", `/api/runs/${encodeURIComponent(id)}/cancel`, {}) as Promise<Accepted>;
  }

  /** `POST /api/runs/{id}/undo`. */
  undo(id: string): Promise<unknown> {
    return this.call("POST", `/api/runs/${encodeURIComponent(id)}/undo`, {});
  }

  /** `GET /api/runs/{id}/events`. `after` is the previous {@link EventPage.next}. */
  events(id: string, after?: number): Promise<EventPage> {
    const query = after === undefined ? "" : `?after=${after}`;
    return this.call("GET", `/api/runs/${encodeURIComponent(id)}/events${query}`) as Promise<EventPage>;
  }

  /** `GET /api/projects`. */
  projects(): Promise<unknown> {
    return this.call("GET", "/api/projects");
  }

  /** `GET /api/providers`. */
  providers(): Promise<unknown> {
    return this.call("GET", "/api/providers");
  }

  /** `GET /api/doctor`. */
  doctor(): Promise<unknown> {
    return this.call("GET", "/api/doctor");
  }

  /**
   * Send any daemon route.
   * `path` starts with `/`. `body` is JSON for requests that have one.
   * An empty success body becomes `null`.
   */
  async call(method: string, path: string, body?: unknown): Promise<unknown> {
    if (!path.startsWith("/") || path.includes("://") || path.includes("\0")) {
      throw new TaskmasterError(0, `path must start with /: ${path}`);
    }
    const headers: Record<string, string> = {};
    if (this.token) headers.Authorization = `Bearer ${this.token}`;
    let payload: string | undefined;
    if (body !== undefined) {
      headers["Content-Type"] = "application/json";
      payload = JSON.stringify(body);
    }
    let response: Response;
    try {
      response = await this.fetchImpl(this.baseUrl + path, {
        method,
        headers,
        body: payload,
        signal: AbortSignal.timeout(this.timeoutMs),
      });
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      throw new TaskmasterError(0, message);
    }
    const text = await response.text();
    let parsed: unknown = null;
    if (text.trim().length > 0) {
      try {
        parsed = JSON.parse(text) as unknown;
      } catch {
        if (!response.ok) throw new TaskmasterError(response.status, text);
        throw new TaskmasterError(response.status, "response was not JSON");
      }
    }
    if (!response.ok) {
      const message =
        parsed && typeof parsed === "object" && parsed !== null && "error" in parsed && typeof parsed.error === "string" && parsed.error.length > 0
          ? parsed.error
          : text.trim() || response.statusText || `HTTP ${response.status}`;
      throw new TaskmasterError(response.status, message);
    }
    return parsed;
  }
}
