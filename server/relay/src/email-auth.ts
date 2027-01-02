// Email and password accounts of the official rooms. An account is only made once the code sent to
// the address comes back, so nobody signs up with somebody else's email; the same kind of code
// gives a forgotten password back. Everything runs inside the OfficialHub.
//
// The answers carry a short error word and the game turns it into text:
// off, email, password, taken, unverified, wrong, code, wait, limit, send.

export interface EmailEnv {
  /** Resend's key (`wrangler secret put RESEND_API_KEY`); without it the email accounts are off. */
  RESEND_API_KEY?: string;
  /** Tests only: a stand-in for Resend. */
  RESEND_API_URL?: string;
}

export interface EmailAccount {
  id: string;
  email: string;
  password_hash: string;
  handle: string;
  avatar_url?: string;
  provider: "email" | "discord";
  created_at: number;
  /** The address answered a code. Accounts from before the codes do not have it. */
  verified?: boolean;
}

interface PendingCode {
  salt: string;
  code_hash: string;
  tries: number;
  until: number;
  /** Sign-up only: what the account will be made with. */
  email?: string;
  password_hash?: string;
  handle?: string;
}

interface SentMail {
  to: string;
  ip: string;
  at: number;
}

interface LoginFail {
  email: string;
  ip: string;
  at: number;
}

export const EMAIL_ACTIONS = ["register", "verify", "login", "forgot", "reset"];

const CODE_MS = 10 * 60_000;
const CODE_TRIES = 5;
const DAY_MS = 24 * 3600_000;
const SEND_GAP_MS = 60_000;
const SENDS_PER_ADDRESS = 5;
const SENDS_PER_IP = 10;
// Resend's free plan stops at 100 a day
const SENDS_PER_DAY = 95;
const FAIL_MS = 15 * 60_000;
const FAILS_PER_PAIR = 8;
const FAILS_PER_IP = 30;
const FAILS_PER_ADDRESS = 60;
const FAILS_KEPT = 2000;
// the most the Workers runtime allows
const ITERATIONS = 100_000;
const OLD_ITERATIONS = 60_000;

const DISPOSABLE = new Set([
  "10minutemail.com", "dispostable.com", "fakeinbox.com", "getnada.com", "grr.la", "guerrillamail.com", "guerrillamail.net",
  "mailcatch.com", "maildrop.cc", "mailinator.com", "mailnesia.com", "mintemail.com", "moakt.com", "mohmal.com", "sharklasers.com",
  "temp-mail.org", "tempmail.com", "tempr.email", "throwawaymail.com", "trashmail.com", "yopmail.com", "yopmail.net",
]);

const hex = (bytes: Uint8Array) => Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
const randomHex = (length: number) => hex(crypto.getRandomValues(new Uint8Array(length)));

async function sha256(text: string): Promise<string> {
  return hex(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text))));
}

function same(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
}

async function derive(password: string, salt: string, iterations: number): Promise<string> {
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(password), "PBKDF2", false, ["deriveBits"]);
  return hex(new Uint8Array(await crypto.subtle.deriveBits({ name: "PBKDF2", salt: new TextEncoder().encode(salt), iterations, hash: "SHA-256" }, key, 256)));
}

/** `salt:hash:iterations`; the first accounts have no third part. */
async function hashPassword(password: string): Promise<string> {
  const salt = randomHex(16);
  return `${salt}:${await derive(password, salt, ITERATIONS)}:${ITERATIONS}`;
}

async function verifyPassword(password: string, stored: string): Promise<boolean> {
  const [salt, hash, iterations] = stored.split(":");
  const made = await derive(password, salt || "none", Number(iterations) || OLD_ITERATIONS);
  return Boolean(salt && hash) && same(made, hash);
}

function randomCode(): string {
  // the values past the last whole million would favour the low codes
  const limit = Math.floor(0x1_0000_0000 / 1_000_000) * 1_000_000;
  const n = new Uint32Array(1);
  do crypto.getRandomValues(n);
  while (n[0] >= limit);
  return String(n[0] % 1_000_000).padStart(6, "0");
}

