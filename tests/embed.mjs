import { createServer } from "node:http";
import { chromium } from "playwright";
import assert from "node:assert/strict";

const base = "http://127.0.0.1:8000";
const post = async (path, data, token) => {
  const response = await fetch(base + "/api/" + path, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      authorization: "Bearer " + token,
    },
    body: JSON.stringify(data),
  });
  assert.equal(response.status, 200);
  return response.json();
};
const { token } = await post("auth/signup", {
  email: "external@example.test",
  password: "example-password",
});
const { id } = await post("admin/create", { name: "Visitor support" }, token);
await post(
  "admin/train",
  { bot: id, title: "Guide", text: "Delivery takes 5 days." },
  token,
);
const site = createServer((req, res) => {
  res.setHeader("content-type", "text/html");
  res.end(
    `<meta name="viewport" content="width=device-width"><script defer src="${base}/widget.js" data-bot="${id}"></script>`,
  );
});
const browser = await chromium.launch({ channel: "chrome" });
try {
  await new Promise((resolve) => site.listen(0, "127.0.0.1", resolve));
  const page = await browser.newPage({ viewport: { width: 360, height: 640 } });
  page.setDefaultTimeout(7000);
  await page.goto("http://127.0.0.1:" + site.address().port);
  await page.click("#launch");
  await page.fill("#talk input", "Do you ship?");
  await page.click("#talk button");
  await page.getByText("Delivery takes 5 days.", { exact: false }).waitFor();
  await page.click("#preview-widget footer button:first-child");
  await page.fill("#contact [name=email]", "contact@example.test");
  await page.fill("#contact [name=note]", "Please call back.");
  await page.click("#contact .solid");
  await page
    .getByText("Your message has been saved.", { exact: false })
    .waitFor();
  const { events } = await post("admin/overview", { bot: id }, token);
  assert.equal(events[0].info.email, "contact@example.test");
  console.log("External widget checks passed");
} finally {
  await browser.close();
  site.close();
}
