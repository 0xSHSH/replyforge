const $ = (s) => document.querySelector(s);
const esc = (x) =>
  String(x ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
const btn = (label, action, cls = "") =>
  `<button type="button" class="${cls}" data-do="${esc(action)}">${esc(label)}</button>`;
const input = (label, key, val = "", type = "text") =>
  `<label>${label}<input required name="${key}" type="${type}" value="${esc(val)}"></label>`;
const area = (label, key, val = "") =>
  `<label>${label}<textarea required name="${key}">${esc(val)}</textarea></label>`;
const tabs = [
  "Overview",
  "Knowledge",
  "Playground",
  "Inbox",
  "Contacts",
  "Appearance",
  "Install",
  "Plans",
];
const icons = [
  "M3 3H10V10H3ZM14 3H21V10H14ZM3 14H10V21H3ZM14 14H21V21H14Z",
  "M3 4H10L12 6L14 4H21V19H14L12 21L10 19H3ZM12 6V21",
  "M4 4L21 12L4 20Z",
  "M3 4H21V17H9L4 21V17H3Z",
  "M6 8A6 6 0 1 1 18 8A6 6 0 1 1 6 8M2 22Q12 7 22 22",
  "M3 6H21M3 12H21M3 18H21M9 3V9M15 9V15M7 15V21",
  "M8 6L2 12L8 18M16 6L22 12L16 18M14 3L10 21",
  "M2 5H22V19H2ZM2 10H22M6 15H10",
];
let token = sessionStorage.token,
  bot,
  tab = 0,
  signup = false,
  state,
  timer,
  version = 0;
function tell(text) {
  clearTimeout(timer);
  $("#toast").textContent = text;
  timer = setTimeout(() => ($("#toast").textContent = ""), 4000);
}
function logout() {
  sessionStorage.clear();
  location.reload();
}
async function api(path, body = {}) {
  const res = await fetch("/api/" + path, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      ...(token ? { Authorization: "Bearer " + token } : {}),
    },
    body: JSON.stringify(body),
  });
  if (res.status === 401 && path.startsWith("admin/")) logout();
  if (!res.ok) throw Error(await res.text());
  return res.json();
}
const admin = (path, body = {}) => api("admin/" + path, { bot, ...body });
let needsSetup = false;
function showSetup() {
  const active = signup && needsSetup;
  $("#setup").hidden = !active;
  $("#setup input").disabled = !active;
  $("#setup input").required = active;
  if (!active) $("#setup input").value = "";
}
$("#switch").onclick = () => {
  signup = !signup;
  showSetup();
  $("#signin h1").textContent = signup ? "Create account" : "Welcome back";
  $("#signin p").textContent = signup
    ? "Set up your support workspace."
    : "Sign in to your support workspace.";
  $("#signin button").textContent = signup ? "Create account" : "Sign in";
  $("#switch").textContent = signup
    ? "Already registered? Sign in"
    : "Create an account";
};
$("#signin").onsubmit = async (e) => {
  e.preventDefault();
  $("#signin button").disabled = true;
  try {
    const result = await api(
      "auth/" + (signup ? "signup" : "login"),
      Object.fromEntries(new FormData(e.target)),
    );
    token = sessionStorage.token = result.token;
    e.target.reset();
    await start();
  } catch (err) {
    tell(err.message);
  } finally {
    $("#signin button").disabled = false;
  }
};
async function start() {
  const bots = await admin("list");
  $("#auth").hidden = true;
  $("#studio").hidden = false;
  $("#bots").innerHTML = bots
    .map((b) => `<option value="${b.id}">${esc(b.name)}</option>`)
    .join("");
  bot = bots.find((b) => b.id === bot)?.id || bots[0]?.id;
  if (bot) $("#bots").value = bot;
  await show(bot ? tab : 0);
}
$("#bots").onchange = (e) => {
  bot = e.target.value;
  show(0).catch((err) => tell(err.message));
};
function modal(title, html, save, label = "Save") {
  $("#modal").innerHTML =
    `<h2>${esc(title)}</h2>${html}<p class="error"></p><footer>${btn("Cancel", "close")}<button class="primary">${label}</button></footer>`;
  $("#modal").onsubmit = async (e) => {
    e.preventDefault();
    const button = $("#modal .primary");
    button.disabled = true;
    try {
      await save(Object.fromEntries(new FormData(e.target)));
      $("dialog").close();
    } catch (err) {
      $("#modal .error").textContent = err.message;
    } finally {
      button.disabled = false;
    }
  };
  $("dialog").showModal();
}
function newBot() {
  modal(
    "Create an assistant",
    input("Assistant name", "name") +
      `<label>Starter knowledge<select name="kit"><option value="">Blank workspace</option><option>Store</option><option>Studio</option><option>Clinic</option></select></label><p>Starter content is fictional. Edit it before publishing.</p>`,
    async (data) => {
      const examples = {
        Store:
          "Shipping takes 3–5 business days.\nReturns are accepted within 30 days with a receipt.\nOur store hours are 9 am to 6 pm Monday to Friday.",
        Studio:
          "We are open Tuesday to Saturday, 10 am to 7 pm.\nBook an appointment by leaving your email and preferred date.",
        Clinic:
          "Reception hours are Monday to Friday, 8 am to 4 pm.\nTo book an appointment, request a callback. Please do not send medical details.",
      };
      bot = (await admin("create", data)).id;
      if (data.kit)
        await admin("train", {
          title: data.kit + " guide",
          text: examples[data.kit],
        });
      tab = 0;
      await start();
    },
    "Create assistant",
  );
}
function train(question = "") {
  modal(
    "Add knowledge",
    input("Source title", "title", question.slice(0, 90)) +
      `<label>Source type<select id="kind"><option>Text</option><option>File</option><option>Website</option></select></label><div id="source"></div>`,
    async (data) => {
      await admin(data.url ? "import" : "train", data);
      await show(1);
    },
    "Add source",
  );
  const change = () => {
    const kind = $("#kind").value;
    $("#source").innerHTML =
      kind === "Website"
        ? input("HTTPS page on an allowed domain", "url", "", "url") +
          '<label><input type="checkbox" name="crawl" style="width:auto"> Follow same-site links (up to 10 pages)</label>'
        : (kind === "File"
            ? '<input type="file" accept=".md,.txt,.csv" id="file">'
            : "") +
          area("Content · one complete answer per line", "text", question);
    if ($("#file"))
      $("#file").onchange = async (e) => {
        const f = e.target.files[0];
        if (!f) return;
        if (f.size > 100000) {
          $("#modal .error").textContent = "Use a text file under 100 KB.";
          return;
        }
        $("#source textarea").value = await f.text();
      };
  };
  $("#kind").onchange = change;
  change();
}
function item(e) {
  const d = e.info;
  return `<div class="item"><div class="row"><small>${new Date(e.time * 1000).toLocaleString()}</small><span class="tag ${d.match === 0 ? "gap" : ""}">${e.kind === "chat" ? (d.match ? d.match + (d.semantic ? "% similarity" : "% overlap") : d.resolved ? "Source added" : "Needs answer") : e.kind === "booking" ? "Booking request" : "Lead"}</span></div>
 <h3>${esc(d.question || d.email)}</h3><p>${esc(d.answer || d.note)}</p>
 ${d.source ? "<small>" + esc(d.source) + "</small>" : d.resolved ? "" : d.match === 0 ? btn("Add answer", "answer:" + e.id) : btn("Remove", "dismiss:" + e.id)}</div>`;
}
function render() {
  const { config: c, events, docs } = state;
  const chats = events.filter((e) => e.kind === "chat"),
    contacts = events.filter((e) => e.kind !== "chat"),
    missing = chats.filter((e) => !e.info.match),
    gaps = missing.filter((e) => !e.info.resolved);
  const metrics = [
    ["Questions", chats.length],
    [
      "Matched",
      chats.length
        ? Math.round(100 * (1 - missing.length / chats.length)) + "%"
        : "—",
    ],
    ["Needs answers", gaps.length],
    ["Contacts", contacts.length],
  ];
  const snippet = `<script src="${location.origin}/widget.js" data-bot="${bot}" defer></script>`;
  const empty =
    "<p>Nothing here yet. Try a conversation in the playground.</p>";
  const list = (rows) => rows.map(item).join("") || empty;
  const views = [
    `<article class="banner"><div class="orbit"><i>✳</i></div><h2>${esc(c.name)}</h2><p>${docs.length} knowledge source${docs.length === 1 ? "" : "s"} · ${gaps.length} unanswered question${gaps.length === 1 ? "" : "s"}</p>${btn("Test assistant →", "tab:2")}</article>
 <div class="grid stats">${metrics.map(([key, n]) => `<article><small>${key}</small><strong>${n}</strong></article>`).join("")}</div>
 <div class="grid"><article><div class="row"><h2>Latest questions</h2>${btn("View inbox", "tab:3")}</div>${list(chats.slice(0, 3))}</article>
 <article><h2>Knowledge gaps</h2><p>Turn unanswered questions into new sources.</p>${gaps.length ? list(gaps.slice(0, 3)) : '<span class="tag">No gaps logged</span>'}</article></div><small>Metrics cover the latest 500 events, including playground tests.</small>`,
    `<article><h2>Sources · ${docs.length}/50</h2><p>Use a separate line for each answer. Only add content customers can see.</p>
 <input id="filter" placeholder="Search sources" aria-label="Search sources">${docs.map((d) => `<details class="item"><summary>${esc(d.title)}</summary><p>${esc(d.text)}</p>${btn("Edit", "edit:" + d.id)} ${btn("Remove", "remove:" + d.id, "danger")}</details>`).join("") || "<p>Add text, a file or a website to get started.</p>"}</article>`,
    `<article style="--accent:${c.color}"><h2>${esc(c.name)}</h2><div id="messages"><div class="msg">${esc(c.welcome)}</div></div><div class="chips">${c.prompts
      .split("|")
      .map((t, i) => btn(t, "ask:" + i))
      .join(
        "",
      )}</div><form id="chat" class="row"><input required aria-label="Message" name="message" placeholder="Ask a question…"><button class="primary">Send</button></form></article><small>Overlap measures matched query terms. It does not guarantee accuracy. Playground messages appear in the inbox.</small>`,
    `<article><div class="row"><h2>Conversations</h2>${btn("Needs answers", "gaps")}</div><input id="filter" placeholder="Search conversations" aria-label="Search conversations"><div id="results">${list(chats)}</div></article>`,
    `<article><div class="row"><h2>Leads &amp; booking requests</h2>${btn("Export CSV", "export")}</div><p>Confirm bookings directly with each customer.</p>${list(contacts)}</article>`,
    `<article><h2>Assistant settings</h2><form id="settings">${input("Name", "name", c.name)}${input("Welcome message", "welcome", c.welcome)}${input("Accent color", "color", c.color, "color")}${input("Quick questions · separate with |", "prompts", c.prompts)}${area("AI instructions · requires a model", "persona", c.persona)}<button class="primary">Save changes</button></form></article><article>${btn("Delete assistant", "delete", "danger")}</article>`,
    `<article><h2>Embed on your site</h2><p>Paste before the closing body tag. Use an accessible HTTPS server for external visitors.</p><pre>${esc(snippet)}</pre>${btn("Copy snippet", "copy", "primary")} ${btn("Preview widget", "preview")}</article>`,
  ];
  $("section").innerHTML =
    views[tab] ?? "<article id='plans'>Loading plans…</article>";
  if (tab === 7) plans().catch((e) => tell(e.message));
  if ($("#filter"))
    $("#filter").oninput = (e) =>
      document
        .querySelectorAll(".item")
        .forEach(
          (el) =>
            (el.hidden = !el.textContent
              .toLowerCase()
              .includes(e.target.value.toLowerCase())),
        );
  if ($("#settings"))
    $("#settings").onsubmit = async (e) => {
      e.preventDefault();
      try {
        await admin("settings", Object.fromEntries(new FormData(e.target)));
        await start();
        tell("Changes saved");
      } catch (err) {
        tell(err.message);
      }
    };
  if ($("#chat"))
    $("#chat").onsubmit = (e) => {
      e.preventDefault();
      send(e.target.message.value);
    };
}
async function show(i) {
  const v = ++version;
  tab = i;
  $("#preview-widget")?.remove();
  $("nav").innerHTML = bot
    ? tabs
        .map(
          (name, n) =>
            `<button class="${n === tab ? "active" : ""}" data-do="tab:${n}"><svg stroke="currentColor" stroke-width="1.7" fill="none" viewBox="0 0 24 24"><path d="${icons[n]}"/></svg>${name}</button>`,
        )
        .join("")
    : "";
  $("#title").textContent = tabs[tab];
  $("#crumb").textContent = bot
    ? $("#bots").selectedOptions[0].text
    : "Workspace";
  $("header button").hidden = !bot;
  if (!bot) {
    $("section").innerHTML =
      '<article class="banner"><h2>Build your first assistant</h2><p>Start from an example or bring your own knowledge base.</p>' +
      btn("Create assistant", "new") +
      "</article>";
    return;
  }
  $("section").textContent = "Loading…";
  const result = await admin("overview");
  if (v !== version) return;
  state = result;
  render();
}
async function send(q) {
  const form = $("#chat");
  if (!q.trim() || form.querySelector("button").disabled) return;
  const m = $("#messages");
  m.insertAdjacentHTML(
    "beforeend",
    '<div class="msg mine">' + esc(q) + "</div>",
  );
  form.reset();
  form.querySelector("button").disabled = true;
  try {
    const d = await api("public/" + bot + "/chat", { message: q });
    m.insertAdjacentHTML(
      "beforeend",
      `<div class="msg">${esc(d.answer)}<small>${esc(d.source || "No match")} · ${d.match}% ${d.semantic ? "similarity" : "overlap"}</small></div>`,
    );
  } catch (err) {
    tell(err.message);
  } finally {
    form.querySelector("button").disabled = false;
    m.scrollTop = m.scrollHeight;
  }
}
document.onclick = async (e) => {
  const target = e.target.closest("[data-do]");
  if (!target) return;
  const [a, x] = target.dataset.do.split(":");
  try {
    if (a === "tab") await show(+x);
    if (a === "new") newBot();
    if (a === "close") $("dialog").close();
    if (a === "pay") {
      const [provider, plan] = x.split("-");
      const { url } = await api("billing/checkout", { provider, plan });
      location.assign(url);
      return;
    }
    if (a === "verify") {
      await api("billing/verify", { ref: x });
      await plans();
      tell("Payment verified");
    }
    if (a === "train") train();
    if (a === "edit") {
      const d = state.docs.find((d) => d.id === x);
      modal(
        "Edit source",
        input("Source title", "title", d.title) +
          area("Content", "text", d.text),
        async (data) => {
          await admin("edit", { id: x, ...data });
          await show(1);
        },
      );
    }
    if (a === "answer") {
      const question = state.events.find((r) => r.id === x).info.question;
      modal(
        "Answer a knowledge gap",
        "<p>" +
          esc(question) +
          "</p>" +
          input("Public source title", "title") +
          area(
            "Complete answer including the topic · omit customer details",
            "text",
          ),
        async (data) => {
          await admin("resolve", { ...data, id: x });
          await show(0);
        },
        "Save answer",
      );
    }
    if (a === "ask") await send(state.config.prompts.split("|")[+x]);
    if (a === "gaps") {
      const on = target.textContent === "Needs answers";
      target.textContent = on ? "All questions" : "Needs answers";
      $("#results").innerHTML =
        state.events
          .filter(
            (r) =>
              r.kind === "chat" && (!on || (!r.info.match && !r.info.resolved)),
          )
          .map(item)
          .join("") || "<p>No questions.</p>";
      $("#filter").oninput({ target: $("#filter") });
    }
    if (a === "logout") {
      await admin("logout");
      logout();
    }
    if (
      ["remove", "delete", "dismiss"].includes(a) &&
      confirm("Permanently remove this item and its associated data?")
    ) {
      await admin(a, { id: x });
      await start();
    }
    if (a === "copy") {
      await navigator.clipboard.writeText($("pre").textContent);
      tell("Copied");
    }
    if (a === "preview") {
      if ($("#preview-widget")) return;
      const script = document.createElement("script");
      script.src = "/widget.js";
      script.dataset.bot = bot;
      document.body.appendChild(script);
    }
    if (a === "export") {
      const cell = (s) =>
        '"' +
        String(s)
          .replace(/^([\s]*[=+@-])/, "'$1")
          .replaceAll('"', '""') +
        '"';
      const csv = [
        "Type,Email,Request,UTC",
        ...state.events
          .filter((r) => r.kind !== "chat")
          .map((r) =>
            [
              r.kind,
              r.info.email,
              r.info.note,
              new Date(r.time * 1000).toISOString(),
            ]
              .map(cell)
              .join(","),
          ),
      ].join("\r\n");
      const link = document.createElement("a");
      link.download = "contacts.csv";
      link.href = URL.createObjectURL(new Blob([csv], { type: "text/csv" }));
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 5000);
    }
  } catch (err) {
    tell(err.message);
  }
};
if (token) start().catch((err) => tell(err.message));
async function plans() {
  const el = $("#plans");
  const status = await api("billing/status");
  if (!status.enabled) {
    el.innerHTML =
      "<h2>Self-hosted workspace</h2><p>Billing is disabled. Monthly plan limits are off.</p>";
    return;
  }
  el.innerHTML =
    "<h2>Current plan · " +
    esc(status.tier) +
    "</h2><p>One-time checkout for 30 days. Return here to verify your payment. Changing tiers immediately applies the selected tier to your remaining time.</p>" +
    [
      [
        "starter",
        "Starter",
        "2,000 messages per assistant each month · Web, Telegram and WhatsApp",
        "₹499",
      ],
      [
        "pro",
        "Pro",
        "10,000 messages per assistant each month · All channels",
        "₹1,199",
      ],
    ]
      .map(
        ([id, title, detail, price]) =>
          `<div class="item"><h3>${title}</h3><p>${detail}</p>${status.razorpay ? btn("Razorpay · " + price, "pay:razorpay-" + id, "primary") : ""} ${status.dodo ? btn("View Dodo checkout", "pay:dodo-" + id) : ""}</div>`,
      )
      .join("") +
    status.pending
      .map(
        (o) =>
          `<p>${esc(o.provider)} · ${esc(o.plan)} · ${esc(o.ref.slice(-6))} ${btn("Verify payment", "verify:" + o.ref)}</p>`,
      )
      .join("");
}
async function oauth() {
  const params = new URLSearchParams(location.search);
  const code = params.get("code");
  if (code && params.has("state")) {
    history.replaceState(null, "", "/");
    const { state, verifier } = sessionStorage;
    sessionStorage.removeItem("state");
    sessionStorage.removeItem("verifier");
    if (!state || params.get("state") !== state || !verifier)
      throw Error("Invalid sign-in state. Try again.");
    token = sessionStorage.token = (
      await api("google", { code, verifier })
    ).token;
    await start();
    return;
  }
  const config = await (await fetch("/api/providers")).json();
  needsSetup = config.setup;
  showSetup();
  if (!config.google || config.origin !== location.origin) return;
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Continue with Google";
  $("#signin").append(button);
  button.onclick = async () => {
    const state = (sessionStorage.state = crypto.randomUUID());
    const verifier = (sessionStorage.verifier =
      crypto.randomUUID() + crypto.randomUUID());
    const digest = await crypto.subtle.digest(
      "SHA-256",
      new TextEncoder().encode(verifier),
    );
    const challenge = btoa(String.fromCharCode(...new Uint8Array(digest)))
      .replaceAll("+", "-")
      .replaceAll("/", "_")
      .replaceAll("=", "");
    location.assign(
      "https://accounts.google.com/o/oauth2/v2/auth?" +
        new URLSearchParams({
          client_id: config.client,
          response_type: "code",
          scope: "openid email",
          redirect_uri: location.origin + "/",
          state,
          code_challenge: challenge,
          code_challenge_method: "S256",
        }),
    );
  };
}
if (!token) oauth().catch((e) => tell(e.message));
