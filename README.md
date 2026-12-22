# ReplyForge

[![Rust checks](https://github.com/0xSHSH/replyforge/actions/workflows/check.yml/badge.svg)](https://github.com/0xSHSH/replyforge/actions/workflows/check.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-5252ce)](LICENSE)

**Turn your help pages into a support widget, then use unanswered questions to improve it.** ReplyForge runs as one Rust executable with a built-in dashboard, an embeddable JavaScript widget and a local SQLite database. It works without a model key.

[Integration guide](docs/integrations.md) · [Quick start](#quick-start) · [Try the demo](#try-the-demo) · [Install the widget](#install-the-widget) · [Configuration](#configuration) · [Checks](#checks)

![ReplyForge studio showing latest questions, source matches and the knowledge gap queue](docs/studio.png)

## Quick start

Install stable [Rust](https://rustup.rs/) and a C compiler for bundled SQLite. Use a fresh writable directory for your database.

```sh
git clone https://github.com/0xSHSH/replyforge.git
cd replyforge
cargo run --locked
```

Open **[127.0.0.1:8000](http://127.0.0.1:8000)** and click **Create an account**. Choose a unique password of at least 10 characters. The server creates `replyforge.sqlite` in the working directory. The dashboard and widget are compiled into the binary. Rebuild after changing files under `web/`.

### Download a Linux build

Open a successful [main branch run](https://github.com/0xSHSH/replyforge/actions/workflows/check.yml?query=branch%3Amain) and download **replyforge-linux-x86_64** under Artifacts. Extract the GitHub ZIP. Run these commands inside the extracted directory on a compatible x86-64 Linux system such as Ubuntu 24.04.

```sh
sha256sum -c SHA256SUMS
tar xzf replyforge-linux-x86_64.tar.gz
./replyforge
```

GitHub requires repository access to download private artifacts. Builds expire according to the repository retention policy. Use Cargo on Windows, macOS or other architectures.

### Docker

```sh
docker build -t replyforge .
docker run --rm -p 127.0.0.1:8000:8000 -v replyforge-data:/data replyforge
```

Keep the named volume across upgrades. Pass configuration using Docker's `-e` or `--env-file` options.

## Try the demo

1. Create **Juniper Supply** and choose the **Store** starter. The example data is fictional. Replace it before publishing.
2. Ask **Do you deliver?** in Playground. The answer should cite the Store guide and give a shipping estimate of 3–5 business days.
3. Ask **Is gift wrapping available?** and open Overview. Select **Add answer** on the new gap. Enter **Gifts** as the title and **Gift wrapping is available for free.** as the answer.
4. Repeat the question in Playground. The new answer should cite Gifts. The original miss remains in your history, marked as addressed.
5. In Appearance, change the welcome message, accent and quick questions. Separate questions with a vertical bar.
6. Open Install → Preview widget. Request a booking, then check Contacts and download a CSV. Follow up manually to confirm the time.

| Website widget | Mobile studio |
|:---:|:---:|
| <img src="docs/widget.png" width="680" alt="Widget showing shipping and opening hours with source citations"> | <img src="docs/mobile.png" width="197" alt="Assistant metrics on a narrow screen"> |

Screenshots come from the automated Chrome demo with fictional data.

## Add knowledge

- **Text** works best with one complete answer per line. Include the topic in each answer, such as “Returns require a receipt within 30 days.”
- **File** reads plain text, Markdown or CSV locally into the editor. Check the content before saving. The file picker accepts up to 100,000 bytes.
- **Website** extracts headings, list items, paragraphs and table cells from an HTTPS page on an approved host. Enable **Follow same-site links** to visit up to ten URLs on the same origin. The importer skips linked query strings and combines the extracted text in a single source. It skips redirects and refuses responses over 2 MB. For client-rendered pages, paste the visible text instead.
- **Knowledge** lets you search, edit or remove sources. Each assistant supports 50 sources of up to 100,000 bytes each. Only include information suitable for public visitors.

### How answers work

The Rust matcher normalizes query terms, removes common English words and groups synonyms such as “refund” and “return”. It scans source lines and selects the highest overlap with the query. Below 45% it tries optional [vector search](docs/integrations.md#local-models). If no source matches, it records a gap and invites the visitor to leave contact details. Overlap is the fraction of distinct search terms matched, **not a probability of correctness**.

A match returns up to 1,600 characters of source text by default. With a model configured, the server sends the question, matching excerpt and assistant instructions to a chat completions endpoint. If that call fails or returns blank content, ReplyForge falls back to the source. Review generated responses for accuracy. No model call is made on a miss.

## Install the widget

Host ReplyForge behind HTTPS, sign in at its public origin and copy the script from **Install**. Place it before the closing body tag on your site.

```html
<script src="https://support.example.com/widget.js" data-bot="YOUR_ASSISTANT_ID" defer></script>
```

Replace the example host and ID. A localhost URL only works on the machine running the service. The public widget uses Shadow DOM, sends no admin token and talks to the script's origin. If your site uses a content security policy, check its script, styles and connection rules. The assistant ID is public. Never paste a session token or API key into the snippet.

## Configuration

See the [integration guide](docs/integrations.md) for Google login, embeddings, plan quotas, Razorpay, Dodo Payments, social channels and alerts. Set these variables in the server process. Cargo does not automatically load a .env file.

| Variable | Default | Purpose |
|---|---|---|
| `BIND` | `127.0.0.1:8000` | Listen address |
| `DATABASE_PATH` | `replyforge.sqlite` | Database file in an existing writable directory |
| `ALLOW_SIGNUP` | enabled | Set to `false` after creating operator accounts to close registration |
| `IMPORT_HOSTS` | empty | Comma-separated exact hostnames you control, such as `help.example.com,docs.example.com` |
| `LLM_URL` | unset | Full OpenAI-compatible chat completions endpoint |
| `LLM_MODEL` | unset | Model ID required with the endpoint |
| `LLM_KEY` | unset | Optional server-side bearer token |

For example, with Ollama running locally and the chosen model already installed, start the app with the following shell command.

```sh
LLM_URL=http://127.0.0.1:11434/v1/chat/completions LLM_MODEL=llama3.2 cargo run --release --locked
```

### Before exposing a server

- Register operators locally, restart with `ALLOW_SIGNUP=false`, use HTTPS and restrict access to the admin interface. Place rate limits on authentication and public traffic at the proxy. The app limits concurrent password work and reserves 60 non-config public requests per assistant per UTC minute.
- Allow only trusted import domains. Restrict outbound network access to approved destinations. Set provider spend limits before enabling paid models.
- Passwords are hashed with Argon2. Session tokens live in browser session storage and expire server-side after seven days. Sign out to revoke a token immediately.
- Protect SQLite files and backups. Conversations, contact details and requests are stored locally in plaintext. Obtain consent and define retention before gathering real customer data. The overview, inbox and CSV use the latest 500 events per assistant, including Playground tests. Older events remain in SQLite.
- Keep one persistent instance for this SQLite deployment. Back up via SQLite's backup API or stop the service before copying the database and WAL files. Check availability with `GET /api/health`.

## Checks

```sh
cargo fmt --check
cargo test --locked
cargo build --locked
```

For integration tests, start the debug binary on port 8000 using a fresh disposable database, open registration and no external provider. In another terminal run the following from the repository root with Node 22 and Google Chrome installed.

```sh
npm install --no-save --no-package-lock playwright@1.56.1
node tests/api.mjs
node tests/ui.mjs
node tests/embed.mjs
node tests/model.mjs
node tests/providers.mjs
```

The tests create sample accounts and local screenshots. Use a new test database for each run. The model test starts its own debug server on port 8123 and a local provider fixture. CI also runs the API suite against the optimized Linux executable.

## Search benchmark

In [this GitHub Actions run](https://github.com/0xSHSH/replyforge/actions/runs/50986329590), 300 synthetic product queries over 1,000 lines returned identical matches for both Rust implementations.

| Retrieval method | Total time |
|---|---:|
| Full line scan | 181.54 ms |
| Inverted index, including first build | 2.15 ms |

The indexed lookup ran **84.29× faster** in that sample. The measurement excludes HTTP, SQLite, embeddings and model generation. It compares two Rust search implementations. It cannot establish an end-to-end speedup over the old Python application. The cache checks assistant ID and exact source content before reuse. Knowledge bases over 200,000 bytes use the original scan.

To reproduce from the repository root, run the following on a machine with Rust installed.

```sh
rustc --edition 2021 -O --test src/search.rs -o target-search-test
./target-search-test --ignored --nocapture
```

## Migration scope

ReplyForge is a Rust rewrite of the WebGPT support workflow. It starts with a new database. Recreate accounts and import reviewed public content. The previous Python database and Chroma indexes are incompatible. The Rust app supports bounded crawling, optional vector retrieval, OAuth, one-time plans and operator-configured messaging. It does not migrate legacy subscriptions or customer accounts. Booking requests require manual confirmation. Email delivery needs an external notification receiver. Third-party adapters have local contract tests and still need provider-side setup and sandbox validation.

**ReplyForge by Shanmukh Sharma** · [MIT license](LICENSE)
