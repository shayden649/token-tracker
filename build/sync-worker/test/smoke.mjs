// Runs the sync Worker through wire format v1 against a local `wrangler dev`.
// Usage: npm run dev (in one terminal), then npm test.
// Reads the key from .dev.vars. Never point it at the real Worker: it writes test rows.
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const base = (process.argv[2] ?? "http://127.0.0.1:8787").replace(/\/$/, "");
if (!/^http:\/\/(127\.0\.0\.1|localhost)(:\d+)?$/.test(base)) {
  console.error("Only run this against a local wrangler dev address.");
  process.exit(1);
}
const vars = readFileSync(new URL("../.dev.vars", import.meta.url), "utf8");
const key = vars.match(/^SYNC_TEST_KEY=(.+)$/m)?.[1]?.trim();
assert.ok(key && key.length >= 24, ".dev.vars needs SYNC_TEST_KEY of 24+ characters");
const addr = `${base}/${key}`;

const run = Date.now().toString(36);
const MAC = `mac-${run}`, PC = `pc-${run}`, CHUNK = `chunk-${run}`, API = `API-${run}`;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const machine = (id) => ({ id, name: id === MAC ? "MacBook" : "Windows PC", os: id === MAC ? "macOS" : "Windows", last_seen: Date.now() });
const row = (m, hour, input, extra = {}) => ({
  machine: m, provider: "claude", source: "Claude Code", model: "claude-opus-5-5", hour,
  input, output: 10, cache_write_5m: 0, cache_write_1h: 0, cache_read: 100, updated: Date.now(), ...extra,
});
const push = (body) => fetch(`${addr}/push`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
const pull = async (since) => (await fetch(`${addr}/pull?since=${since}`)).json();

let passed = 0;
async function test(name, fn) {
  await fn();
  passed++;
  console.log(`ok  ${name}`);
}

const H = 1_796_000_400; // an hour, unix seconds
const start = (await pull(0)).now;

await test("ping answers with the right key", async () => {
  const r = await fetch(`${addr}/ping`);
  assert.equal(r.status, 200);
  assert.deepEqual(await r.json(), { ok: true, version: 1 });
});

await test("a wrong or short key is refused with 404", async () => {
  assert.equal((await fetch(`${base}/${"x".repeat(32)}/ping`)).status, 404);
  assert.equal((await fetch(`${base}/short/ping`)).status, 404);
  assert.equal((await fetch(`${base}/ping`)).status, 404);
  assert.equal((await fetch(`${addr}/ping/extra`)).status, 404);
});

const key2 = vars.match(/^SYNC_TEST_KEY_2=(.+)$/m)?.[1]?.trim();
if (key2) {
  await test("a second computer's own key (SYNC_EXTRA_KEYS_SHA256) also works", async () => {
    const r = await fetch(`${base}/${key2}/ping`);
    assert.equal(r.status, 200);
  });
}

await test("push stores new rows", async () => {
  const r = await push({ version: 1, machine: machine(MAC), rows: [row(MAC, H, 5), row(MAC, H + 3600, 7), row("account", H, 3, { source: API })] });
  assert.equal(r.status, 200);
  const j = await r.json();
  assert.equal(j.stored, 3);
});

await test("re-sending the same rows writes nothing", async () => {
  const j = await (await push({ version: 1, machine: machine(MAC), rows: [row(MAC, H, 5), row("account", H, 3, { source: API })] })).json();
  assert.equal(j.stored, 0);
});

await test("a changed row is stored again", async () => {
  const j = await (await push({ version: 1, machine: machine(MAC), rows: [row(MAC, H + 3600, 9)] })).json();
  assert.equal(j.stored, 1);
});

await test("an empty push just says hello", async () => {
  const r = await push({ version: 1, machine: machine(PC), rows: [] });
  assert.equal(r.status, 200);
  assert.equal((await r.json()).stored, 0);
});

await test("pull returns every row and machine since a time", async () => {
  const j = await pull(start);
  assert.equal(j.version, 1);
  assert.ok(j.now >= start);
  const mine = j.rows.filter((r) => r.hour >= H && r.hour <= H + 3600 && (r.machine === MAC || (r.machine === "account" && r.source === API)));
  assert.equal(mine.length, 3);
  const changed = mine.find((r) => r.machine === MAC && r.hour === H + 3600);
  assert.equal(changed.input, 9);
  assert.deepEqual(Object.keys(changed).sort(), ["cache_read", "cache_write_1h", "cache_write_5m", "hour", "input", "machine", "model", "output", "provider", "source", "updated"]);
  const ids = j.machines.map((m) => m.id);
  assert.ok(ids.includes(MAC) && ids.includes(PC));
  assert.deepEqual(Object.keys(j.machines[0]).sort(), ["id", "last_seen", "name", "os"]);
});

await test("pull since now only returns what changed after", async () => {
  const { now } = await pull(0);
  await sleep(5);
  assert.equal((await pull(now + 1)).rows.length, 0);
  await sleep(5);
  await push({ version: 1, machine: machine(PC), rows: [row(PC, H, 4)] });
  const after = await pull(now + 1);
  assert.equal(after.rows.length, 1);
  assert.equal(after.rows[0].machine, PC);
});

await test("a bad row stores nothing from that push", async () => {
  const r = await push({ version: 1, machine: machine(PC), rows: [row(PC, H + 7200, 1), row(PC, H + 10800, -1)] });
  assert.equal(r.status, 400);
  assert.match((await r.json()).error, /rows\[1\]\.input/);
  const j = await pull(start);
  assert.equal(j.rows.filter((x) => x.machine === PC && x.hour >= H + 7200).length, 0);
});

await test("a different version, bad JSON, bad since and wrong method are refused", async () => {
  assert.equal((await push({ version: 2, machine: machine(PC), rows: [] })).status, 400);
  assert.equal((await fetch(`${addr}/push`, { method: "POST", body: "{not json" })).status, 400);
  assert.equal((await fetch(`${addr}/pull?since=-5`)).status, 400);
  assert.equal((await fetch(`${addr}/pull?since=abc`)).status, 400);
  assert.equal((await fetch(`${addr}/push`)).status, 405);
  assert.equal((await fetch(`${addr}/ping`, { method: "POST" })).status, 405);
});

await test("too many rows in one push is refused", async () => {
  const rows = Array.from({ length: 1001 }, (_, i) => row(PC, H + i * 3600, 1));
  assert.equal((await push({ version: 1, machine: machine(PC), rows })).status, 400);
});

await test("the app's 250-row chunk is stored in one go", async () => {
  const rows = Array.from({ length: 250 }, (_, i) => row(CHUNK, H + i * 3600, i + 1));
  const j = await (await push({ version: 1, machine: machine(PC), rows })).json();
  assert.equal(j.stored, 250);
});

console.log(`\n${passed} checks passed`);