/** The address as typed, lowercased, and the one it counts as: Gmail ignores dots and `+tags`. */
export function readAddress(raw: unknown): { to: string; id: string } | null {
  const to = String(raw ?? "").trim().toLowerCase();
  if (to.length > 120 || !/^[a-z0-9._%+-]+@([a-z0-9-]+\.)+[a-z]{2,}$/.test(to)) return null;
  const at = to.lastIndexOf("@");
  let name = to.slice(0, at);
  let domain = to.slice(at + 1);
  if (DISPOSABLE.has(domain)) return null;
  if (domain === "googlemail.com") domain = "gmail.com";
  if (domain === "gmail.com") name = name.split("+")[0].replaceAll(".", "");
  return name ? { to, id: `${name}@${domain}` } : null;
}

/** An IPv6 home has a whole /64, so that is what counts. */
function network(ip: string): string {
  if (!ip.includes(":")) return ip;
  const [head, tail] = ip.split("::");
  const left = head.split(":").filter(Boolean);
  const right = (tail ?? "").split(":").filter(Boolean);
  const full = tail === undefined ? left : [...left, ...Array(Math.max(0, 8 - left.length - right.length)).fill("0"), ...right];
  return full.slice(0, 4).join(":");
}

function mail(kind: "signup" | "reset", code: string) {
  const title = kind === "signup" ? "Confirme seu e-mail" : "Crie uma nova senha";
  const body = kind === "signup" ? "Digite este código no jogo para criar sua conta." : "Digite este código no jogo para trocar sua senha.";
  const subject = `${code} é o seu código do NeoFoot`;
  const text = `NeoFoot\n\n${body}\n\n${code}\n\nEle vale por 10 minutos e só pode ser usado uma vez.\nNão pediu este código? Pode ignorar este e-mail. Não passe o código para ninguém.\n`;
  const html = `<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="dark">
<meta name="supported-color-schemes" content="dark">
<title>${title}</title>
</head>
<body style="margin:0;padding:0;background-color:#0b111e;">
<div style="display:none;max-height:0;overflow:hidden;opacity:0;">${body}</div>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" bgcolor="#0b111e" style="background-color:#0b111e;">
<tr><td align="center" style="padding:32px 16px;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="max-width:480px;font-family:'Segoe UI',Roboto,Helvetica,Arial,sans-serif;">
<tr><td align="center" style="padding-bottom:20px;">
<img src="https://neofoot.app/favicon.png" width="64" height="64" alt="" style="display:block;border:0;">
<div style="padding-top:10px;font-size:22px;line-height:28px;font-weight:700;color:#dce2ec;">NeoFoot</div>
</td></tr>
<tr><td bgcolor="#172136" style="background-color:#172136;border:1px solid #26324a;border-top:3px solid #3b82f6;border-radius:10px;padding:32px 24px;" align="center">
<h1 style="margin:0 0 8px;font-size:20px;line-height:28px;font-weight:700;color:#dce2ec;">${title}</h1>
<p style="margin:0 0 24px;font-size:15px;line-height:22px;color:#8e9ab3;">${body}</p>
<table role="presentation" cellpadding="0" cellspacing="0" border="0"><tr>
<td bgcolor="#0f1625" align="center" style="background-color:#0f1625;border:1px solid #3a4763;border-radius:8px;padding:16px 16px 16px 24px;font-family:Consolas,Menlo,'Courier New',monospace;font-size:36px;line-height:44px;font-weight:700;letter-spacing:8px;color:#4cc38a;white-space:nowrap;">${code}</td>
</tr></table>
<p style="margin:24px 0 0;font-size:14px;line-height:20px;color:#dce2ec;">O código vale por <strong>10 minutos</strong> e só pode ser usado uma vez.</p>
</td></tr>
<tr><td align="center" style="padding:20px 12px 0;font-size:13px;line-height:20px;color:#8e9ab3;">
Não pediu este código? Pode ignorar este e-mail.<br>Não passe o código para ninguém.
<div style="padding-top:14px;"><a href="https://neofoot.app" style="color:#60a5fa;text-decoration:none;">neofoot.app</a></div>
</td></tr>
</table>
</td></tr>
</table>
</body>
</html>`;
  return { subject, text, html };
}

