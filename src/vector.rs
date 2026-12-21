// Semantic fallback for short knowledge bases. Never mix embeddings between assistants.
use crate::*;
use std::sync::{LazyLock, Mutex};
type Index = (String, Vec<String>, Vec<Vec<f64>>);
static CACHE: LazyLock<Mutex<Vec<Index>>> = LazyLock::new(|| Mutex::new(Vec::new()));
fn cosine(a: &[f64], b: &[f64]) -> Option<f64> {
    if a.len() != b.len() {
        return None;
    }
    let norm = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let score = a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>() / (norm(a) * norm(b));
    score.is_finite().then_some(score)
}
async fn embed(input: &[String]) -> Option<Vec<Vec<f64>>> {
    let mut req = services::client().post(env::var("EMBED_URL").ok()?);
    if let Ok(key) = env::var("EMBED_KEY") {
        req = req.bearer_auth(key)
    }
    let result: Value = req
        .json(&json!({"input":input,"model":env::var("EMBED_MODEL").ok()?}))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let mut out = vec![None; input.len()];
    for item in result["data"].as_array()? {
        let i = item["index"].as_u64()? as usize;
        *out.get_mut(i)? = Some(serde_json::from_value(item["embedding"].clone()).ok()?);
    }
    out.into_iter().collect()
}
pub async fn nearest(
    bot: &str,
    q: &str,
    docs: &[(String, String)],
) -> Option<(String, String, i32)> {
    env::var("EMBED_URL").ok()?;
    let pairs: Vec<_> = docs
        .iter()
        .flat_map(|(t, b)| {
            b.lines()
                .filter(|s| !s.trim().is_empty())
                .map(move |s| (t, s.chars().take(1000).collect::<String>()))
        })
        .take(129)
        .collect();
    if pairs.is_empty() || pairs.len() > 128 {
        return None;
    }
    let lines: Vec<_> = pairs.iter().map(|p| p.1.clone()).collect();
    let cached = CACHE
        .lock()
        .ok()?
        .iter()
        .find(|x| x.0 == bot && x.1 == lines)
        .map(|x| x.2.clone());
    let index = match cached {
        Some(v) => v,
        None => {
            let vectors = embed(&lines).await?;
            let mut c = CACHE.lock().ok()?;
            c.retain(|x| x.0 != bot);
            if c.len() >= 8 {
                c.remove(0);
            }
            c.push((bot.to_owned(), lines, vectors.clone()));
            vectors
        }
    };
    let query = embed(&[q.to_owned()]).await?.pop()?;
    let (i, score) = index
        .iter()
        .enumerate()
        .filter_map(|(i, v)| Some((i, cosine(&query, v)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let threshold = env::var("EMBED_THRESHOLD")
        .ok()
        .and_then(|x| x.parse::<f64>().ok())
        .filter(|x| (0.01..=1.).contains(x))
        .unwrap_or(0.75);
    (score >= threshold).then(|| {
        (
            pairs[i].0.clone(),
            pairs[i].1.clone(),
            (score * 100.).round() as i32,
        )
    })
}
#[test]
fn alignment() {
    assert_eq!(cosine(&[1., 0.], &[0., 2.]), Some(0.));
    assert_eq!(cosine(&[0.], &[0.]), None);
    assert_eq!(cosine(&[1.], &[1., 2.]), None);
}
