// Small fake native messaging helper for the e2e run. Speaks the Issue 14 protocol
// (4-byte little-endian length + JSON) and learns everything from the messages.
import { appendFileSync } from "node:fs";

const LOG = process.env.PW_HELPER_LOG;
const VERSION = process.env.PW_HELPER_VERSION ?? "0.10.0";
const projects = [
  { id: "p1", title: "Adaptive Retrieval" },
  { id: "p2", title: "Thesis" },
];
const projectTitle = (id) => projects.find((p) => p.id === id)?.title ?? "Adaptive Retrieval";
const items = new Map();
const pieces = new Map();

function log(entry) {
  if (!LOG) return;
  appendFileSync(LOG, JSON.stringify(entry) + "\n");
}

function send(message) {
  const body = Buffer.from(JSON.stringify(message), "utf8");
  const head = Buffer.alloc(4);
  head.writeUInt32LE(body.length, 0);
  process.stdout.write(Buffer.concat([head, body]));
}

function error(re, code, message) {
  send({ re, body: { type: "error", code, message } });
}

function handle(message) {
  const re = message.seq;
  const body = message.body ?? {};
  if (body.type === "piece") {
    log({ type: "piece", item: body.item, n: body.n, bytes: Buffer.from(body.data, "base64").length });
  } else {
    log({ ...body, seq: re, protocol: message.protocol });
  }
  switch (body.type) {
    case "hello": {
      send({
        re,
        body: {
          type: "hello",
          protocol: 1,
          app_version: VERSION,
          extension_version: VERSION,
          app_running: true,
          projects,
          project: "p1",
        },
      });
      break;
    }
    case "piece": {
      let chunks = pieces.get(body.item);
      if (!chunks || body.n === 0) {
        chunks = [];
        pieces.set(body.item, chunks);
      }
      chunks[body.n] = Buffer.from(body.data, "base64");
      send({ re, body: { type: "ok" } });
      break;
    }
    case "save": {
      const request = body;
      const existing = items.get(request.item);
      const chunks = pieces.get(request.item) ?? [];
      const pdf = request.pdf ? Buffer.concat(chunks.filter(Boolean)) : null;
      if (request.pdf) pieces.delete(request.item);
      const hasPdf = request.pdf != null || existing?.pdf === "ok";
      const hasEntry = request.page != null || request.pasted != null || existing?.entry === "ok";
      const entry = hasEntry || hasPdf ? "ok" : "missing";
      const projectId = existing?.project?.id ?? request.project ?? "p1";
      const working = {
        item: request.item,
        phase: "working",
        outcome: null,
        project: { id: projectId, title: projectTitle(projectId) },
        citekey: existing?.citekey ?? null,
        title: request.page?.title ?? existing?.title ?? null,
        authors_short: existing?.authors_short ?? null,
        year: request.page?.year ?? existing?.year ?? null,
        entry: existing?.entry === "ok" ? "ok" : "pending",
        pdf: existing?.pdf === "ok" ? "ok" : "pending",
        message: null,
      };
      send({ re, body: { type: "item", ...working } });
      let outcome = "added";
      if (existing) outcome = request.pdf && existing.pdf !== "ok" ? "pdf-added" : "already-there";
      const title =
        request.page?.title ??
        existing?.title ??
        (request.pasted ? "Pasted paper" : hasPdf ? "Dropped PDF" : "Paper");
      const finalItem = {
        item: request.item,
        phase: "done",
        outcome,
        project: { id: projectId, title: projectTitle(projectId) },
        citekey: existing?.citekey ?? "paper2020",
        title,
        authors_short:
          existing?.authors_short ??
          (request.page?.authors?.length ? request.page.authors.slice(0, 3).join(", ") : null),
        year: request.page?.year ?? existing?.year ?? null,
        entry,
        pdf: hasPdf ? "ok" : "missing",
        message: null,
      };
      items.set(request.item, finalItem);
      if (pdf) {
        log({
          type: "pdf",
          item: request.item,
          bytes: pdf.length,
          header: pdf.subarray(0, 5).toString("latin1"),
        });
      }
      setTimeout(() => send({ re, body: { type: "item", ...finalItem } }), 80);
      break;
    }
    case "status": {
      const found = items.get(body.item);
      if (!found) error(re, "unknown-item", "Unknown item");
      else send({ re, body: { type: "item", ...found } });
      break;
    }
    case "undo": {
      const found = items.get(body.item);
      if (!found) {
        error(re, "unknown-item", "Unknown item");
        break;
      }
      const undone = { ...found, phase: "done", outcome: "undone" };
      items.set(body.item, undone);
      send({ re, body: { type: "item", ...undone } });
      break;
    }
    case "move": {
      const found = items.get(body.item);
      if (!found) {
        error(re, "unknown-item", "Unknown item");
        break;
      }
      const moved = { ...found, project: { id: body.project, title: projectTitle(body.project) } };
      items.set(body.item, moved);
      send({ re, body: { type: "item", ...moved } });
      break;
    }
    case "show": {
      send({ re, body: { type: "ok" } });
      break;
    }
    default:
      error(re, "bad-message", "Unknown request");
  }
}

let buffer = Buffer.alloc(0);
process.stdin.on("data", (chunk) => {
  buffer = Buffer.concat([buffer, chunk]);
  while (buffer.length >= 4) {
    const length = buffer.readUInt32LE(0);
    if (buffer.length < 4 + length) break;
    const raw = buffer.subarray(4, 4 + length).toString("utf8");
    buffer = buffer.subarray(4 + length);
    try {
      handle(JSON.parse(raw));
    } catch (err) {
      log({ type: "crash", error: String(err) });
    }
  }
});
process.stdin.on("end", () => process.exit(0));
process.stdin.resume();
