//! Fast linear-time secret redactor and token/subsequence context & history scorer.

use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

fn secret_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)gsk_[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{30,}|\bsk-[A-Za-z0-9_-]{20,}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|xox[baprs]-[A-Za-z0-9-]{10,}|AKIA[0-9A-Z]{16}|eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+|bearer\s+[A-Za-z0-9._~+/-]{12,}|(\b[A-Za-z0-9_]*(?:API_?KEY|TOKEN|SECRET|PASSWORD)[A-Za-z0-9_]*\s*[=:]\s*)\S+",
        )
        .expect("secret regex must compile")
    })
}

/// Replace API keys, JWTs, Bearer tokens, and `KEY=value` credentials with `[redacted]`.
pub fn redact_secrets(text: &str) -> String {
    let re = secret_regex();
    re.replace_all(text, |caps: &regex::Captures<'_>| {
        if let Some(prefix) = caps.get(1) {
            format!("{}[redacted]", prefix.as_str())
        } else {
            "[redacted]".to_string()
        }
    })
    .into_owned()
}

fn tokenize_lower(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Score candidate file names or history entries against a natural-language user query.
/// Returns up to `top_k` `(original_index, score)` pairs sorted by descending score, then index.
pub fn score_context_items(query: &str, items: &[String], top_k: usize) -> Vec<(usize, f64)> {
    if top_k == 0 || items.is_empty() {
        return Vec::new();
    }
    let q_tokens: Vec<String> = tokenize_lower(query);
    if q_tokens.is_empty() {
        return items.iter().enumerate().take(top_k).map(|(i, _)| (i, 0.0)).collect();
    }
    let q_set: HashSet<&str> = q_tokens.iter().map(String::as_str).collect();
    let q_lower = query.to_lowercase();

    let mut scored: Vec<(usize, f64)> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let item_lower = item.to_lowercase();
            let item_tokens = tokenize_lower(item);
            let mut score = 0.0f64;
            if q_lower.len() >= 3 && item_lower.contains(&q_lower) {
                score += 6.0;
            }
            for tok in &item_tokens {
                if q_set.contains(tok.as_str()) {
                    score += 3.0;
                } else if q_tokens.iter().any(|qt| {
                    qt.len() >= 3
                        && (tok.starts_with(qt.as_str()) || qt.starts_with(tok.as_str()))
                }) {
                    score += 1.5;
                }
            }
            let denom = 1.0 + (item_tokens.len() as f64) * 0.1;
            (idx, score / denom)
        })
        .collect();

    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    scored.truncate(top_k);
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redact_secrets_parity() {
        let tok = format!("{}{}", "gsk_", "a1B2c3D4e5F6g7H8i9J0k1L2");
        let s = format!("GROQ_API_KEY={tok} Authorization: Bearer abcdefghijklmnop");
        let red = redact_secrets(&s);
        assert!(!red.contains(&tok));
        assert!(!red.contains("abcdefghijklmnop"));
        assert!(red.contains("GROQ_API_KEY=[redacted]"));
        assert!(red.contains("[redacted]"));
    }

    #[test]
    fn test_score_context_items() {
        let items = vec![
            "notes.txt".to_string(),
            "Current Resume".to_string(),
            "old_photos".to_string(),
        ];
        let ranked = score_context_items("open the resume folder", &items, 2);
        assert_eq!(ranked[0].0, 1);
        assert!(ranked[0].1 > ranked[1].1);
    }

    #[test]
    fn test_score_context_empty_query_and_tiebreak() {
        let items = vec!["a.txt".to_string(), "b.txt".to_string(), "c.txt".to_string()];
        let ranked = score_context_items("!!!", &items, 2);
        assert_eq!(ranked, vec![(0, 0.0), (1, 0.0)]);
    }
}
