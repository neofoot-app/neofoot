// The email accounts alone, with a storage, a clock and a Resend of our own: no server needed.
import { beforeEach, test } from "node:test";
import assert from "node:assert/strict";
import { EmailAuth, readAddress } from "../src/email-auth.ts";

let data, mails, now, resendOk;
const storage = {
  get: async (k) => structuredClone(data.get(k)),
  put: async (k, v) => void data.set(k, structuredClone(v)),
  delete: async (k) => data.delete(k),
};
Date.now = () => now;
globalThis.fetch = async (url, init) => {
  mails.push({ url, ...JSON.parse(init.body) });
  return new Response("{}", { status: resendOk ? 200 : 429 });
};
beforeEach(() => {
  data = new Map();
  mails = [];
  now = 1_800_000_000_000;
  resendOk = true;
});

const hub = new EmailAuth(storage, { RESEND_API_KEY: "k" });
const ask = async (action, body, ip = "10.0.0.1") => {
  const r = await hub.handle(action, body, ip);
  return { status: r.status, ...(await r.json()) };
};
const lastCode = () => mails.at(-1).subject.slice(0, 6);
const wrongCode = () => (lastCode() === "000000" ? "111111" : "000000");
const email = "ana.silva@example.com";
const password = "password123";
async function signup(to = email, ip) {
  assert.equal((await ask("register", { email: to, password, handle: "Ana" }, ip)).sent, true);
  return ask("verify", { email: to, code: lastCode() }, ip);
}

test("without the key there are no email accounts", async () => {
  assert.equal((await new EmailAuth(storage, {}).handle("login", { email }, "")).status, 503);
});

test("the account only exists after the code", async () => {
  await ask("register", { email, password, handle: "Ana" });
  assert.equal(data.get("accounts"), undefined);
  assert.equal((await ask("login", { email, password })).error, "wrong");
  const made = await ask("verify", { email, code: lastCode() });
  assert.equal(made.handle, "Ana");
  assert.equal(data.get("sessions")[made.token], made.account_id);
  assert.equal((await ask("verify", { email, code: lastCode() })).error, "code");
  now += 120_000;
  assert.equal((await ask("register", { email, password })).error, "taken");
  assert.ok(!JSON.stringify([...data]).includes(password));
});

test("a code dies after five wrong tries or ten minutes", async () => {
  await ask("register", { email, password });
  const right = lastCode();
  for (let i = 0; i < 5; i++) assert.equal((await ask("verify", { email, code: wrongCode() })).error, "code");
  assert.equal((await ask("verify", { email, code: right })).error, "code");
  now += 61_000;
  await ask("register", { email, password });
  now += 10 * 60_000 + 1;
  assert.equal((await ask("verify", { email, code: lastCode() })).error, "code");
});

test("tries made at the same time all count", async () => {
  await ask("register", { email, password });
  const right = lastCode();
  await Promise.all(Array.from({ length: 20 }, () => ask("verify", { email, code: wrongCode() })));
  assert.equal((await ask("verify", { email, code: right })).error, "code");
  const at = Promise.all(Array.from({ length: 20 }, () => ask("login", { email, password: "x" })));
  assert.ok((await at).some((r) => r.error === "limit"));
});

test("a forgotten password comes back by email and closes the other sessions", async () => {
  const first = await signup();
  now += 61_000;
  assert.equal((await ask("forgot", { email })).sent, true);
  const reset = await ask("reset", { email, code: lastCode(), password: "another-one" });
  assert.equal(reset.account_id, first.account_id);
  assert.deepEqual(Object.keys(data.get("sessions")), [reset.token]);
  assert.equal((await ask("login", { email, password })).error, "wrong");
  assert.ok((await ask("login", { email, password: "another-one" })).token);
});

test("forgot says the same for an address without an account, and mails nobody", async () => {
  assert.deepEqual(await ask("forgot", { email }), { status: 200, sent: true });
  assert.equal(mails.length, 0);
});

test("a signup code does not reset a password", async () => {
  await ask("register", { email, password });
  assert.equal((await ask("reset", { email, code: lastCode(), password })).error, "code");
});

test("too many wrong passwords stop that place, not the owner elsewhere", async () => {
  await signup();
  for (let i = 0; i < 8; i++) assert.equal((await ask("login", { email, password: "wrong-one" }, "10.9.9.9")).error, "wrong");
  assert.equal((await ask("login", { email, password }, "10.9.9.9")).error, "limit");
  assert.ok((await ask("login", { email, password })).token);
  now += 15 * 60_000;
  assert.ok((await ask("login", { email, password }, "10.9.9.9")).token);
});

test("the messages have a pace and a ceiling", async () => {
  await ask("register", { email, password });
  assert.equal((await ask("register", { email, password })).error, "wait");
  for (let i = 0; i < 4; i++) {
    now += 61_000;
    assert.equal((await ask("register", { email, password })).sent, true);
  }
  now += 61_000;
  assert.equal((await ask("register", { email, password }, "10.0.0.2")).error, "limit");
  let sent = 5;
  for (let i = 0; i < 100; i++) if ((await ask("forgot", { email: `p${i}@example.com` }, `10.1.${i}.1`)).sent) sent++;
  assert.equal(sent, 95);
  now += 24 * 3600_000;
  assert.equal((await ask("register", { email, password })).sent, true);
});

test("one home sends at most ten, whatever the address in its /64", async () => {
  const replies = [];
  for (let i = 0; i < 11; i++) replies.push((await ask("forgot", { email: `p${i}@example.com` }, `2804:14c:1:2:${i}::1`)).error);
  assert.deepEqual([replies[9], replies[10]], [undefined, "limit"]);
});

test("a refused message is told", async () => {
  resendOk = false;
  assert.equal((await ask("register", { email, password })).error, "send");
});

test("an account from before the codes is confirmed with one and keeps its id", async () => {
  const made = await signup();
  const accounts = data.get("accounts");
  delete accounts[made.account_id].verified;
  assert.equal((await ask("login", { email, password })).error, "unverified");
  now += 61_000;
  assert.equal((await signup()).account_id, made.account_id);
});

test("the addresses", async () => {
  assert.equal(readAddress(" Ana.Silva+x@GMail.com ").id, "anasilva@gmail.com");
  assert.equal(readAddress("ana.silva@outlook.com").id, "ana.silva@outlook.com");
  for (const bad of ["", "ana", "ana@x", "a b@x.com", "a@mailinator.com", "a@x.com, b@x.com", "a@x.com\nbcc:b@x.com", null, {}]) assert.equal(readAddress(bad), null);
  assert.equal((await ask("register", { email, password: "short" })).error, "password");
});
