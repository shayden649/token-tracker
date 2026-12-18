// Token Tracker sync: keeps each computer's hourly usage rows and hands
// everyone's back, so both computers show the combined history.
//
// Wire format v1 (the app's side is build/src-tauri/src/sync.rs):
//   POST /<key>/push                {version, machine: {id, name, os, last_seen}, rows: [UsageRow]}
//   GET  /<key>/pull?since=<ms>     -> {version, now, rows: [UsageRow], machines: [Machine]}
//   GET  /<key>/ping                -> {ok: true, version}
// `since` and `now` are this server's clock in milliseconds.
// A wrong key gets 404, which the app reads as "the sync address was refused".

export interface Env {
  DB: D1Database;
  /**
   * SHA-256 of the private key at the end of the sync address, as 64 hex
   * characters. Only the fingerprint is kept here, never the key itself.
   * Set with `wrangler secret put SYNC_KEY_SHA256`.
   */
  SYNC_KEY_SHA256: string;
  /**
   * Optional: fingerprints of more keys, comma-separated, so each computer can
   * have its own key (no need to carry one key between them). Every key opens
   * the same shared data. Set with `wrangler secret put SYNC_EXTRA_KEYS_SHA256`.
   */
  SYNC_EXTRA_KEYS_SHA256?: string;
}

const VERSION = 1;
const MAX_ROWS = 1000; // the app sends 250 at a time
const MAX_BODY = 2_000_000; // bytes
const MAX_TEXT = 200;
const MIN_KEY = 24;

export interface UsageRow {
  machine: string;
  provider: string;
  source: string;
  model: string;
  hour: number;
  input: number;
  output: number;
  cache_write_5m: number;
  cache_write_1h: number;
  cache_read: number;
  updated: number;
}

export interface Machine {
  id: string;
  name: string;
  os: string;
  last_seen: number;
}

const ROW_COLUMNS = "machine, provider, source, model, hour, input, output, cache_write_5m, cache_write_1h, cache_read, updated";

// Unchanged rows are skipped, so a computer re-sending what it already sent
// costs no writes (the free plan allows 100,000 rows written a day).
const UPSERT_ROW = `INSERT INTO usage (${ROW_COLUMNS}, received)
  VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
  ON CONFLICT (machine, provider, source, model, hour) DO UPDATE SET
    input = excluded.input,
    output = excluded.output,
    cache_write_5m = excluded.cache_write_5m,
    cache_write_1h = excluded.cache_write_1h,
    cache_read = excluded.cache_read,
    updated = excluded.updated,
    received = excluded.received
  WHERE input != excluded.input OR output != excluded.output
    OR cache_write_5m != excluded.cache_write_5m OR cache_write_1h != excluded.cache_write_1h
    OR cache_read != excluded.cache_read`;

const UPSERT_MACHINE = `INSERT INTO machines (id, name, os, last_seen) VALUES (?1, ?2, ?3, ?4)
  ON CONFLICT (id) DO UPDATE SET name = excluded.name, os = excluded.os, last_seen = excluded.last_seen`;

class Bad extends Error {}

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" },
  });
}

const notFound = () => json({ error: "Not found" }, 404);

function fromHex(hex: string | undefined): Uint8Array | null {
  if (!hex || !/^[0-9a-f]{64}$/i.test(hex)) return null;
  return Uint8Array.from(hex.match(/../g)!, (b) => parseInt(b, 16));
}

/** Checks the key from the address against the stored fingerprints without leaking how much matched. */
async function keyMatches(given: string, env: Env): Promise<boolean> {
  if (given.length < MIN_KEY) return false;
  const fingerprints = [env.SYNC_KEY_SHA256, ...(env.SYNC_EXTRA_KEYS_SHA256 ?? "").split(",")]
    .map((h) => fromHex(h?.trim()))
    .filter((h): h is Uint8Array => h !== null);
  if (fingerprints.length === 0) return false;
  const actual = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(given)));
  let ok = false;
  for (const expected of fingerprints) {
    // Check every one, so the time taken doesn't show which matched.
    if (crypto.subtle.timingSafeEqual(actual, expected)) ok = true;
  }
  return ok;
}

function text(v: unknown, what: string): string {
  if (typeof v !== "string" || v.length === 0 || v.length > MAX_TEXT) throw new Bad(`${what} must be text of 1 to ${MAX_TEXT} characters`);
  return v;
}

function count(v: unknown, what: string, fallback?: number): number {
  if (v === undefined && fallback !== undefined) return fallback;
  if (typeof v !== "number" || !Number.isSafeInteger(v) || v < 0) throw new Bad(`${what} must be a whole number, 0 or more`);
  return v;
}

