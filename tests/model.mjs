import { createServer } from "node:http";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";
let calls = 0;
const provider = createServer(async (req, res) => {
  let data = "";
  for await (const part of req) data += part;
  const body = JSON.parse(data);
  assert.equal(body.model, "fixture");
  assert.equal(
    JSON.parse(body.messages[1].content).excerpt,
    "Shipping takes five days.",
  );
  if (++calls > 1) res.writeHead(503);
  res.end(
    JSON.stringify({
      choices: [{ message: { content: "Expect delivery in five days." } }],
    }),
  );
});
await new Promise((done) => provider.listen(0, "127.0.0.1", done));
const service = spawn("./target/debug/replyforge", [], {
  env: {
    ...process.env,
    BIND: "127.0.0.1:8123",
    DATABASE_PATH: "model-test.sqlite",
    LLM_MODEL: "fixture",
    LLM_URL: "http://127.0.0.1:" + provider.address().port,
  },
  stdio: "inherit",
});
const base = "http://127.0.0.1:8123/api/";
let token;
async function post(path, data) {
  const r = await fetch(base + path, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      authorization: "Bearer " + token,
    },
    body: JSON.stringify(data),
  });
  assert.equal(r.status, 200);
  return r.json();
}
try {
  for (let i = 0; i < 50; i++) {
    try {
      if ((await fetch(base + "health")).ok) break;
    } catch {}
    await delay(100);
  }
  token = (
    await post("auth/signup", {
      email: Date.now() + "@example.test",
      password: "example-password",
    })
  ).token;
  const { id: bot } = await post("admin/create", { name: "Fixture" });
  await post("admin/train", {
    bot,
    title: "Help",
    text: "Shipping takes five days.",
  });
  const ask = (message) => post("public/" + bot + "/chat", { message });
  assert.equal((await ask("Warranty?")).match, 0);
  assert.equal(calls, 0);
  assert.equal(
    (await ask("Shipping?")).answer,
    "Expect delivery in five days.",
  );
  assert.equal((await ask("Shipping?")).answer, "Shipping takes five days.");
  assert.equal(calls, 2);
  console.log("Model contract and fallback passed");
} finally {
  service.kill();
  provider.close();
}
