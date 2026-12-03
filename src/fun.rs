//! Гифки (Giphy) и случайные цитаты.

use anyhow::Result;
use serde::Deserialize;

const QUOTES: &str = include_str!("../data/quotes.txt");

/// Цитата: сначала из forismatic.com, а если он не ответил — из встроенного списка.
pub async fn random_quote(http: &reqwest::Client) -> String {
    match forismatic(http).await {
        Ok(Some(q)) => q,
        Ok(None) => local_quote(),
        Err(e) => {
            tracing::debug!("forismatic недоступен: {e:#}");
            local_quote()
        }
    }
}

async fn forismatic(http: &reqwest::Client) -> Result<Option<String>> {
    #[derive(Deserialize)]
    struct Quote {
        #[serde(rename = "quoteText")]
        text: String,
        #[serde(rename = "quoteAuthor", default)]
        author: String,
    }
    // forismatic иногда отдаёт JSON с кривым экранированием, поэтому парсим сами.
    let body = http
        .get("http://api.forismatic.com/api/1.0/")
        .query(&[("method", "getQuote"), ("format", "json"), ("lang", "ru")])
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let q: Quote = serde_json::from_str(&body.replace("\\'", "'"))?;
    let text = q.text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let author = q.author.trim();
    Ok(Some(if author.is_empty() {
        format!("«{text}»")
    } else {
        format!("«{text}» — {author}")
    }))
}

fn local_quotes() -> Vec<&'static str> {
    QUOTES
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

pub fn local_quote() -> String {
    let quotes = local_quotes();
    quotes[fastrand::usize(..quotes.len())].to_owned()
}

/// До `count` случайных разных гифок по тегу.
pub async fn giphy(
    http: &reqwest::Client,
    key: &str,
    tag: &str,
    count: usize,
) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Resp {
        data: Vec<Gif>,
    }
    #[derive(Deserialize)]
    struct Gif {
        url: String,
    }
    let resp: Resp = http
        .get("https://api.giphy.com/v1/gifs/search")
        .query(&[
            ("api_key", key),
            ("q", tag),
            ("limit", "25"),
            ("rating", "pg-13"),
            ("lang", "ru"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut urls: Vec<String> = resp.data.into_iter().map(|g| g.url).collect();
    fastrand::shuffle(&mut urls);
    urls.truncate(count);
    Ok(urls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_quotes_are_present() {
        assert!(local_quotes().len() >= 5);
        assert!(!local_quote().is_empty());
    }
}
