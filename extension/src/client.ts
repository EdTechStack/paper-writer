import type { ChromePort, StorageArea } from "./chrome";
import type {
  BrowserId,
  ErrorCode,
  HelloReply,
  ItemState,
  Reply,
  ReplyBody,
  Request,
  RequestBody,
  SaveRequest,
} from "./protocol";
import { PDF_PIECE_BYTES, encodeBase64 } from "./pdf";
import { PENDING_RELOAD_KEY, PROTOCOL_RELOAD_KEY, RELOAD_KEY } from "./reload";

export const PROTOCOL = 1;
export const HOST_NAME = "io.github.edtechstack.paperwriter";
export { PENDING_RELOAD_KEY, PROTOCOL_RELOAD_KEY, RELOAD_KEY };

export type HelloInfo = HelloReply;
export type ClientErrorCode = ErrorCode | "not-found" | "disconnected" | "timeout";

export class HelperError extends Error {
  readonly code: ClientErrorCode;

  constructor(code: ClientErrorCode, message: string) {
    super(message);
    this.name = "HelperError";
    this.code = code;
  }
}

export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return String(error);
}

function classifyMessage(message: string): HelperError {
  if (/native messaging host not found|helper not found|not found|forbidden|no such file/i.test(message)) {
    return new HelperError("not-found", message);
  }
  return new HelperError("disconnected", message);
}

function classifyError(error: unknown): HelperError {
  if (error instanceof HelperError) return error;
  return classifyMessage(errorMessage(error));
}

export function isNotFound(error: unknown): boolean {
  if (error instanceof HelperError) return error.code === "not-found";
  return /native messaging host not found|helper not found|not found|forbidden/i.test(errorMessage(error));
}

export function isWrongVersion(error: unknown): boolean {
  return error instanceof HelperError && error.code === "wrong-version";
}

export interface Helper {
  onHello?: (hello: HelloInfo) => void;
  hello(): Promise<HelloInfo>;
  /** A new hello on the open port, or a new connection. */
  refresh(): Promise<HelloInfo>;
  save(
    request: SaveRequest,
    pdfBytes: Uint8Array | null,
    onItem?: (item: ItemState) => void,
  ): Promise<ItemState>;
  status(item: string): Promise<ItemState>;
  undo(item: string): Promise<ItemState>;
  move(item: string, project: string): Promise<ItemState>;
  show(item: string | null): Promise<void>;
}

export interface HelperClientOptions {
  connectNative: (host: string) => ChromePort;
  browser: BrowserId | null;
  extensionVersion: string;
  storageLocal: StorageArea;
  reload: () => void;
  lastError?: () => { message?: string } | undefined;
  hostName?: string;
  protocol?: number;
  helloAttempts?: number;
  helloRetryMs?: number;
  pieceTimeoutMs?: number;
}

interface PendingEntry {
  /** Returns true to keep waiting, false when the request is finished (resolved or rejected). */
  onBody: (body: ReplyBody) => boolean;
  fail: (error: Error) => void;
}

function isReply(value: unknown): value is Reply {
  if (!value || typeof value !== "object") return false;
  const reply = value as { re?: unknown; body?: unknown };
  return typeof reply.re === "number" && !!reply.body && typeof reply.body === "object";
}

/**
 * The port to the helper: numbered messages, repeated `hello` (Search loses the first ones),
 * 256 KB PDF pieces, reconnect after a disconnect, clear errors, and a one-time reload when
 * the helper names another extension version.
 */
export class HelperClient implements Helper {
  onHello?: (hello: HelloInfo) => void;

  private readonly connectNative: (host: string) => ChromePort;
  private readonly browser: BrowserId | null;
  private readonly extensionVersion: string;
  private readonly storageLocal: StorageArea;
  private readonly reload: () => void;
  private readonly lastError?: () => { message?: string } | undefined;
  private readonly hostName: string;
  private readonly protocol: number;
  private readonly helloAttempts: number;
  private readonly helloRetryMs: number;
  private readonly pieceTimeoutMs: number;

