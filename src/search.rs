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