function answer(value: unknown, status = 200): Response {
  return new Response(JSON.stringify(value), { status, headers: { "content-type": "application/json", "access-control-allow-origin": "*" } });
}
const refuse = (error: string, status: number) => answer({ error }, status);

type Accounts = Record<string, EmailAccount>;

export class EmailAuth {
  private storage: DurableObjectStorage;
  private env: EmailEnv;

  constructor(storage: DurableObjectStorage, env: EmailEnv) {
    this.storage = storage;
    this.env = env;
  }

  // Every read, change and write of a record below happens with no other wait in between: hashing
  // or fetching there would let another request in, and its change would be lost.

  private async accounts(): Promise<Accounts> {
    return (await this.storage.get<Accounts>("accounts")) ?? {};
  }

  private find(accounts: Accounts, id: string): EmailAccount | undefined {
    return Object.values(accounts).find((a) => a.provider === "email" && readAddress(a.email)?.id === id);
  }

  private async open(account: EmailAccount, dropOthers = false): Promise<Response> {
    const token = randomHex(24);
    const sessions = (await this.storage.get<Record<string, string>>("sessions")) ?? {};
    if (dropOthers) for (const [t, id] of Object.entries(sessions)) if (id === account.id) delete sessions[t];
    sessions[token] = account.id;
    await this.storage.put("sessions", sessions);
    return answer({ pending: false, account_id: account.id, handle: account.handle, avatar_url: "", provider: "email", token });
  }

  /** Counts a message about to go out, or says why it cannot. */
  private async allowSend(to: string, ip: string): Promise<string | null> {
    const now = Date.now();
    const sent = ((await this.storage.get<SentMail[]>("email_sent")) ?? []).filter((s) => now - s.at < DAY_MS);
    const mine = sent.filter((s) => s.to === to);
    if (mine.some((s) => now - s.at < SEND_GAP_MS)) return "wait";
    if (mine.length >= SENDS_PER_ADDRESS || sent.length >= SENDS_PER_DAY || sent.filter((s) => s.ip === ip).length >= SENDS_PER_IP) return "limit";
    sent.push({ to, ip, at: now });
    await this.storage.put("email_sent", sent);
    return null;
  }

  /** Keeps a new code under `key` and mails it; the error word when that fails. */
  private async sendCode(kind: "signup" | "reset", to: string, key: string, more: Partial<PendingCode>): Promise<string | null> {
    const code = randomCode();
    const salt = randomHex(16);
    const pending: PendingCode = { salt, code_hash: await sha256(`${salt}:${code}`), tries: 0, until: Date.now() + CODE_MS, ...more };
    await this.storage.put(key, pending);
    try {
      const reply = await fetch(`${this.env.RESEND_API_URL || "https://api.resend.com"}/emails`, {
        method: "POST",
        headers: { authorization: `Bearer ${this.env.RESEND_API_KEY}`, "content-type": "application/json", "user-agent": "neofoot-relay/1.0" },
        body: JSON.stringify({ from: "NeoFoot <login@neofoot.app>", to: [to], ...mail(kind, code) }),
        signal: AbortSignal.timeout(10_000),
      });
      if (reply.ok) return null;
      console.error("resend refused the message", reply.status, (await reply.text()).slice(0, 300));
    } catch (e) {
      console.error("resend did not answer", String(e));
    }
    return "send";
  }

  /** The code's record when the code is right, which also spends it. */
  private async spendCode(key: string, code: string): Promise<PendingCode | null> {
    const seen = await this.storage.get<PendingCode>(key);
    if (!seen) return null;
    const hash = await sha256(`${seen.salt}:${code}`);
    // read again: another try may have come in during the hash
    const pending = await this.storage.get<PendingCode>(key);
    if (!pending || pending.salt !== seen.salt) return null;
    if (Date.now() > pending.until || pending.tries >= CODE_TRIES) {
      await this.storage.delete(key);
      return null;
    }
    if (!same(hash, pending.code_hash)) {
      pending.tries += 1;
      await this.storage.put(key, pending);
      return null;
    }
    await this.storage.delete(key);
    return pending;
  }