  private port: ChromePort | null = null;
  private helloInfo: HelloInfo | null = null;
  private connecting: Promise<HelloInfo> | null = null;
  private seq = 0;
  private readonly pending = new Map<number, PendingEntry>();

  constructor(options: HelperClientOptions) {
    this.connectNative = options.connectNative;
    this.browser = options.browser;
    this.extensionVersion = options.extensionVersion;
    this.storageLocal = options.storageLocal;
    this.reload = options.reload;
    this.lastError = options.lastError;
    this.hostName = options.hostName ?? HOST_NAME;
    this.protocol = options.protocol ?? PROTOCOL;
    this.helloAttempts = options.helloAttempts ?? 12;
    this.helloRetryMs = options.helloRetryMs ?? 500;
    this.pieceTimeoutMs = options.pieceTimeoutMs ?? 30_000;
  }

  hello(): Promise<HelloInfo> {
    return this.ensureHello();
  }

  async refresh(): Promise<HelloInfo> {
    if (this.connecting) return this.connecting;
    const port = this.port;
    if (!port) return this.ensureHello();
    try {
      const hello = await this.helloOnPort(port);
      if (this.port === port) this.helloInfo = hello;
      return hello;
    } catch {
      if (this.port === port) {
        this.port = null;
        this.helloInfo = null;
        try {
          port.disconnect();
        } catch {
          // already gone
        }
      }
      return this.ensureHello();
    }
  }

  private ensureHello(): Promise<HelloInfo> {
    if (this.port && this.helloInfo) return Promise.resolve(this.helloInfo);
    if (this.connecting) return this.connecting;
    const task = (async () => {
      let port: ChromePort;
      try {
        port = this.connectNative(this.hostName);
      } catch (error) {
        throw classifyError(error);
      }
      this.port = port;
      this.attachPort(port);
      const hello = await this.helloOnPort(port);
      this.helloInfo = hello;
      return hello;
    })();
    this.connecting = task;
    void task.then(
      () => {
        if (this.connecting === task) this.connecting = null;
      },
      () => {
        if (this.connecting === task) this.connecting = null;
        const port = this.port;
        this.port = null;
        this.helloInfo = null;
        if (port) {
          try {
            port.disconnect();
          } catch {
            // already gone
          }
        }
      },
    );
    return task;
  }

  private attachPort(port: ChromePort): void {
    port.onMessage.addListener((message) => this.onPortMessage(port, message));
    port.onDisconnect.addListener(() => this.onPortDisconnect(port));
  }

  private onPortMessage(port: ChromePort, message: unknown): void {
    if (port !== this.port) return;
    if (!isReply(message)) return;
    const entry = this.pending.get(message.re);
    if (!entry) return;
    const keep = entry.onBody(message.body);
    if (!keep && this.pending.get(message.re) === entry) this.pending.delete(message.re);
  }

  private onPortDisconnect(port: ChromePort): void {
    if (port !== this.port) return;
    const message = this.lastError?.()?.message ?? "The helper stopped";
    const error = classifyMessage(message);
    this.port = null;
    this.helloInfo = null;
    this.connecting = null;
    const entries = [...this.pending.values()];
    this.pending.clear();
    for (const entry of entries) entry.fail(error);
  }

