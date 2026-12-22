// Optional startup diagnostics. Never print provider responses, tokens or URLs.
use crate::account::var;
use crate::services::client;
use reqwest::RequestBuilder;
use serde_json::Value;

async fn check(name: &str, request: RequestBuilder, validate: impl FnOnce(&Value) -> bool) {
    let status = match request.send().await {
        Ok(r) if r.status().is_success() => match r.json::<Value>().await {
            Ok(body) if validate(&body) => "verified",
            _ => "unexpected response",
        },
        Ok(_) => "provider rejected request",
        Err(_) => "connection failed",
    };
    println!("Provider check {name}: {status}");
}

pub async fn run() {
    let c = client();
    if let (Ok(key), Ok(secret)) = (var("RAZORPAY_KEY_ID"), var("RAZORPAY_KEY_SECRET")) {
        let req = c
            .get("https://api.razorpay.com/v1/plans?count=1")
            .basic_auth(key, Some(secret));
        check("Razorpay plans access", req, |v| v["items"].is_array()).await;
    }
    if let Ok(key) = var("DODO_API_KEY") {
        let mode = if var("DODO_ENVIRONMENT").as_deref() == Ok("live") {
            "live"
        } else {
            "test"
        };
        for name in ["DODO_PRODUCT_STARTER", "DODO_PRODUCT_PRO"] {
            if let Ok(id) = var(name) {
                let url = format!("https://{mode}.dodopayments.com/products/{id}");
                check(name, c.get(url).bearer_auth(&key), |v| {
                    v["product_id"] == id
                })
                .await;
            }
        }
    }
    if let Ok(token) = var("TELEGRAM_TOKEN") {
        let base = format!("https://api.telegram.org/bot{token}");
        check("Telegram bot", c.get(format!("{base}/getMe")), |v| {
            v["ok"] == true && v["result"]["is_bot"] == true
        })
        .await;
        if let Ok(site) = var("PUBLIC_BASE_URL") {
            let req = c.get(format!("{base}/getWebhookInfo"));
            check("Telegram webhook", req, |v| {
                v["result"]["url"] == format!("{site}/webhooks/telegram")
            })
            .await;
        }
    }
    for name in ["WHATSAPP", "INSTAGRAM", "MESSENGER"] {
        let key = if name == "WHATSAPP" {
            "WHATSAPP_PHONE_ID".into()
        } else {
            format!("{name}_ID")
        };
        if let (Ok(id), Ok(token)) = (var(&key), var(&format!("{name}_TOKEN"))) {
            let url = format!("https://graph.facebook.com/v23.0/{id}?fields=id");
            check(name, c.get(url).bearer_auth(token), |v| v["id"] == id).await;
        }
    }
    println!("Provider checks finished. Unconfigured credentials were skipped.");
}
