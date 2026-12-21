import assert from "node:assert/strict";
import { createServer } from "node:http";
import { createHmac, randomUUID } from "node:crypto";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { setTimeout as delay } from "node:timers/promises";
let paid = false,
  reference,
  server,
  bot;
const outbound = [];
const fixture = createServer(async (req, res) => {
  let raw = "";
  for await (const chunk of req) raw += chunk;
  const reply = (data) => res.end(JSON.stringify(data));
  if (req.url === "/token") {
    assert.equal(new URLSearchParams(raw).get("code_verifier"), "v".repeat(64));
    return reply({ access_token: "fixture" });
  }
  if (req.url === "/v1/userinfo")
    return reply({ email_verified: true, sub: "testuser" });
  if (req.url === "/link")
    return reply({
      status: "paid",
      reference_id: reference,
      amount_paid: paid ? 49900 : 1,
      currency: "INR",
    });
  if (req.url === "/checkout")
    return reply({ payment_status: "succeeded", payment_id: "p1" });
  const body = JSON.parse(raw);
  if (body.reference_id) {
    reference = body.reference_id;
    assert.equal(body.amount, 49900);
    return reply({ id: "link", short_url: "https://example.test/pay" });
  }
  if (body.product_cart)
    return reply({
      session_id: "checkout",
      checkout_url: "https://example.test/pay",
    });
  if (body.input)
    return reply({
      data: body.input
        .map((s, index) => ({
          index,
          embedding:
            s.includes("fruit") || s.includes("Apple") ? [1, 0] : [0, 1],
        }))
        .reverse(),
    });
  outbound.push({ url: req.url, body });
  reply({ ok: true });
});
await new Promise((resolve) => fixture.listen(0, "127.0.0.1", resolve));
const endpoint = "http://127.0.0.1:" + fixture.address().port;
const base = "http://127.0.0.1:8235";
const db = "provider-" + randomUUID() + ".sqlite";
async function launch() {
  server = spawn("./target/debug/replyforge", [], {
    stdio: "inherit",
    env: {
      ...process.env,
      DATABASE_PATH: db,
      BIND: "127.0.0.1:8235",
      PUBLIC_BASE_URL: base,
      GOOGLE_CLIENT_ID: "fixture",
      GOOGLE_CLIENT_SECRET: "fixture",
      FIXTURE_URL: endpoint,
      BILLING_ENABLED: "true",
      RAZORPAY_KEY_ID: "fixture",
      RAZORPAY_KEY_SECRET: "fixture",
      DODO_API_KEY: "fixture",
      DODO_PRODUCT_STARTER: "s",
      DODO_PRODUCT_PRO: "p",
      TELEGRAM_TOKEN: "fixture",
      TELEGRAM_SECRET: "secret",
      META_APP_SECRET: "secret",
      META_VERIFY_TOKEN: "fixture",
      WHATSAPP_PHONE_ID: "phone",
      WHATSAPP_TOKEN: "fixture",
      INSTAGRAM_ID: "ig",
      INSTAGRAM_TOKEN: "fixture",
      MESSENGER_ID: "page",
      MESSENGER_TOKEN: "fixture",
      CHANNEL_BOT: bot || "",
      NOTIFY_URL: endpoint + "/alert",
      EMBED_URL: endpoint + "/embed",
      EMBED_MODEL: "fixture",
    },
  });
  for (let i = 0; i < 60; i++) {
    try {
      if ((await fetch(base + "/api/health")).ok) return;
    } catch {}
    await delay(100);
  }
  throw Error("Startup failed");
}
async function stop() {
  if (server?.exitCode === null && server.signalCode === null) {
    const done = once(server, "exit");
    server.kill();
    await done;
  }
}
async function post(path, data, token, expected = 200, headers = {}) {
  const r = await fetch(base + path, {
    method: "POST",
    body: JSON.stringify(data),
    headers: {
      "Content-Type": "application/json",
      authorization: "Bearer " + token,
      ...headers,
    },
  });
  const result = await r.text();
  assert.equal(r.status, expected, path + " " + result);
  return expected === 200 && result ? JSON.parse(result) : null;
}
try {
  await launch();
  const { token: user } = await post("/api/google", {
    code: "code",
    verifier: "v".repeat(64),
  });
  const { token: other } = await post("/api/auth/signup", {
    email: "other@example.test",
    password: "fixture-password",
  });
  bot = (await post("/api/admin/create", { name: "Support" }, user)).id;
  await post(
    "/api/admin/train",
    {
      bot,
      title: "Guide",
      text: "Shipping takes 5 days.\nApple pies are available.",
    },
    user,
  );
  const pub = "/api/public/" + bot + "/";
  const a = await post(pub + "chat", { message: "fruit?" });
  assert.equal(a.semantic, true);
  assert.equal(a.answer, "Apple pies are available.");
  const pay = "/api/billing/";
  const { ref } = await post(
    pay + "checkout",
    { plan: "starter", provider: "razorpay", amount: 1 },
    user,
  );
  await post(pay + "verify", { ref }, other, 404);
  await post(pay + "verify", { ref }, user, 409);
  paid = true;
  await post(pay + "verify", { ref }, user);
  await post(pay + "verify", { ref }, user, 404);
  assert.equal((await post(pay + "status", {}, user)).tier, "starter");
  const second = await post(
    pay + "checkout",
    { plan: "pro", provider: "dodo" },
    user,
  );
  await post(pay + "verify", { ref: second.ref }, user);
  assert.equal((await post(pay + "status", {}, user)).tier, "pro");
  await stop();
  await launch();
  await post(pub + "lead", { email: "lead@example.test", note: "Callback" });
  const t = {
    update_id: 1,
    message: { chat: { id: 1, type: "private" }, text: "Shipping?" },
  };
  await post("/webhooks/telegram", t, user, 401);
  for (let i = 0; i < 2; i++)
    await post("/webhooks/telegram", t, null, 200, {
      "x-telegram-bot-api-secret-token": "secret",
    });
  const m = {
    entry: [
      {
        changes: [
          {
            value: {
              metadata: { phone_number_id: "phone" },
              messages: [
                { from: "buyer", id: "1", text: { body: "Shipping?" } },
              ],
            },
          },
        ],
      },
    ],
  };
  await post("/webhooks/meta", m, user, 401);
  const signed = (d) =>
    post("/webhooks/meta", d, null, 200, {
      "x-hub-signature-256":
        "sha256=" +
        createHmac("sha256", "secret").update(JSON.stringify(d)).digest("hex"),
    });
  await signed(m);
  for (const [object, id] of [
    ["instagram", "ig"],
    ["page", "page"],
  ])
    await signed({
      object,
      entry: [
        {
          id,
          messaging: [
            {
              sender: { id: "buyer" },
              message: { mid: id, text: "Shipping?" },
            },
          ],
        },
      ],
    });
  assert.equal(outbound.filter((x) => x.url === "/alert").length, 1);
  assert.equal(outbound.length, 5);
  for (const x of outbound.filter((x) => x.url !== "/alert"))
    assert.ok(JSON.stringify(x.body).includes("Shipping takes 5 days."));
  console.log(
    "OAuth, billing, vector, notification, signed webhooks and duplicate checks passed",
  );
} finally {
  await stop();
  fixture.close();
}
