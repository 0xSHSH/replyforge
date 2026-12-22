# ReplyForge integrations

All integrations are optional. Set variables on the Rust server and restart it. Keep secrets outside the repo, screenshots and browser. The default self-hosted mode works without API keys. Public registration is enabled by default. Restrict it after creating operator accounts.

## Google sign-in

Create a web OAuth client with the authorized redirect URI `https://support.example.com/`. Set `PUBLIC_BASE_URL=https://support.example.com` without a trailing slash, `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET`. The button appears only at the configured origin. Local testing can use a registered loopback origin. The browser keeps a one-time state and PKCE verifier. The server exchanges the authorization code, requests the Google profile and checks that the email is verified. Accounts are keyed by the Google subject. A matching password email keeps its own workspace.

## Local models

Start an OpenAI-compatible model server. For a small local test, run Ollama, pull both models, then start ReplyForge.

```sh
ollama pull qwen2.5:0.5b
ollama pull all-minilm
LLM_URL=http://127.0.0.1:11434/v1/chat/completions \
LLM_MODEL=qwen2.5:0.5b \
EMBED_URL=http://127.0.0.1:11434/v1/embeddings \
EMBED_MODEL=all-minilm \
cargo run --release --locked
```

- Exact term matching runs first. A miss triggers cosine search when both embedding variables are present. The first request sends up to 128 nonempty source lines, each truncated to 1,000 characters. Larger knowledge bases stay on lexical search. Cached vectors are scoped by assistant and source text. Up to eight indexes are cached in memory.
- Set `EMBED_KEY` for a private embeddings endpoint. Both question and source text can leave your machine if you choose a remote provider. Set `LLM_KEY` independently for chat.
- The default `EMBED_THRESHOLD` is 0.75. Calibrate it using representative questions and irrelevant counterexamples. The small demonstration uses 0.2 for a deliberately loose paraphrase. A match score measures similarity, not factual accuracy.
- The [manual inference workflow](../.github/workflows/inference.yml) pulls real models into an isolated GitHub runner. It checks that a question about a car retrieves an automobile excerpt and the generated answer includes the expected color. This is a smoke test, not a quality evaluation.

## Billing and plans

Billing defaults to off. To exercise it, set `BILLING_ENABLED=true` with sandbox credentials. Under **Plans**, select a tier and hosted checkout. Return to the original tab and press **Verify payment**. Only a server-side lookup of the owner's pending transaction can grant access. Duplicate confirmation is rejected.

| Plan | Monthly chat requests per assistant | Available channels |
|---|---:|---|
| Free | 100 | Web |
| Starter | 2,000 | Web, WhatsApp and Telegram |
| Pro | 10,000 | All supported channels |

- Razorpay uses `RAZORPAY_KEY_ID` and `RAZORPAY_KEY_SECRET`. Use test keys. Payment links charge ₹499 for Starter or ₹1,199 for Pro. The server verifies status, reference, currency and paid amount.
- Dodo Payments uses `DODO_API_KEY`, `DODO_PRODUCT_STARTER`, `DODO_PRODUCT_PRO` and `PUBLIC_BASE_URL`. Configure one-time products and verify their currency and price in the provider dashboard. Only `DODO_ENVIRONMENT=live` selects live mode. The server checks the payment status on the stored checkout session.
- Checkout grants 30 days account-wide. A new purchase changes the tier immediately and adds 30 days to any remaining term. Avoid switching tiers mid-term. Quotas reset at the UTC calendar month boundary. Playground and channel calls count. Failed downstream requests can consume quota. Only the ten most recent pending orders appear in the UI.
- Refunds, subscription renewals, automatic payment reconciliation and add-on credits require separate handling. Use sandbox verification with your own provider account before offering paid service.

## Messaging and alerts

Set `CHANNEL_BOT` to the ID in the Install snippet. These settings route to **one assistant per server**. Register callbacks on the provider side over HTTPS. Only text messages are handled.

| Channel | Callback path | Required settings |
|---|---|---|
| Telegram private chat | `/webhooks/telegram` | `TELEGRAM_TOKEN`, `TELEGRAM_SECRET` matching the webhook secret token |
| WhatsApp Cloud API | `/webhooks/meta` | `WHATSAPP_PHONE_ID`, `WHATSAPP_TOKEN` |
| Instagram via Facebook Login | `/webhooks/meta` | `INSTAGRAM_ID`, `INSTAGRAM_TOKEN` |
| Messenger | `/webhooks/meta` | `MESSENGER_ID`, `MESSENGER_TOKEN` |

Meta channels also require `META_VERIFY_TOKEN` and `META_APP_SECRET`. The server answers the subscription challenge and verifies the signed raw body before accepting events. Meta Graph calls use v23.0. Confirm permissions, account IDs and the API version before enabling a channel. Successful message IDs are retained for seven days to suppress duplicate replies. A failed delivery can be retried by the provider and can create another inbox event.

For operator alerts, configure a trusted HTTPS `NOTIFY_URL` and optional bearer `NOTIFY_TOKEN`. Leads, bookings and unmatched questions for the configured assistant trigger a JSON POST containing `bot`, `event` and `data`. Treat these payloads as personal information. Obtain consent, restrict access and keep an appropriate retention policy. Delivery is best effort. The inbox remains the record of requests. Use an authorized webhook receiver for email or CRM forwarding.

## What CI covers

`node tests/providers.mjs` starts a disposable debug server and a local provider fixture. It checks Google code exchange, session persistence, semantic matching, underpaid and duplicate payments, account isolation, both payment adapters, webhook verification, duplicate event handling and notification delivery. The fixture endpoint override is limited to debug builds and loopback. No external payment, identity or messaging account is exercised by these tests.

## Railway deployment and verification

1. Connect this private GitHub repo to a single Railway service using the checked-in Dockerfile and railway.toml. Attach a persistent volume at `/data` before storing any accounts. Confirm pricing and usage limits before provisioning. Leave BIND unset so the container uses Railway's assigned PORT.
2. Start with billing disabled. Create the operator account over restricted access, then set `ALLOW_SIGNUP=false` and restart. Confirm the same account can still sign in. On a publicly reachable host, restrict registration at the proxy during initial setup. Verify `/api/health` over HTTPS.
3. Set `PUBLIC_BASE_URL` to the exact HTTPS origin. Use the provider variables above in the service's protected settings. Keep secret values out of Git, issue trackers and chat. Establish the Telegram and Meta callbacks through the provider dashboards. Confirm the assistant ID before enabling any channel.
4. To perform read-only provider checks, temporarily set `VERIFY_PROVIDERS=true`, restart and review the service logs for individual provider results. Remove the flag afterward. The checks use Razorpay plan-list access, Dodo product IDs, Telegram bot identity and webhook URL, and Meta resource ID access. Missing credentials are skipped. No provider response bodies, URLs or secrets are logged. A healthy web server does not imply that a provider verified successfully.
5. Separately test Google sign-in, checkout in provider sandbox mode and incoming messages from authorized test accounts. Read access alone cannot establish delivery or payment capture. Keep real transactions and customer traffic disabled until you confirm the results.

### Private first sign-up

For a fresh public deployment, set `ALLOW_SIGNUP=false` and generate a random `SETUP_CODE` of at least 32 characters in the host's protected variables before first launch. Select **Create an account** and enter that code with your own email and password. The server accepts it only while the users table is empty. Remove the variable after first use and leave registration closed. Never put the code in a URL or send it over chat.
