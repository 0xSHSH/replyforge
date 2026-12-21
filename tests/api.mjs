import assert from "node:assert/strict";
const base = "http://127.0.0.1:8000/api/";
async function post(path, data, token, expected = 200) {
  const r = await fetch(base + path, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      authorization: "Bearer " + token,
    },
    body: JSON.stringify(data),
  });
  const text = await r.text();
  assert.equal(r.status, expected, path + " " + text.slice(0, 100));
  if (expected === 200) return JSON.parse(text);
}
const account = { email: "owner@example.test", password: "example-password" };
const { token } = await post("auth/signup", account);
const { token: other } = await post("auth/signup", {
  ...account,
  email: "another@example.test",
});
const { id: bot } = await post("admin/create", { name: "Sample" }, token);
await post("admin/overview", { bot }, other, 404);
await post("admin/overview", { bot }, "bad", 401);
await post(
  "admin/train",
  { bot, title: "Returns", text: "Returns are accepted for 30 days." },
  token,
);
const pub = "public/" + bot + "/";
assert.equal(
  (await post(pub + "chat", { message: "Refunds?" })).source,
  "Returns",
);
assert.equal((await post(pub + "chat", { message: "Prices?" })).match, 0);
await post(pub + "booking", { email: "buyer@example.test", note: "Friday" });
await post(pub + "lead", { email: "buyer@example.test", note: "Call back" });
assert.equal((await post("admin/overview", { bot }, token)).events.length, 4);
await post("admin/import", { bot, url: "http://localhost/" }, token, 403);
await post("admin/logout", {}, token);
await post("admin/list", {}, token, 401);
await post("auth/login", account);
console.log("API checks passed");
const { token: session } = await post("auth/login", account);
const { docs } = await post("admin/overview", { bot }, session);
const edit = {
  bot,
  id: docs[0].id,
  title: "Policy",
  text: "Returns require a receipt.",
};
await post("admin/edit", edit, other, 404);
await post("admin/edit", edit, session);
assert.equal(
  (await post(pub + "chat", { message: "Refunds?" })).answer,
  edit.text,
);
assert.equal((await post(pub + "config", {})).persona, undefined);
await post("admin/delete", { bot }, session);
await post(pub + "config", {}, undefined, 404);
console.log("Source editing and deletion checks passed");
