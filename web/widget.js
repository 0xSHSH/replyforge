(() => {
  const script = document.currentScript;
  const base =
    new URL(script.src).origin +
    "/api/public/" +
    encodeURIComponent(script.dataset.bot) +
    "/";
  const host = document.createElement("div");
  host.id = "preview-widget";
  document.body.append(host);
  const root = host.attachShadow({ mode: "open" });
  root.innerHTML = `<style>
 :host{all:initial;position:fixed;right:16px;bottom:16px;z-index:2147483646;font:14px/1.5 system-ui;color:#202039;--brand:#5452d6}
 *{box-sizing:border-box} [hidden]{display:none!important}
 section{display:flex;flex-direction:column;width:min(364px,100vw - 32px);height:min(535px,100dvh - 32px);background:white;box-shadow:0 16px 70px #16164238;border-radius:21px;overflow:hidden}
 header,footer,form{display:flex;align-items:center;gap:8px;padding:12px}
 header{background:var(--brand);color:white;font-size:16px;padding-left:20px;justify-content:space-between}
 header button{font-size:22px} button,input{font:inherit;border-radius:12px;padding:9px 12px;border:1px solid #dedeea;background:white;color:inherit;min-width:0}
 button{cursor:pointer;font-weight:600}button:hover{filter:brightness(.94)}button:disabled{opacity:.6}
 .solid,header button,.mine{background:var(--brand);color:white;border:none}
 #launch{box-shadow:0 7px 30px #10104040;padding:15px 22px;border-radius:30px}
 main{flex:1;overflow:auto;padding:16px}
 p{white-space:pre-wrap;overflow-wrap:anywhere;padding:12px 14px;background:#f3f4fa;border-radius:15px;margin:0 auto 12px 0;width:fit-content;max-width:92%}
 .mine{margin-left:auto;margin-right:0}small{display:block;opacity:.74;margin-top:5px}
 aside button{margin:0 6px 6px 0;color:var(--brand)}footer{padding-bottom:0}footer button{flex:1;font-size:12px}
 input{flex:1;width:100%}#contact{flex-direction:column}strong{overflow-wrap:anywhere}
 </style>
 <button class="solid" id="launch">✦ &nbsp; Chat with us</button>
 <section hidden aria-label="Support chat"><header><strong>Support</strong><button aria-label="Close">×</button></header>
 <main role="log"><div></div><aside></aside></main>
 <footer><button>Contact us</button><button>Request a booking</button></footer>
 <form id="talk"><input required maxlength="2000" name="message" aria-label="Question" placeholder="Ask a question…"><button class="solid">Send</button></form>
 <form hidden id="contact"><input type="email" required name="email" aria-label="Email" placeholder="Your email"><input required maxlength="500" name="note" aria-label="Note"><div><button type="button">Cancel</button> <button class="solid">Submit request</button></div></form></section>`;
  const $ = (s) => root.querySelector(s);
  async function post(path, data = {}) {
    const r = await fetch(base + path, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(data),
      credentials: "omit",
    });
    if (!r.ok) throw Error("Request failed");
    return r.json();
  }
  function bubble(text, mine = false, source) {
    const p = document.createElement("p");
    p.textContent = text;
    if (mine) p.className = "mine";
    if (source) {
      const s = document.createElement("small");
      s.textContent = "Source · " + source;
      p.append(s);
    }
    $("main div").append(p);
    $("main").scrollTop = $("main").scrollHeight;
    return p;
  }
  function toggle(open) {
    $("section").hidden = !open;
    $("#launch").hidden = open;
  }
  let ready = false,
    kind;
  $("#launch").onclick = async () => {
    toggle(true);
    if (ready) return;
    $("main div").replaceChildren();
    $("#talk button").disabled = true;
    try {
      const c = await post("config");
      $("strong").textContent = c.name;
      host.style.setProperty("--brand", c.color);
      bubble(c.welcome);
      for (const t of c.prompts.split("|").filter(Boolean)) {
        const b = document.createElement("button");
        b.textContent = t;
        b.onclick = () => ask(t);
        $("aside").append(b);
      }
      ready = true;
      $("#talk button").disabled = false;
    } catch {
      bubble("Support is offline. Close and reopen to retry.");
    }
  };
  $("header button").onclick = () => toggle(false);
  async function ask(message) {
    if (!message.trim() || $("#talk button").disabled) return;
    $("#talk button").disabled = true;
    $("aside").hidden = true;
    bubble(message, true);
    $("#talk").reset();
    const pending = bubble("Searching…");
    try {
      const r = await post("chat", { message });
      pending.remove();
      bubble(r.answer, false, r.source);
    } catch {
      pending.remove();
      bubble("Could not send. Try again shortly.");
      $("#talk input").value = message;
    } finally {
      $("#talk button").disabled = false;
    }
  }
  $("#talk").onsubmit = (e) => {
    e.preventDefault();
    ask(e.target.message.value);
  };
  function contact(mode) {
    kind = mode;
    $("#contact").hidden = !mode;
    $("footer").hidden = $("#talk").hidden = !!mode;
    $("#contact [name=note]").placeholder =
      mode === "lead"
        ? "How can we help?"
        : "Preferred date, time and time zone";
  }
  $("footer button").onclick = () => contact("lead");
  $("footer button:last-child").onclick = () => contact("booking");
  $("#contact button").onclick = () => contact(null);
  $("#contact").onsubmit = async (e) => {
    e.preventDefault();
    const buttons = e.target.querySelectorAll("button");
    buttons.forEach((b) => (b.disabled = true));
    try {
      await post(kind, Object.fromEntries(new FormData(e.target)));
      bubble(
        kind === "booking"
          ? "Request received. Your booking is pending confirmation."
          : "Thank you. Your message has been saved.",
      );
      e.target.reset();
      contact(null);
    } catch {
      bubble("Could not save. Check your details and retry.");
    } finally {
      buttons.forEach((b) => (b.disabled = false));
    }
  };
})();
