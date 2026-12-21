use crate::*;
use account::{endpoint, var, FAILED};
use axum::body::Bytes;
use axum::extract::Query;
use ring::hmac;
use std::collections::HashMap;

pub async fn verify(Query(q): Query<HashMap<String, String>>) -> Result<String> {
    if q.get("hub.mode").map(String::as_str) != Some("subscribe")
        || q.get("hub.verify_token") != Some(&var("META_VERIFY_TOKEN")?)
    {
        return Err(AUTH);
    }
    q.get("hub.challenge").cloned().ok_or(BAD)
}
fn signature(headers: &HeaderMap, raw: &[u8]) -> Result<()> {
    let key = hmac::Key::new(hmac::HMAC_SHA256, var("META_APP_SECRET")?.as_bytes());
    let hex = headers
        .get("x-hub-signature-256")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("sha256="))
        .filter(|s| s.is_ascii() && s.len() == 64)
        .ok_or(AUTH)?;
    let bytes = (0..64)
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| AUTH)?;
    hmac::verify(&key, raw, &bytes).map_err(|_| AUTH)
}
pub async fn telegram(headers: HeaderMap, raw: Bytes) -> Result<StatusCode> {
    if headers
        .get("x-telegram-bot-api-secret-token")
        .and_then(|h| h.to_str().ok())
        != Some(var("TELEGRAM_SECRET")?.as_str())
    {
        return Err(AUTH);
    }
    let d: Value = serde_json::from_slice(&raw).map_err(|_| BAD)?;
    let m = &d["message"];
    if m["chat"]["type"] == "private" && m["text"].is_string() {
        send(
            "telegram",
            &d["update_id"].as_i64().ok_or(BAD)?.to_string(),
            &m["chat"]["id"].as_i64().ok_or(BAD)?.to_string(),
            &m["text"],
        )
        .await?;
    }
    Ok(StatusCode::OK)
}
fn items(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub async fn meta(headers: HeaderMap, raw: Bytes) -> Result<StatusCode> {
    signature(&headers, &raw)?;
    let d: Value = serde_json::from_slice(&raw).map_err(|_| BAD)?;
    for entry in items(&d["entry"]) {
        for change in items(&entry["changes"]) {
            let value = &change["value"];
            if value["metadata"]["phone_number_id"] != var("WHATSAPP_PHONE_ID")? {
                continue;
            }
            for m in items(&value["messages"]) {
                if m["text"]["body"].is_string() {
                    send(
                        "whatsapp",
                        &field(m, "id", 512)?,
                        &field(m, "from", 64)?,
                        &m["text"]["body"],
                    )
                    .await?
                }
            }
        }
        for m in items(&entry["messaging"]) {
            let channel = if d["object"] == "instagram" {
                "instagram"
            } else {
                "messenger"
            };
            if m["message"]["is_echo"] == true
                || !m["message"]["text"].is_string()
                || entry["id"] != var(&format!("{}_ID", channel.to_uppercase()))?
            {
                continue;
            }
            send(
                channel,
                &field(&m["message"], "mid", 512)?,
                &field(&m["sender"], "id", 64)?,
                &m["message"]["text"],
            )
            .await?;
        }
    }
    Ok(StatusCode::OK)
}
async fn send(channel: &'static str, mid: &str, recipient: &str, text: &Value) -> Result<()> {
    let bot = var("CHANNEL_BOT")?;
    let key = format!("{channel}:{mid}");
    let k = key.clone();
    let fresh = sql(move |db| {
        db.execute(
            "DELETE FROM deliveries WHERE created<unixepoch()-604800",
            [],
        )
        .map_err(|_| INTERNAL)?;
        Ok(db
            .execute("INSERT OR IGNORE INTO deliveries(id) VALUES(?)", [k])
            .map_err(|_| INTERNAL)?
            == 1)
    })
    .await?;
    if !fresh {
        return Ok(());
    }
    let result=async{
 let Json(reply)=respond(bot,"chat".into(),json!({"message":text}),channel).await?;
 let answer:String=reply["answer"].as_str().ok_or(INTERNAL)?.chars().take(950).collect();
 let c=services::client();
 let r=if channel=="telegram"{
 c.post(format!("{}/bot{}/sendMessage",endpoint("https://api.telegram.org"),var("TELEGRAM_TOKEN")?)).json(&json!({"chat_id":recipient,"text":answer}))
 }else{
 let (sender,payload)=if channel=="whatsapp"{
 (var("WHATSAPP_PHONE_ID")?,json!({"messaging_product":"whatsapp","to":recipient,"type":"text","text":{"body":answer}}))
 }else{
 (var(&format!("{}_ID",channel.to_uppercase()))?,json!({"recipient":{"id":recipient},"message":{"text":answer}}))
 };
 c.post(format!("{}/{}/messages",endpoint("https://graph.facebook.com/v23.0"),sender)).bearer_auth(var(&format!("{}_TOKEN",channel.to_uppercase()))?).json(&payload)
 };
 r.send().await.map_err(|_|FAILED)?.error_for_status().map_err(|_|FAILED)?;
 Ok(())
 }.await;
    if result.is_err() {
        sql(move |db| {
            db.execute("DELETE FROM deliveries WHERE id=?", [key])
                .map_err(|_| INTERNAL)
        })
        .await?;
    }
    result
}
pub fn notify(bot: &str, action: &str, data: &Value) {
    if var("CHANNEL_BOT").as_deref() != Ok(bot) || (action == "chat" && data["match"] != 0) {
        return;
    }
    let Ok(url) = var("NOTIFY_URL") else { return };
    if !url.starts_with("https://")
        && !(cfg!(debug_assertions) && url.starts_with("http://127.0.0.1:"))
    {
        return;
    }
    let payload = json!({"bot":bot,"event":action,"data":data});
    tokio::spawn(async move {
        let mut r = services::client().post(url).json(&payload);
        if let Ok(key) = var("NOTIFY_TOKEN") {
            r = r.bearer_auth(key)
        }
        if !matches!(r.send().await,Ok(v) if v.status().is_success()) {
            eprintln!("Notification failed")
        }
    });
}
