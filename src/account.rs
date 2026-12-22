use crate::*;
use reqwest::RequestBuilder;
pub const OFF: Error = (
    StatusCode::SERVICE_UNAVAILABLE,
    "Integration not configured.",
);
pub const FAILED: Error = (
    StatusCode::BAD_GATEWAY,
    "Provider request failed. Please retry.",
);
pub fn var(k: &str) -> Result<String> {
    env::var(k).ok().filter(|v| !v.is_empty()).ok_or(OFF)
}
pub fn endpoint(default: &str) -> String {
    #[cfg(debug_assertions)]
    if let Ok(base) = var("FIXTURE_URL") {
        if base.starts_with("http://127.0.0.1:") {
            return base;
        }
    }
    default.into()
}
pub async fn fetch(r: RequestBuilder) -> Result<Value> {
    r.send()
        .await
        .map_err(|_| FAILED)?
        .error_for_status()
        .map_err(|_| FAILED)?
        .json()
        .await
        .map_err(|_| FAILED)
}
fn google_ready() -> bool {
    [
        "GOOGLE_CLIENT_ID",
        "GOOGLE_CLIENT_SECRET",
        "PUBLIC_BASE_URL",
    ]
    .iter()
    .all(|k| var(k).is_ok())
}
pub async fn config() -> Json<Value> {
    Json(
        json!({"setup":var("ALLOW_SIGNUP").as_deref()==Ok("false") && var("SETUP_CODE").is_ok(),"google":google_ready(),"client":env::var("GOOGLE_CLIENT_ID").ok(),"origin":env::var("PUBLIC_BASE_URL").ok()}),
    )
}
pub async fn google(Json(data): Json<Value>) -> Result<Json<Value>> {
    let code = field(&data, "code", 4096)?;
    let verifier = field(&data, "verifier", 128)?;
    if verifier.len() < 43 {
        return Err(BAD);
    }
    let client = services::client();
    let result = fetch(
        client
            .post(format!(
                "{}/token",
                endpoint("https://oauth2.googleapis.com")
            ))
            .form(&[
                ("client_id", var("GOOGLE_CLIENT_ID")?),
                ("client_secret", var("GOOGLE_CLIENT_SECRET")?),
                ("code", code),
                ("code_verifier", verifier),
                ("grant_type", "authorization_code".into()),
                ("redirect_uri", format!("{}/", var("PUBLIC_BASE_URL")?)),
            ]),
    )
    .await?;
    let profile = fetch(
        client
            .get(format!(
                "{}/v1/userinfo",
                endpoint("https://openidconnect.googleapis.com")
            ))
            .bearer_auth(field(&result, "access_token", 4096)?),
    )
    .await?;
    if profile["email_verified"] != true {
        return Err(AUTH);
    }
    let sub = field(&profile, "sub", 255)?;
    if !sub
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AUTH);
    }
    // Use the issuer subject, never attach identities to existing password accounts by email.
    let user = format!("google:{sub}");
    sql(move |db| {
        if var("ALLOW_SIGNUP").as_deref() == Ok("false")
            && !db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM users WHERE email=?)",
                    [&user],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(|_| INTERNAL)?
        {
            return Err(AUTH);
        }
        db.execute("INSERT OR IGNORE INTO users VALUES(?,'oauth')", [&user])
            .map_err(|_| INTERNAL)?;
        let key = id();
        db.execute(
            "INSERT INTO sessions VALUES(?,?,unixepoch()+604800)",
            params![key, user],
        )
        .map_err(|_| INTERNAL)?;
        Ok(Json(json!({"token":key})))
    })
    .await
}
fn price(plan: &str) -> Result<i64> {
    match plan {
        "starter" => Ok(49900),
        "pro" => Ok(119900),
        _ => Err(BAD),
    }
}
pub fn enabled() -> bool {
    var("BILLING_ENABLED").as_deref() == Ok("true")
}
fn razor() -> bool {
    var("RAZORPAY_KEY_ID").is_ok() && var("RAZORPAY_KEY_SECRET").is_ok()
}
fn dodo() -> bool {
    var("DODO_API_KEY").is_ok()
        && var("DODO_PRODUCT_STARTER").is_ok()
        && var("DODO_PRODUCT_PRO").is_ok()
}
pub fn tier(db: &Connection, user: &str) -> Result<String> {
    db.query_row(
        "SELECT COALESCE((SELECT tier FROM plans WHERE owner=? AND expires>unixepoch()),'free')",
        [user],
        |r| r.get(0),
    )
    .map_err(|_| INTERNAL)
}
pub fn reserve(db: &Connection, bot: &str, channel: &str) -> Result<()> {
    if !enabled() {
        return Ok(());
    }
    let owner: String = db
        .query_row("SELECT owner FROM bots WHERE id=?", [bot], |r| r.get(0))
        .map_err(|_| NOT_FOUND)?;
    let plan = tier(db, &owner)?;
    let limit = match plan.as_str() {
        "pro" => 10000,
        "starter" if matches!(channel, "web" | "telegram" | "whatsapp") => 2000,
        "free" if channel == "web" => 100,
        _ => return Err((StatusCode::FORBIDDEN, "Channel unavailable for this plan.")),
    };
    let n=db.execute("INSERT INTO monthly VALUES(?,strftime('%Y-%m','now'),1) ON CONFLICT(bot) DO UPDATE SET period=excluded.period,used=CASE WHEN period=excluded.period THEN used+1 ELSE 1 END WHERE period<>excluded.period OR used<?",params![bot,limit]).map_err(|_|INTERNAL)?;
    if n == 0 {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Monthly message limit reached.",
        ));
    }
    Ok(())
}
fn request(provider: &str, path: &str, create: bool) -> Result<RequestBuilder> {
    let base = match provider {
        "razorpay" => endpoint("https://api.razorpay.com/v1/payment_links"),
        "dodo" => endpoint(if var("DODO_ENVIRONMENT").as_deref() == Ok("live") {
            "https://live.dodopayments.com/checkouts"
        } else {
            "https://test.dodopayments.com/checkouts"
        }),
        _ => return Err(BAD),
    };
    let c = services::client();
    let r = if create {
        c.post(base)
    } else {
        c.get(format!("{base}/{path}"))
    };
    Ok(if provider == "razorpay" {
        r.basic_auth(var("RAZORPAY_KEY_ID")?, Some(var("RAZORPAY_KEY_SECRET")?))
    } else {
        r.bearer_auth(var("DODO_API_KEY")?)
    })
}
pub async fn billing(
    headers: HeaderMap,
    Path(action): Path<String>,
    Json(data): Json<Value>,
) -> Result<Json<Value>> {
    let key = token(&headers)?;
    let who = sql(move |db| owner(db, &key)).await?;
    if action == "status" {
        return sql(move|db|{
 let pending=collect(db,"SELECT json_object('ref',ref,'plan',plan,'provider',provider) FROM purchases WHERE owner=? AND paid=0 ORDER BY rowid DESC LIMIT 10",&who)?;
 Ok(Json(json!({"enabled":enabled(),"tier":tier(db,&who)?,"razorpay":razor(),"dodo":dodo(),"pending":pending})))
 }).await;
    }
    if !enabled() {
        return Err(OFF);
    }
    if action == "checkout" {
        let provider = field(&data, "provider", 16)?;
        let plan = field(&data, "plan", 16)?;
        let amount = price(&plan)?;
        let reference = id();
        let payload = if provider == "razorpay" {
            json!({"amount":amount,"currency":"INR","reference_id":reference,"description":format!("ReplyForge {plan} 30 days")})
        } else {
            json!({"product_cart":[{"product_id":var(&format!("DODO_PRODUCT_{}",plan.to_uppercase()))?,"quantity":1}],"metadata":{"reference":reference},"return_url":format!("{}/",var("PUBLIC_BASE_URL")?)})
        };
        let result = fetch(request(&provider, "", true)?.json(&payload)).await?;
        let (key, url) = if provider == "razorpay" {
            ("id", "short_url")
        } else {
            ("session_id", "checkout_url")
        };
        let remote = field(&result, key, 200)?;
        let link = field(&result, url, 4096)?;
        if !link.starts_with("https://")
            || !remote
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(FAILED);
        }
        return sql(move |db| {
            db.execute(
                "INSERT INTO purchases(ref,owner,provider,remote,plan) VALUES(?,?,?,?,?)",
                params![reference, who, provider, remote, plan],
            )
            .map_err(|_| INTERNAL)?;
            Ok(Json(json!({"url":link,"ref":reference})))
        })
        .await;
    }
    if action != "verify" {
        return Err(BAD);
    }
    let reference = field(&data, "ref", 32)?;
    let (u, r) = (who.clone(), reference.clone());
    let (provider, remote, plan): (String, String, String) = sql(move |db| {
        db.query_row(
            "SELECT provider,remote,plan FROM purchases WHERE owner=? AND ref=? AND paid=0",
            params![u, r],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|_| NOT_FOUND)
    })
    .await?;
    let status = fetch(request(&provider, &remote, false)?).await?;
    let valid = if provider == "razorpay" {
        status["status"] == "paid"
            && status["reference_id"] == reference
            && status["currency"] == "INR"
            && status["amount_paid"] == price(&plan)?
    } else {
        status["payment_status"] == "succeeded"
            && status["payment_id"].as_str().is_some_and(|p| !p.is_empty())
    };
    if !valid {
        return Err((StatusCode::CONFLICT, "Payment not confirmed."));
    }
    sql(move|db|{
 let tx=db.transaction().map_err(|_|INTERNAL)?;
 if tx.execute("UPDATE purchases SET paid=1 WHERE ref=? AND paid=0",[reference]).map_err(|_|INTERNAL)?!=1{return Err(BAD)}
 tx.execute("INSERT INTO plans VALUES(?,?,unixepoch()+2592000) ON CONFLICT(owner) DO UPDATE SET tier=excluded.tier,expires=MAX(unixepoch(),expires)+2592000",params![who,plan]).map_err(|_|INTERNAL)?;
 tx.commit().map_err(|_|INTERNAL)?;
 Ok(Json(json!({"ok":true})))
 }).await
}