function parseRow(v: unknown, i: number): UsageRow {
  if (!v || typeof v !== "object") throw new Bad(`rows[${i}] must be an object`);
  const r = v as Record<string, unknown>;
  const at = `rows[${i}]`;
  return {
    machine: text(r.machine, `${at}.machine`),
    provider: text(r.provider, `${at}.provider`),
    source: text(r.source, `${at}.source`),
    model: text(r.model, `${at}.model`),
    hour: count(r.hour, `${at}.hour`),
    input: count(r.input, `${at}.input`),
    output: count(r.output, `${at}.output`),
    cache_write_5m: count(r.cache_write_5m, `${at}.cache_write_5m`),
    cache_write_1h: count(r.cache_write_1h, `${at}.cache_write_1h`),
    cache_read: count(r.cache_read, `${at}.cache_read`),
    updated: count(r.updated, `${at}.updated`, 0),
  };
}

function parsePush(body: unknown): { machine: Machine; rows: UsageRow[] } {
  if (!body || typeof body !== "object") throw new Bad("The body must be a JSON object");
  const b = body as Record<string, unknown>;
  if (b.version !== VERSION) throw new Bad(`This sync speaks version ${VERSION}; the app sent version ${String(b.version)}`);
  const m = b.machine as Record<string, unknown> | undefined;
  if (!m || typeof m !== "object") throw new Bad("machine is missing");
  const machine: Machine = {
    id: text(m.id, "machine.id"),
    name: text(m.name, "machine.name"),
    os: text(m.os, "machine.os"),
    last_seen: count(m.last_seen, "machine.last_seen", 0),
  };
  const rows = b.rows ?? [];
  if (!Array.isArray(rows)) throw new Bad("rows must be a list");
  if (rows.length > MAX_ROWS) throw new Bad(`Send at most ${MAX_ROWS} rows at a time`);
  return { machine, rows: rows.map(parseRow) };
}

async function push(request: Request, env: Env): Promise<Response> {
  const size = Number(request.headers.get("content-length") ?? 0);
  if (size > MAX_BODY) return json({ error: "The body is too large" }, 413);
  let body: unknown;
  try {
    body = await request.json();
  } catch {
    throw new Bad("The body is not valid JSON");
  }
  const { machine, rows } = parsePush(body);
  const now = Date.now();
  // last_seen is this server's clock, so both computers agree on it.
  const stmts = [env.DB.prepare(UPSERT_MACHINE).bind(machine.id, machine.name, machine.os, now)];
  for (const r of rows) {
    stmts.push(
      env.DB.prepare(UPSERT_ROW).bind(
        r.machine, r.provider, r.source, r.model, r.hour,
        r.input, r.output, r.cache_write_5m, r.cache_write_1h, r.cache_read, r.updated, now,
      ),
    );
  }
  // One batch is one transaction: all of it is stored, or none of it.
  const results = await env.DB.batch(stmts);
  const stored = results.slice(1).reduce((n, res) => n + (res.meta.changes ?? 0), 0);
  return json({ ok: true, version: VERSION, received: rows.length, stored });
}

async function pull(url: URL, env: Env): Promise<Response> {
  const raw = url.searchParams.get("since") ?? "0";
  if (!/^\d{1,16}$/.test(raw)) throw new Bad("since must be a whole number of milliseconds");
  const since = Number(raw);
  // Taken before reading, so anything stored during the read is sent again next
  // time rather than missed (the app also overlaps by two minutes).
  const now = Date.now();
  const [rows, machines] = await env.DB.batch([
    env.DB.prepare(`SELECT ${ROW_COLUMNS} FROM usage WHERE received >= ?1 ORDER BY received`).bind(since),
    env.DB.prepare("SELECT id, name, os, last_seen FROM machines ORDER BY id"),
  ]);
  return json({ version: VERSION, now, rows: rows.results as unknown as UsageRow[], machines: machines.results as unknown as Machine[] });
}

export default {
  async fetch(request, env): Promise<Response> {
    const url = new URL(request.url);
    const parts = url.pathname.split("/").filter(Boolean);
    if (parts.length !== 2) return notFound();
    const [key, action] = parts;
    if (!(await keyMatches(key, env))) return notFound();

    try {
      if (action === "ping" && request.method === "GET") return json({ ok: true, version: VERSION });
      if (action === "pull" && request.method === "GET") return await pull(url, env);
      if (action === "push" && request.method === "POST") return await push(request, env);
      if (["ping", "pull", "push"].includes(action)) return json({ error: "Method not allowed" }, 405);
      return notFound();
    } catch (e) {
      if (e instanceof Bad) return json({ error: e.message }, 400);
      console.error("sync failed", action, e instanceof Error ? e.message : e);
      return json({ error: "Sync could not store or read the data. Try again in a minute." }, 500);
    }
  },
} satisfies ExportedHandler<Env>;
