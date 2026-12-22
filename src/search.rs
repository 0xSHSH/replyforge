use std::collections::HashSet;

fn terms(line: &str) -> HashSet<String> {
    line.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| {
            w.chars().count() > 1
                && !matches!(
                    *w,
                    "is" | "at"
                        | "do"
                        | "my"
                        | "in"
                        | "the"
                        | "it"
                        | "how"
                        | "can"
                        | "to"
                        | "and"
                        | "of"
                        | "what"
                        | "you"
                        | "your"
                        | "for"
                        | "are"
                        | "where"
                        | "when"
                        | "does"
                        | "about"
                        | "me"
                        | "please"
                )
        })
        .map(|w| {
            match w {
                "ships" | "ship" | "shipping" | "deliver" | "delivery" => "shipping",
                "return" | "refund" | "returns" | "refunds" => "returns",
                "price" | "prices" | "cost" | "pricing" => "price",
                "open" | "hours" | "closing" => "hours",
                _ => w,
            }
            .to_owned()
        })
        .collect()
}

pub fn best(query: &str, docs: &[(String, String)]) -> Option<(String, String, i32)> {
    let q = terms(query);
    if q.is_empty() {
        return None;
    }
    docs.iter()
        .flat_map(|(title, body)| body.lines().map(move |l| (title, l.trim())))
        .filter_map(|(title, line)| {
            let words = terms(line);
            let hits = words.intersection(&q).count();
            let score = 100 * hits / q.len();
            if score < 45 || line.is_empty() {
                return None;
            }
            Some((
                title.clone(),
                line.chars().take(1600).collect(),
                score as i32,
            ))
        })
        .max_by_key(|r| r.2)
}

#[test]
fn matches_and_abstains() {
    let docs = vec![(
        "Help".into(),
        "Shipping takes five days.\nReturns are free.".into(),
    )];
    assert_eq!(
        best("Do you deliver?", &docs).unwrap().1,
        "Shipping takes five days."
    );
    assert!(best("Warranty?", &docs).is_none());
    assert!(best("?", &docs).is_none());
}

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

type Docs = Vec<(String, String)>;
struct Index {
    docs: Docs,
    lines: Vec<(usize, String)>,
    postings: HashMap<String, Vec<usize>>,
}

impl Index {
    fn build(docs: &Docs) -> Self {
        let mut postings: HashMap<String, Vec<usize>> = HashMap::new();
        let mut lines = Vec::new();
        for (doc, (_, body)) in docs.iter().enumerate() {
            for line in body.lines().map(str::trim).filter(|s| !s.is_empty()) {
                for term in terms(line) {
                    postings.entry(term).or_default().push(lines.len());
                }
                lines.push((doc, line.chars().take(1600).collect()));
            }
        }
        Self {
            docs: docs.clone(),
            lines,
            postings,
        }
    }

    fn find(&self, query: &str) -> Option<(String, String, i32)> {
        let words = terms(query);
        if words.is_empty() {
            return None;
        }
        let mut counts = vec![0usize; self.lines.len()];
        for word in &words {
            if let Some(rows) = self.postings.get(word) {
                for &row in rows {
                    counts[row] += 1;
                }
            }
        }
        // A later line wins ties, matching the original full scan.
        let (row, score) = counts
            .into_iter()
            .map(|n| 100 * n / words.len())
            .enumerate()
            .max_by_key(|x| x.1)?;
        if score < 45 {
            return None;
        }
        let (doc, line) = &self.lines[row];
        Some((self.docs[*doc].0.clone(), line.clone(), score as i32))
    }
}

static INDEXES: LazyLock<Mutex<HashMap<String, Arc<Index>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn lookup(bot: &str, query: &str, docs: &Docs) -> Option<(String, String, i32)> {
    if docs.iter().map(|d| d.1.len()).sum::<usize>() > 200_000 {
        return best(query, docs);
    }
    let cached = INDEXES.lock().unwrap().get(bot).cloned();
    if let Some(index) = cached {
        if index.docs == *docs {
            return index.find(query);
        }
    }
    let index = Arc::new(Index::build(docs));
    let mut cache = INDEXES.lock().unwrap();
    if cache.len() >= 8 {
        cache.clear();
    }
    cache.insert(bot.to_owned(), index.clone());
    drop(cache);
    index.find(query)
}

#[test]
fn edits_and_tenant_isolation() {
    for (bot, line) in [
        ("a", "Shipping takes five days."),
        ("b", "Shipping takes nine days."),
        ("a", "Shipping takes two days."),
    ] {
        let docs = vec![("Help".to_owned(), line.to_owned())];
        assert_eq!(lookup(bot, "Ship?", &docs).unwrap().1, line);
        assert_eq!(lookup(bot, "Warranty?", &docs), None);
    }
}

#[test]
#[ignore]
fn benchmark_lookup() {
    use std::time::Instant;
    let lines = (0..1000)
        .map(|i| format!("Item {i} ships in {} days.", i % 7 + 1))
        .collect::<Vec<_>>();
    let docs = vec![("Catalog".to_owned(), lines.join("\n"))];
    let questions = (100..400).map(|i| format!("Ship item {i}?"));
    let start = Instant::now();
    let baseline: Vec<_> = questions.clone().map(|q| best(&q, &docs)).collect();
    let scan = start.elapsed();
    let start = Instant::now();
    let indexed: Vec<_> = questions.map(|q| lookup("bench", &q, &docs)).collect();
    let elapsed = start.elapsed();
    assert_eq!(baseline, indexed);
    println!("300 queries / 1000 lines. Scan {scan:?}, indexed {elapsed:?}");
    let speedup = scan.as_secs_f64() / elapsed.as_secs_f64();
    println!("Lookup speedup {speedup:.2}x");
}
