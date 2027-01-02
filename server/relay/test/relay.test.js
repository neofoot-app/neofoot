// End-to-end tests for NeoFoot Multiplayer v2 Relay + Official Weekly League Server
// Run against `wrangler dev --var RESEND_API_KEY:test --var RESEND_API_URL:http://127.0.0.1:8799`
// (this file plays Resend on that port): RELAY=http://localhost:8787 npm test
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import http from "node:http";

const mails = [];
const resend = http.createServer(async (req, res) => {
  let body = "";
  for await (const part of req) body += part;
  mails.push(JSON.parse(body));
  res.end(JSON.stringify({ id: "1" }));
});
before(() => new Promise((r) => resend.listen(8799, "127.0.0.1", r)));
after(() => resend.close());

const RELAY = process.env.RELAY ?? "http://localhost:8787";
const WS = RELAY.replace(/^http/, "ws");

function key(name) {
  return (name + "-0123456789abcdef0123456789").slice(0, 32);
}

function connect(code, k, name, extra = "") {
  const ws = new WebSocket(`${WS}/rooms/${code}/ws?key=${k}&name=${name}${extra}`);
  ws.binaryType = "arraybuffer";
  const inbox = [];
  const waiters = [];
  ws.onmessage = (e) => {
    const m = typeof e.data === "string" ? JSON.parse(e.data) : new Uint8Array(e.data);
    const w = waiters.findIndex((w) => w.match(m));
    if (w >= 0) waiters.splice(w, 1)[0].resolve(m);
    else inbox.push(m);
  };
  const next = (match = () => true) =>
    new Promise((resolve, reject) => {
      const i = inbox.findIndex(match);
      if (i >= 0) return resolve(inbox.splice(i, 1)[0]);
      waiters.push({ match, resolve });
      setTimeout(() => reject(new Error("timeout")), 5000);
    });
  const open = new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = reject;
  });
  return { ws, next, open };
}

async function room(body) {
  const r = await fetch(`${RELAY}/rooms`, { method: "POST", body: JSON.stringify(body) });
  return r.json();
}

test("the host and a player talk through the room", async () => {
  const { code } = await room({ key: key("host"), title: "Liga dos amigos", listed: true, version: "0.3.0", max_coaches: 20, format: "private" });
  assert.match(code, /^[A-Z0-9]{6}$/);
  const host = connect(code, key("host"), "Ana", "&host=1");
  await host.open;
  assert.equal((await host.next()).t, "welcome");
  const player = connect(code, key("bia"), "Bia");
  await player.open;
  const welcome = await player.next();
  assert.equal(welcome.t, "welcome");
  const join = await host.next((m) => m.t === "join");
  assert.equal(join.name, "Bia");
  player.ws.send(new Uint8Array([7, 8, 9]));
  const got = await host.next((m) => m instanceof Uint8Array);
  assert.deepEqual([...got], [0, 0, 0, welcome.peer, 7, 8, 9]);
  host.ws.send(new Uint8Array([0, 0, 0, welcome.peer, 1, 2]));
  assert.deepEqual([...(await player.next((m) => m instanceof Uint8Array))], [1, 2]);
  const list = await (await fetch(`${RELAY}/rooms`)).json();
  assert.ok(list.rooms.some((r) => r.code === code && r.title === "Liga dos amigos" && r.max_coaches === 20));
  host.ws.send(JSON.stringify({ t: "meta", title: "Liga dos amigos", listed: true, cohosts: [key("bia")] }));
  await new Promise((r) => setTimeout(r, 200));
  host.ws.close();
  assert.equal((await player.next((m) => m.t === "host")).peer, 0);
  player.ws.send(JSON.stringify({ t: "claim" }));
  assert.equal((await player.next((m) => m.t === "host")).peer, welcome.peer);
  player.ws.close();
});

test("a room with a password turns the wrong one away", async () => {
  const { code } = await room({ key: key("carla"), title: "Fechada", password: "segredo" });
  const host = connect(code, key("carla"), "Carla", "&host=1");
  await host.open;
  const wrong = new WebSocket(`${WS}/rooms/${code}/ws?key=${key("dani")}&name=Dani&password=errada`);
  await assert.rejects(new Promise((resolve, reject) => { wrong.onopen = resolve; wrong.onerror = () => reject(new Error("refused")); }));
  const right = connect(code, key("dani"), "Dani", "&password=segredo");
  await right.open;
  right.ws.close();
  host.ws.close();
});

test("another host cannot take a room that is not his", async () => {
  const { code } = await room({ key: key("edu"), title: "Do Edu" });
  const again = await room({ key: key("fabi"), code });
  assert.notEqual(again.code, code);
  const mine = await room({ key: key("edu"), code });
  assert.equal(mine.code, code);
});

test("official weekly catalog, email account and 4-room cap", async () => {
  const catalog = await (await fetch(`${RELAY}/official/catalog`)).json();
  assert.equal(catalog.max_concurrent_rooms, 4);
  assert.ok(catalog.daily_rooms.length >= 1);
  assert.ok(catalog.lightning_rooms.length >= 1);

  const email = `tester-${Date.now()}@example.com`;
  const auth = async (action, body) => {
    const r = await fetch(`${RELAY}/auth/email/${action}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
    return { status: r.status, ...(await r.json()) };
  };
  assert.deepEqual(await auth("register", { email, password: "password123", handle: "TecnicoTest" }), { status: 200, sent: true });
  const sent = mails.find((m) => m.to[0] === email);
  assert.equal(sent.from, "NeoFoot <login@neofoot.app>");
  const signup = await auth("verify", { email, code: sent.subject.slice(0, 6) });
  assert.ok(signup.token);
  assert.equal(signup.provider, "email");
  assert.equal((await auth("login", { email, password: "password123" })).account_id, signup.account_id);
  assert.equal((await auth("nothing", { email })).status, 404);
  assert.equal((await fetch(`${RELAY}/auth/discord/complete`, { method: "POST", body: "{}" })).status, 404);

  // Join 4 official rooms (cap = 4)
  const codes = [];
  for (const [format, create_own_club] of [
    ["daily", false],
    ["lightning", false],
    ["daily", true],
    ["lightning", true],
  ]) {
    const res = await fetch(`${RELAY}/official/join`, {
      method: "POST",
      headers: { "content-type": "application/json", authorization: `Bearer ${signup.token}` },
      body: JSON.stringify({ format, create_own_club }),
    });
    assert.equal(res.status, 200);
    const data = await res.json();
    assert.match(data.code, /^[A-Z0-9]{6}$/);
    codes.push(data.code);
  }

  // 5th concurrent room must be refused with 409
  const fifth = await fetch(`${RELAY}/official/join`, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${signup.token}` },
    body: JSON.stringify({ format: "daily", create_own_club: false }),
  });
  assert.equal(fifth.status, 409);

  const me = await (await fetch(`${RELAY}/official/me`, { headers: { authorization: `Bearer ${signup.token}` } })).json();
  assert.equal(me.active_rooms.length, 4);

  assert.equal(me.handle, "TecnicoTest");

  // only the rooms write the podium
  const pod = await fetch(`${RELAY}/official/podium`, { method: "POST", body: "{}" });
  assert.equal(pod.status, 404);
});