  private helloOnPort(port: ChromePort): Promise<HelloInfo> {
    return new Promise<HelloInfo>((resolve, reject) => {
      const seq = ++this.seq;
      let attempts = 0;
      let timer: ReturnType<typeof setTimeout> | undefined;
      let finished = false;
      let wrongVersionPending = false;
      const finish = (error: Error | null, hello?: HelloInfo): void => {
        if (finished) return;
        finished = true;
        if (timer !== undefined) clearTimeout(timer);
        this.pending.delete(seq);
        if (error) {
          reject(error);
          return;
        }
        const info = hello as HelloInfo;
        void this.handleVersion(info).then(() => {
          this.onHello?.(info);
          resolve(info);
        });
      };
      this.pending.set(seq, {
        onBody: (body) => {
          if (body.type === "error") {
            if (body.code === "wrong-version") {
              if (wrongVersionPending) return false;
              wrongVersionPending = true;
              if (timer !== undefined) {
                clearTimeout(timer);
                timer = undefined;
              }
              void this.handleWrongVersionError().finally(() => {
                wrongVersionPending = false;
                finish(new HelperError(body.code, body.message));
              });
              return false;
            }
            finish(new HelperError(body.code, body.message));
            return false;
          }
          if (body.type === "hello") {
            finish(null, body);
            return false;
          }
          finish(new HelperError("internal", "Unexpected answer to hello"));
          return false;
        },
        fail: (error) => finish(error),
      });
      const request: Request = {
        protocol: this.protocol,
        seq,
        body: { type: "hello", browser: this.browser, extension_version: this.extensionVersion },
      };
      const limit = this.helloAttempts;
      const retryMs = this.helloRetryMs;
      function wait(): void {
        if (finished || wrongVersionPending) return;
        if (attempts >= limit) {
          finish(new HelperError("not-found", "The helper does not answer"));
          return;
        }
        timer = setTimeout(send, retryMs);
      }
      function send(): void {
        if (finished || wrongVersionPending) return;
        attempts++;
        try {
          port.postMessage(request);
        } catch (error) {
          finish(classifyError(error));
          return;
        }
        wait();
      }
      send();
    });
  }

  private async handleVersion(hello: HelloInfo): Promise<void> {
    try {
      const stored = await this.storageLocal.get([
        RELOAD_KEY,
        PENDING_RELOAD_KEY,
        PROTOCOL_RELOAD_KEY,
      ]);
      if (hello.protocol !== this.protocol) {
        const key = String(hello.protocol);
        if (stored[PROTOCOL_RELOAD_KEY] === key) return;
        await this.storageLocal.set({ [PROTOCOL_RELOAD_KEY]: key });
        this.reload();
        return;
      }
      if (!hello.extension_version || hello.extension_version === this.extensionVersion) return;
      if (stored[RELOAD_KEY] === hello.extension_version) return;
      if (stored[PENDING_RELOAD_KEY] !== hello.extension_version) {
        await this.storageLocal.set({ [PENDING_RELOAD_KEY]: hello.extension_version });
      }
    } catch {
      // If the version cannot be remembered, do not risk a reload loop.
    }
  }

  /** The helper answered hello with error `wrong-version`: reload once per own extension version. */
  private async handleWrongVersionError(): Promise<void> {
    try {
      const stored = await this.storageLocal.get(PROTOCOL_RELOAD_KEY);
      if (stored[PROTOCOL_RELOAD_KEY] === this.extensionVersion) return;
      await this.storageLocal.set({ [PROTOCOL_RELOAD_KEY]: this.extensionVersion });
      this.reload();
    } catch {
      // If it cannot be remembered, do not risk a reload loop.
    }
  }

