import { chromium } from "playwright";
const browser = await chromium.launch({ channel: "chrome" });
const p = await browser.newPage({ viewport: { width: 1340, height: 860 } });
p.setDefaultTimeout(9000);
p.on("pageerror", (e) => console.error(e));
const click = (a) =>
  p
    .locator('[data-do="' + a + '"]')
    .first()
    .click();
try {
  await p.goto("http://127.0.0.1:8000");
  await p.click("#switch");
  await p.fill("[name=email]", "studio@example.test");
  await p.fill("[name=password]", "demo-password-123");
  await p.click("#signin button");
  await click("new");
  await p.fill("#modal [name=name]", "Juniper Supply");
  await p.selectOption("[name=kit]", "Store");
  await p.click("#modal .primary");
  await click("tab:2");
  for (const q of [
    "Do you deliver?",
    "Is gift wrapping available?",
    "What are your store hours?",
    "Can I get a refund?",
  ]) {
    await p.fill("#chat input", q);
    await p.click("#chat button");
    await p.waitForSelector("#chat button:enabled");
  }
  await p
    .getByText(/Returns are accepted/)
    .first()
    .waitFor();
  await click("tab:6");
  await click("preview");
  await p.click("#launch");
  await p.click("#preview-widget aside button:first-child");
  await p.waitForSelector("#talk button:enabled");
  await p.fill("#talk input", "Do you deliver?");
  await p.click("#talk button");
  await p.waitForSelector('#preview-widget p:has-text("Shipping takes")');
  await p.screenshot({ path: "widget.png" });
  await p.click("#preview-widget footer button:last-child");
  await p.fill("#contact [name=email]", "visitor@example.test");
  await p.fill("#contact [name=note]", "Friday at 10 AM UTC");
  await p.click("#contact .solid");
  await p.waitForSelector('#preview-widget p:has-text("pending confirmation")');
  await click("tab:0");
  await p.getByText("Latest questions").waitFor();
  await p.screenshot({ path: "studio.png" });
  await p.setViewportSize({ width: 390, height: 850 });
  await p.screenshot({ path: "mobile.png" });
  await p.locator('[data-do^="answer:"]').first().click();
  await p.fill("#modal [name=title]", "Gifts");
  await p.fill("#modal textarea", "Gift wrapping is available for free.");
  await p.click("#modal .primary");
  await p.getByText("No gaps logged").waitFor();
  await click("tab:2");
  await p.fill("#chat input", "Is gift wrapping available?");
  await p.click("#chat button");
  await p
    .getByText(/Gift wrapping is available for free/)
    .first()
    .waitFor();
  await click("tab:7");
  await p.getByText("Self-hosted workspace").waitFor();
  console.log("Browser checks passed");
} catch (e) {
  console.log((await p.locator("body").innerText()).slice(-800));
  throw e;
} finally {
  await browser.close();
}
