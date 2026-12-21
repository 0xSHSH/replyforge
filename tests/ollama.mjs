// Optional real inference check using locally installed models and disposable SQLite.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";
const url = "http://127.0.0.1:11434/v1/";
const server = spawn("./target/debug/replyforge", [], {
  stdio: "inherit",
  env: {
    ...process.env,
    BIND: "127.0.0.1:8234",
    DATABASE_PATH: "inference.sqlite",
    LLM_URL: url + "chat/completions",
    LLM_MODEL: "qwen2.5:0.5b",
    EMBED_URL: url + "embeddings",
    EMBED_MODEL: "all-minilm",
    EMBED_THRESHOLD: "0.2",
  },
});
let key;
async function post(path, body) {
  const r = await fetch("http://127.0.0.1:8234/api/" + path, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      authorization: "Bearer " + key,
    },
    body: JSON.stringify(body),
  });
  assert.equal(r.status, 200);
  return r.json();
}
try {
  await delay(1500);
  key = (
    await post("auth/signup", {
      email: Date.now() + "@example.test",
      password: "test-password",
    })
  ).token;
  const { id: bot } = await post("admin/create", { name: "Demo" });
  await post("admin/train", {
    bot,
    title: "Help",
    text: "The automobile is red.\nShipping takes five days.",
  });
  const result = await post("public/" + bot + "/chat", {
    message: "What color is the car?",
  });
  console.log(result);
  assert.ok(result.semantic && result.generated && result.source === "Help");
  assert.match(result.answer, /\bred\b/i);
} finally {
  server.kill();
}