  /** Counts a login try, or says there were too many. A right password takes its count back. */
  private async countTry(email: string, ip: string, at: number): Promise<boolean> {
    const fails = ((await this.storage.get<LoginFail[]>("login_fails")) ?? []).filter((f) => at - f.at < FAIL_MS);
    const byIp = fails.filter((f) => f.ip === ip);
    const byAddress = fails.filter((f) => f.email === email);
    if (byIp.length >= FAILS_PER_IP || byAddress.length >= FAILS_PER_ADDRESS || byIp.filter((f) => f.email === email).length >= FAILS_PER_PAIR) return false;
    fails.push({ email, ip, at });
    await this.storage.put("login_fails", fails.slice(-FAILS_KEPT));
    return true;
  }

  private async forgetTries(email: string, ip: string): Promise<void> {
    const fails = (await this.storage.get<LoginFail[]>("login_fails")) ?? [];
    await this.storage.put("login_fails", fails.filter((f) => f.email !== email || f.ip !== ip));
  }

  async handle(action: string, body: Record<string, unknown>, rawIp: string): Promise<Response> {
    if (!this.env.RESEND_API_KEY) return refuse("off", 503);
    const address = readAddress(body.email);
    if (!address) return refuse("email", 400);
    const ip = (await sha256(`ip:${network(rawIp)}`)).slice(0, 16);
    const password = typeof body.password === "string" ? body.password : "";
    const goodPassword = password.length >= 8 && password.length <= 128;
    const code = String(body.code ?? "").replace(/\D/g, "").slice(0, 6);
    const signupKey = `email_signup:${address.id}`;
    const resetKey = `email_reset:${address.id}`;

    if (action === "register") {
      if (!goodPassword) return refuse("password", 400);
      if (this.find(await this.accounts(), address.id)?.verified) return refuse("taken", 409);
      const password_hash = await hashPassword(password);
      const held = await this.allowSend(address.id, ip);
      if (held) return refuse(held, 429);
      const handle = String(body.handle ?? "").replace(/[\u0000-\u001f]/g, "").trim().slice(0, 24) || "Técnico";
      const failed = await this.sendCode("signup", address.to, signupKey, { email: address.to, password_hash, handle });
      return failed ? refuse(failed, 502) : answer({ sent: true });
    }

    if (action === "verify") {
      const pending = await this.spendCode(signupKey, code);
      if (!pending?.password_hash || !pending.email) return refuse("code", 400);
      const accounts = await this.accounts();
      const old = this.find(accounts, address.id);
      if (old?.verified) return refuse("taken", 409);
      const account: EmailAccount = {
        id: old?.id ?? `email:${randomHex(8)}`,
        email: pending.email,
        password_hash: pending.password_hash,
        handle: pending.handle || "Técnico",
        provider: "email",
        created_at: old?.created_at ?? Math.floor(Date.now() / 1000),
        verified: true,
      };
      accounts[account.id] = account;
      await this.storage.put("accounts", accounts);
      return this.open(account, true);
    }

    if (action === "login") {
      if (!(await this.countTry(address.id, ip, Date.now()))) return refuse("limit", 429);
      const account = this.find(await this.accounts(), address.id);
      // an unknown address takes as long as a wrong password
      const right = await verifyPassword(password.slice(0, 128), account?.password_hash ?? `none:none:${ITERATIONS}`);
      if (!account || !right) return refuse("wrong", 401);
      await this.forgetTries(address.id, ip);
      return account.verified ? this.open(account) : refuse("unverified", 403);
    }

    if (action === "forgot") {
      const held = await this.allowSend(address.id, ip);
      if (held) return refuse(held, 429);
      // the same answer whether there is an account or not
      const account = this.find(await this.accounts(), address.id);
      const failed = account ? await this.sendCode("reset", account.email, resetKey, {}) : null;
      return failed ? refuse(failed, 502) : answer({ sent: true });
    }

    if (action === "reset") {
      if (!goodPassword) return refuse("password", 400);
      const password_hash = await hashPassword(password);
      if (!(await this.spendCode(resetKey, code))) return refuse("code", 400);
      const accounts = await this.accounts();
      const account = this.find(accounts, address.id);
      if (!account) return refuse("code", 400);
      account.password_hash = password_hash;
      account.verified = true;
      await this.storage.put("accounts", accounts);
      return this.open(account, true);
    }
    return refuse("not found", 404);
  }
}