  private async request(
    body: RequestBody,
    onAnswer?: (body: ReplyBody) => boolean,
    timeoutMs?: number,
  ): Promise<ReplyBody> {
    await this.ensureHello();
    const port = this.port;
    if (!port) throw new HelperError("disconnected", "The helper stopped");
    return new Promise<ReplyBody>((resolve, reject) => {
      const seq = ++this.seq;
      const request: Request = { protocol: this.protocol, seq, body };
      let timer: ReturnType<typeof setTimeout> | undefined;
      const clearTimer = (): void => {
        if (timer !== undefined) {
          clearTimeout(timer);
          timer = undefined;
        }
      };
      const entry: PendingEntry = {
        onBody: (replyBody) => {
          if (replyBody.type === "error") {
            clearTimer();
            reject(new HelperError(replyBody.code, replyBody.message));
            return false;
          }
          try {
            const done = onAnswer ? onAnswer(replyBody) : true;
            if (done) {
              clearTimer();
              resolve(replyBody);
            }
            return !done;
          } catch (error) {
            clearTimer();
            reject(error instanceof Error ? error : new Error(String(error)));
            return false;
          }
        },
        fail: (error) => {
          clearTimer();
          reject(error);
        },
      };
      this.pending.set(seq, entry);
      if (typeof timeoutMs === "number" && timeoutMs > 0) {
        timer = setTimeout(() => {
          if (this.pending.get(seq) !== entry) return;
          this.pending.delete(seq);
          clearTimer();
          reject(
            new HelperError("timeout", "The PDF piece was not answered in 30 seconds. Try again."),
          );
        }, timeoutMs);
      }
      try {
        port.postMessage(request);
      } catch (error) {
        if (this.pending.get(seq) === entry) this.pending.delete(seq);
        clearTimer();
        reject(classifyError(error));
      }
    });
  }

  async save(
    request: SaveRequest,
    pdfBytes: Uint8Array | null,
    onItem?: (item: ItemState) => void,
  ): Promise<ItemState> {
    await this.ensureHello();
    if (pdfBytes) {
      for (let offset = 0, n = 0; offset < pdfBytes.length; offset += PDF_PIECE_BYTES, n++) {
        const piece = pdfBytes.subarray(offset, offset + PDF_PIECE_BYTES);
        await this.piece(request.item, n, encodeBase64(piece));
      }
    }
    let final: ItemState | null = null;
    await this.request({ type: "save", ...request }, (body) => {
      if (body.type !== "item") throw new HelperError("internal", "Unexpected answer to save");
      onItem?.(body);
      if (body.phase === "done" || body.phase === "failed" || body.phase === "waiting") {
        final = body;
        return true;
      }
      return false;
    });
    if (!final) throw new HelperError("internal", "No answer to save");
    return final;
  }

  private async piece(item: string, n: number, data: string): Promise<void> {
    await this.request(
      { type: "piece", item, n, data },
      (body) => {
        if (body.type !== "ok") throw new HelperError("internal", "Unexpected answer to a PDF piece");
        return true;
      },
      this.pieceTimeoutMs,
    );
  }

  async status(item: string): Promise<ItemState> {
    let state: ItemState | null = null;
    await this.request({ type: "status", item }, (body) => {
      if (body.type !== "item") throw new HelperError("internal", "Unexpected answer to status");
      state = body;
      return true;
    });
    if (!state) throw new HelperError("internal", "No answer to status");
    return state;
  }

  private async finalItem(body: RequestBody): Promise<ItemState> {
    let state: ItemState | null = null;
    await this.request(body, (answer) => {
      if (answer.type !== "item") throw new HelperError("internal", "Unexpected answer from the helper");
      state = answer;
      return answer.phase === "done" || answer.phase === "failed" || answer.phase === "waiting";
    });
    if (!state) throw new HelperError("internal", "No answer from the helper");
    return state;
  }

  undo(item: string): Promise<ItemState> {
    return this.finalItem({ type: "undo", item });
  }

  move(item: string, project: string): Promise<ItemState> {
    return this.finalItem({ type: "move", item, project });
  }

  async show(item: string | null): Promise<void> {
    await this.request({ type: "show", item });
  }

  disconnect(): void {
    const port = this.port;
    this.port = null;
    this.helloInfo = null;
    this.connecting = null;
    if (port) {
      try {
        port.disconnect();
      } catch {
        // already gone
      }
    }
    const error = new HelperError("disconnected", "The helper stopped");
    const entries = [...this.pending.values()];
    this.pending.clear();
    for (const entry of entries) entry.fail(error);
  }
}
