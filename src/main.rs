mod account;
mod channels;
mod preflight;
mod search;
mod services;
mod vector;
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{DefaultBodyLimit, Path},
    http::{HeaderMap, Method, StatusCode},
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{env, time::Duration};
use tower_http::cors::CorsLayer;
use uuid::Uuid;

type Error = (StatusCode, &'static str);
type Result<T> = std::result::Result<T, Error>;
const BAD: Error = (StatusCode::BAD_REQUEST, "Check your inputs.");
const AUTH: Error = (StatusCode::UNAUTHORIZED, "Please sign in again.");
const NOT_FOUND: Error = (StatusCode::NOT_FOUND, "Assistant not found.");
const INTERNAL: Error = (
    StatusCode::INTERNAL_SERVER_ERROR,
    "Could not complete request.",
);
fn id() -> String {
    Uuid::new_v4().simple().to_string()
}
fn open() -> Result<Connection> {
    let db =
        Connection::open(env::var("DATABASE_PATH").unwrap_or_else(|_| "replyforge.sqlite".into()))
            .map_err(|_| INTERNAL)?;
    db.busy_timeout(Duration::from_secs(3))
        .map_err(|_| INTERNAL)?;
    db.pragma_update(None, "foreign_keys", true)
        .map_err(|_| INTERNAL)?;
    Ok(db)
}
async fn sql<T: Send + 'static>(
    run: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(move || run(&mut open()?))
        .await
        .map_err(|_| INTERNAL)?
}
fn field(data: &Value, key: &str, max: usize) -> Result<String> {
    let v = data[key].as_str().unwrap_or("").trim();
    if v.is_empty() || v.len() > max {
        return Err(BAD);
    }
    Ok(v.into())
}
fn email(data: &Value) -> Result<String> {
    let value = field(data, "email", 254)?.to_lowercase();
    let (user, domain) = value.split_once('@').ok_or(BAD)?;
    if user.is_empty()
        || !domain.contains('.')
        || domain.contains('@')
        || value.contains(char::is_whitespace)
    {
        return Err(BAD);
    }
    Ok(value)
}
fn token(headers: &HeaderMap) -> Result<String> {
    headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(str::to_owned)
        .ok_or(AUTH)
}
fn owner(db: &Connection, key: &str) -> Result<String> {
    db.query_row(
        "SELECT owner FROM sessions WHERE token=? AND expires>unixepoch()",
        [key],
        |r| r.get(0),
    )
    .map_err(|_| AUTH)
}
fn check(db: &Connection, key: &str, bot: &str) -> Result<()> {
    let user = owner(db, key)?;
    db.query_row(
        "SELECT 1 FROM bots WHERE id=? AND owner=?",
        params![bot, user],
        |_| Ok(()),
    )
    .map_err(|_| NOT_FOUND)
}
static WORK: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
async fn auth(Path(action): Path<String>, Json(data): Json<Value>) -> Result<Json<Value>> {
    let _permit = WORK
        .try_acquire()
        .map_err(|_| (StatusCode::TOO_MANY_REQUESTS, "Try again shortly."))?;
    let user = email(&data)?;
    let pass = field(&data, "password", 256)?;
    if pass.len() < 10 {
        return Err((
            StatusCode::BAD_REQUEST,
            "Use a password with at least 10 characters.",
        ));
    }
    sql(move |db| {
        match action.as_str() {
            "signup" => {
                let closed = env::var("ALLOW_SIGNUP").as_deref() == Ok("false");
                let denied = (StatusCode::FORBIDDEN, "Registration is closed.");
                if closed {
                    let expected = env::var("SETUP_CODE").unwrap_or_default();
                    if expected.len() < 32 || data["setup"].as_str() != Some(expected.as_str()) {
                        return Err(denied);
                    }
                }
                let salt = SaltString::generate(&mut rand_core::OsRng);
                let hash = Argon2::default()
                    .hash_password(pass.as_bytes(), &salt)
                    .map_err(|_| INTERNAL)?
                    .to_string();
                let added = db
                    .execute(
                        "INSERT INTO users SELECT ?,? WHERE ? OR NOT EXISTS(SELECT 1 FROM users)",
                        params![user, hash, !closed],
                    )
                    .map_err(|_| (StatusCode::CONFLICT, "Account exists. Try signing in."))?;
                if added == 0 {
                    return Err(denied);
                }
            }
            "login" => {
                let invalid = (StatusCode::UNAUTHORIZED, "Invalid email or password.");
                let hash: String = db
                    .query_row("SELECT hash FROM users WHERE email=?", [&user], |r| {
                        r.get(0)
                    })
                    .map_err(|_| invalid)?;
                Argon2::default()
                    .verify_password(
                        pass.as_bytes(),
                        &PasswordHash::new(&hash).map_err(|_| invalid)?,
                    )
                    .map_err(|_| invalid)?;
            }
            _ => return Err(BAD),
        }
        let key = id();
        db.execute("DELETE FROM sessions WHERE expires<=unixepoch()", [])
            .map_err(|_| INTERNAL)?;
        db.execute(
            "INSERT INTO sessions VALUES(?,?,unixepoch()+604800)",
            params![key, user],
        )
        .map_err(|_| INTERNAL)?;
        Ok(Json(json!({"token":key})))
    })
    .await
}
fn collect(db: &Connection, query: &str, param: &str) -> Result<Vec<Value>> {
    let mut st = db.prepare(query).map_err(|_| INTERNAL)?;
    let items = st
        .query_map([param], |r| r.get::<_, String>(0))
        .map_err(|_| INTERNAL)?;
    items
        .map(|item| serde_json::from_str(&item.map_err(|_| INTERNAL)?).map_err(|_| INTERNAL))
        .collect()
}
async fn admin(
    headers: HeaderMap,
    Path(action): Path<String>,
    Json(mut data): Json<Value>,
) -> Result<Json<Value>> {
    let key = token(&headers)?;
    let bot = data["bot"].as_str().unwrap_or("").to_owned();
    if action == "import" {
        let (k, b) = (key.clone(), bot.clone());
        sql(move |db| check(db, &k, &b)).await?;
        let url = field(&data, "url", 2048)?;
        data["text"] = Value::String(services::page(&url, data["crawl"] == "on").await?);
    }
    sql(move|db|{
        let user=owner(db,&key)?;
        match action.as_str(){
            "logout"=>{db.execute("DELETE FROM sessions WHERE token=?",[key]).map_err(|_|INTERNAL)?;return Ok(Json(json!({})))},
            "list"=>return Ok(Json(json!(collect(db,"SELECT json_object('id',id,'name',name) FROM bots WHERE owner=? ORDER BY rowid DESC",&user)?))),
            "create"=>{
                let name=field(&data,"name",60)?;
                let bid=id();
                db.execute("INSERT INTO bots(id,owner,name) VALUES(?,?,?)",params![bid,user,name]).map_err(|_|INTERNAL)?;
                return Ok(Json(json!({"id":bid})))
            }
            _=>check(db,&key,&bot)?
        }
        match action.as_str(){
            "overview"=>{
                let config=config(db,&bot)?;
                let docs=collect(db,"SELECT json_object('id',id,'title',title,'text',body) FROM docs WHERE bot=? ORDER BY rowid DESC",&bot)?;
                let events=collect(db,"SELECT json_object('id',id,'kind',kind,'info',json(info),'time',created) FROM events WHERE bot=? ORDER BY rowid DESC LIMIT 500",&bot)?;
                return Ok(Json(json!({"config":config,"docs":docs,"events":events})))
            }
            "settings"=>{
                let color=field(&data,"color",7)?;
                if !color.starts_with('#')||color.len()!=7||!color[1..].chars().all(|c|c.is_ascii_hexdigit()){return Err(BAD)}
                db.execute("UPDATE bots SET name=?,welcome=?,color=?,persona=?,prompts=? WHERE id=?",params![field(&data,"name",60)?,field(&data,"welcome",500)?,color,field(&data,"persona",500)?,field(&data,"prompts",500)?,bot]).map_err(|_|INTERNAL)?;
            }
            "import"|"train"|"resolve"=>{
                let tx=db.transaction().map_err(|_|INTERNAL)?;
                let db=&tx;
                let title=field(&data,"title",160)?;
                let body=field(&data,"text",100000)?;
                let count:i64=db.query_row("SELECT count(*) FROM docs WHERE bot=?",[&bot],|r|r.get(0)).map_err(|_|INTERNAL)?;
                if count>=50{return Err((StatusCode::CONFLICT,"Remove a source first. Limit is 50."))}
                db.execute("INSERT INTO docs VALUES(?,?,?,?)",params![id(),bot,title,body]).map_err(|_|INTERNAL)?;
                if action=="resolve" {
                    let changed=db.execute("UPDATE events SET info=json_set(info,'$.resolved',1) WHERE id=? AND bot=? AND kind='chat' AND json_extract(info,'$.match')=0 AND json_extract(info,'$.resolved') IS NULL",params![field(&data,"id",40)?,bot]).map_err(|_|INTERNAL)?;
                    if changed==0{return Err(NOT_FOUND)}
                }
                tx.commit().map_err(|_|INTERNAL)?;
            }
            "edit"=>{
                let changed=db.execute("UPDATE docs SET title=?,body=? WHERE id=? AND bot=?",params![field(&data,"title",160)?,field(&data,"text",100000)?,field(&data,"id",40)?,bot]).map_err(|_|INTERNAL)?;
                if changed==0{return Err(NOT_FOUND)}
            }
            "remove"=>{db.execute("DELETE FROM docs WHERE id=? AND bot=?",params![field(&data,"id",40)?,bot]).map_err(|_|INTERNAL)?;}
            "dismiss"=>{db.execute("DELETE FROM events WHERE id=? AND bot=?",params![field(&data,"id",40)?,bot]).map_err(|_|INTERNAL)?;}
            "delete"=>{db.execute("DELETE FROM bots WHERE id=?",[bot]).map_err(|_|INTERNAL)?;}
            _=>return Err(BAD)
        }
        Ok(Json(json!({"ok":true})))
    }).await
}
fn config(db: &Connection, bot: &str) -> Result<Value> {
    collect(db,"SELECT json_object('name',name,'welcome',welcome,'color',color,'prompts',prompts,'persona',persona) FROM bots WHERE id=?",bot)?.pop().ok_or(NOT_FOUND)
}
async fn public(
    Path((bot, action)): Path<(String, String)>,
    Json(data): Json<Value>,
) -> Result<Json<Value>> {
    respond(bot, action, data, "web").await
}
async fn respond(
    bot: String,
    action: String,
    data: Value,
    channel: &'static str,
) -> Result<Json<Value>> {
    let b = bot.clone();
    let mut cfg = sql(move |db| config(db, &b)).await?;
    if action == "config" {
        cfg.as_object_mut().unwrap().remove("persona");
        return Ok(Json(cfg));
    }
    let charge = action == "chat";
    // Atomically reserve capacity before retrieval or metered provider calls.
    let b = bot.clone();
    sql(move |db| {
        let changed = db
            .execute(
                "INSERT INTO usage_window VALUES(?,unixepoch()/60,1)
                 ON CONFLICT(bot) DO UPDATE SET minute=excluded.minute,
                 requests=CASE WHEN minute=excluded.minute THEN requests+1 ELSE 1 END
                 WHERE minute<>excluded.minute OR requests<60",
                [&b],
            )
            .map_err(|_| INTERNAL)?;
        if changed == 0 {
            return Err((StatusCode::TOO_MANY_REQUESTS, "Busy. Retry in one minute."));
        }
        if charge {
            account::reserve(db, &b, channel)?;
        }
        Ok(())
    })
    .await?;
    let mut info = match action.as_str() {
        "chat" => {
            let q = field(&data, "message", 2000)?;
            let b = bot.clone();
            let query = q.clone();
            let (mut found, docs) = sql(move |db| {
                let mut st = db
                    .prepare("SELECT title,body FROM docs WHERE bot=? ORDER BY rowid")
                    .map_err(|_| INTERNAL)?;
                let docs = st
                    .query_map([&b], |r| Ok((r.get(0)?, r.get(1)?)))
                    .map_err(|_| INTERNAL)?
                    .collect::<rusqlite::Result<Vec<(String, String)>>>()
                    .map_err(|_| INTERNAL)?;
                Ok((search::lookup(&b, &query, &docs), docs))
            })
            .await?;
            let semantic = found.is_none();
            if semantic {
                found = vector::nearest(&bot, &q, &docs).await;
            }
            match found {
                Some((title, line, score)) => {
                    let answer =
                        services::answer(&q, &line, cfg["persona"].as_str().unwrap_or("")).await;
                    json!({"question":q,"generated":answer.is_some(),"answer":answer.unwrap_or(line),"source":title,"match":score,"semantic":semantic})
                }
                None => {
                    json!({"question":q,"answer":"I couldn't find that in the knowledge base. Leave your email for follow-up.","match":0})
                }
            }
        }
        "lead" | "booking" => json!({"email":email(&data)?,"note":field(&data,"note",500)?}),
        _ => return Err(BAD),
    };
    info["channel"] = json!(channel);
    let response = info.clone();
    sql(move |db| {
        db.execute(
            "INSERT INTO events(id,bot,kind,info) VALUES(?,?,?,?)",
            params![id(), bot, action, info.to_string()],
        )
        .map_err(|_| INTERNAL)?;
        channels::notify(&bot, &action, &info);
        Ok(Json(response))
    })
    .await
}
#[tokio::main]
async fn main() {
    open()
        .expect("database")
        .execute_batch(include_str!("schema.sql"))
        .expect("schema");
    if env::var("VERIFY_PROVIDERS").as_deref() == Ok("true") {
        tokio::spawn(preflight::run());
    }
    let cors = CorsLayer::permissive().allow_methods([Method::POST]);
    let app = Router::new()
        .route("/webhooks/telegram", post(channels::telegram))
        .route("/webhooks/meta", get(channels::verify).post(channels::meta))
        .route("/api/providers", get(account::config))
        .route("/api/google", post(account::google))
        .route("/api/billing/{action}", post(account::billing))
        .route("/api/public/{bot}/{action}", post(public).layer(cors))
        .route("/api/auth/{action}", post(auth))
        .route("/api/admin/{action}", post(admin))
        .route(
            "/api/health",
            get(|| async { Json(json!({"status":"ok"})) }),
        )
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [("content-type", "text/javascript")],
                    include_str!("../web/app.js"),
                )
                    .into_response()
            }),
        )
        .route(
            "/widget.js",
            get(|| async {
                (
                    [("content-type", "text/javascript")],
                    include_str!("../web/widget.js"),
                )
                    .into_response()
            }),
        )
        .route(
            "/app.css",
            get(|| async {
                (
                    [("content-type", "text/css")],
                    include_str!("../web/app.css"),
                )
                    .into_response()
            }),
        )
        .layer(DefaultBodyLimit::max(256 * 1024));
    let addr = env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8000".into());
    println!("ReplyForge at http://{addr}");
    axum::serve(tokio::net::TcpListener::bind(addr).await.unwrap(), app)
        .await
        .unwrap();
}
