//! Advanced online features: RSS/Atom news feeds, market/crypto quotes, website/API health
//! monitoring, custom JSON metric widgets, and GitHub activity summaries.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Type of user-configured online widget feed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedKind {
    #[default]
    Rss,
    StatusPing,
    JsonMetric,
    Crypto,
}

/// A configurable online source displayed in the Online Hub widget or panel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlineSource {
    pub name: String,
    pub url: String,
    pub kind: FeedKind,
    /// RFC 6901 JSON Pointer for `FeedKind::JsonMetric` (e.g. `"/data/active"`).
    pub pointer: String,
    /// Optional unit suffix (e.g. `"$"`, `"ms"`, `"%"`).
    pub unit: String,
}

/// A single headline parsed from an RSS 2.0 or Atom XML feed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Headline {
    pub title: String,
    pub link: String,
    pub source: String,
    pub published: String,
}

/// Health & latency result for an online endpoint or website.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServicePing {
    pub name: String,
    pub url: String,
    pub ok: bool,
    pub status_code: u32,
    pub latency_ms: u32,
    pub checked_at: i64,
}

/// A live price quote for a cryptocurrency or market asset.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quote {
    pub id: String,
    pub symbol: String,
    pub price: f64,
    pub change_24h: Option<f64>,
    pub currency: String,
}

/// A custom numeric or text metric fetched from an HTTPS JSON endpoint.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MetricReading {
    pub name: String,
    pub value: String,
    pub unit: String,
    pub ok: bool,
}

/// Condensed GitHub contribution statistics computed from daily activity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GithubSummary {
    pub total: u32,
    pub today: u32,
    pub week: u32,
    pub current_streak: u32,
    pub best_streak: u32,
}

/// Aggregated online data ready for desktop widgets and panels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnlineData {
    pub headlines: Vec<Headline>,
    pub pings: Vec<ServicePing>,
    pub quotes: Vec<Quote>,
    pub metrics: Vec<MetricReading>,
    pub updated_at: i64,
}

/// Validates an HTTPS URL for external online fetches.
pub fn https_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    let rest = trimmed.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    (!host.is_empty() && host.contains('.') && !trimmed.contains(char::is_whitespace)).then(|| trimmed.to_string())
}

/// Returns true only for local loopback HTTP addresses (`127.0.0.1` or `localhost`) used by local
/// AI servers like Ollama (`:11434`) and LM Studio (`:1234`).
pub fn is_loopback_http(url: &str) -> bool {
    let Some(rest) = url.trim().strip_prefix("http://") else { return false };
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1"
}

/// Lightweight, zero-dependency parser for RSS 2.0 (`<item>`) and Atom (`<entry>`) feeds.
pub fn parse_rss_atom(xml: &str, source: &str, max: usize) -> Vec<Headline> {
    if max == 0 || xml.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    for block in blocks(xml, "item").into_iter().chain(blocks(xml, "entry")) {
        if out.len() >= max {
            break;
        }
        let title = tag_text(block, "title").map(clean_text).unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let link = tag_text(block, "link").map(clean_text).filter(|l| l.starts_with("http://") || l.starts_with("https://")).or_else(|| atom_href(block)).unwrap_or_default();
        let published = tag_text(block, "pubDate").or_else(|| tag_text(block, "updated")).or_else(|| tag_text(block, "published")).map(clean_text).unwrap_or_default();
        out.push(Headline { title, link, source: source.into(), published });
    }
    out
}

/// Parses CoinGecko `/api/v3/simple/price?ids=...&vs_currencies=usd&include_24hr_change=true`.
pub fn parse_coingecko_simple(json: &str, currency: &str) -> Vec<Quote> {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(json) else { return vec![] };
    let cur = currency.to_ascii_lowercase();
    let change_key = format!("{cur}_24h_change");
    let mut out = Vec::new();
    for (id, entry) in map {
        let Some(price) = entry.get(&cur).and_then(Value::as_f64).filter(|p| p.is_finite() && *p >= 0.0) else { continue };
        let change_24h = entry.get(&change_key).and_then(Value::as_f64).filter(|c| c.is_finite());
        let symbol = match id.as_str() {
            "bitcoin" => "BTC",
            "ethereum" => "ETH",
            "solana" => "SOL",
            "binancecoin" => "BNB",
            "ripple" => "XRP",
            "dogecoin" => "DOGE",
            "cardano" => "ADA",
            other => other,
        }
        .to_uppercase();
        out.push(Quote { id, symbol, price, change_24h, currency: cur.to_uppercase() });
    }
    out
}

/// Extracts a human-readable metric value from any HTTPS JSON payload via RFC 6901 JSON Pointer.
pub fn parse_json_metric(json: &str, pointer: &str, name: &str, unit: &str) -> Option<MetricReading> {
    let v: Value = serde_json::from_str(json).ok()?;
    let target = if pointer.is_empty() || pointer == "/" { &v } else { v.pointer(pointer)? };
    let value = match target {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                let f = n.as_f64().filter(|f| f.is_finite())?;
                format!("{f:.2}")
            }
        }
        Value::Bool(b) => if *b { "ON" } else { "OFF" }.into(),
        _ => return None,
    };
    (!value.is_empty()).then(|| MetricReading { name: name.into(), value, unit: unit.into(), ok: true })
}

/// Computes total contributions, weekly activity, and active/best streaks from GitHub daily data.
pub fn github_summary(days: &[(Date, u8, u32)], today: Date) -> GithubSummary {
    if days.is_empty() {
        return GithubSummary::default();
    }
    let mut total = 0u32;
    let mut today_count = 0u32;
    let mut week = 0u32;
    let mut best = 0u32;
    let mut run = 0u32;
    let week_start = today.add(-6);
    for &(d, _, count) in days {
        total = total.saturating_add(count);
        if d == today {
            today_count = count;
        }
        if d >= week_start && d <= today {
            week = week.saturating_add(count);
        }
        if count > 0 {
            run += 1;
            best = best.max(run);
        } else {
            run = 0;
        }
    }
    // Current streak counts backward from today (or yesterday if today has no commits yet).
    let mut current = 0u32;
    let mut check = today;
    if days.iter().find(|d| d.0 == today).is_some_and(|d| d.2 == 0) {
        check = today.add(-1);
    }
    loop {
        match days.iter().find(|d| d.0 == check) {
            Some(&(_, _, c)) if c > 0 => {
                current += 1;
                check = check.add(-1);
            }
            _ => break,
        }
    }
    GithubSummary { total, today: today_count, week, current_streak: current, best_streak: best }
}

/// Formats a market quote price compactly (`$94,210`, `$3,412.50`, `$0.0421`).
pub fn format_price(price: f64, currency: &str) -> String {
    let prefix = match currency {
        "USD" => "$",
        "EUR" => "€",
        "GBP" => "£",
        _ => "",
    };
    let num = if price >= 1000.0 {
        format!("{price:.0}")
    } else if price >= 1.0 {
        format!("{price:.2}")
    } else {
        format!("{price:.4}")
    };
    if prefix.is_empty() {
        format!("{num} {currency}")
    } else {
        format!("{prefix}{num}")
    }
}

fn blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after_open = &rest[start + open.len()..];
        let Some(gt) = after_open.find('>') else { break };
        // Reject prefix matches like `<items>` when searching for `<item>`.
        let next = after_open.as_bytes().first().copied().unwrap_or(0);
        if !matches!(next, b'>' | b' ' | b'\t' | b'\r' | b'\n') {
            rest = after_open;
            continue;
        }
        let body = &after_open[gt + 1..];
        let Some(end) = body.find(&close) else { break };
        out.push(&body[..end]);
        rest = &body[end + close.len()..];
    }
    out
}

fn tag_text<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    blocks(block, tag).into_iter().next()
}

fn atom_href(block: &str) -> Option<String> {
    let mut rest = block;
    while let Some(i) = rest.find("<link") {
        let after = &rest[i + 5..];
        let end = after.find('>')?;
        let attrs = &after[..end];
        for q in ["href=\"", "href='"] {
            if let Some(p) = attrs.find(q) {
                let tail = &attrs[p + q.len()..];
                let quote = q.as_bytes()[5] as char;
                if let Some(e) = tail.find(quote) {
                    let url = clean_text(&tail[..e]);
                    if url.starts_with("https://") || url.starts_with("http://") {
                        return Some(url);
                    }
                }
            }
        }
        rest = &after[end + 1..];
    }
    None
}

fn clean_text(raw: &str) -> String {
    let s = raw.trim();
    let s = s.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or(s);
    // Strip any embedded HTML tags.
    let mut plain = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => plain.push(ch),
            _ => {}
        }
    }
    plain.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rss_and_atom_feeds_cleanly() {
        let rss = r#"<rss><channel>
            <item><title><![CDATA[Rust 1.92 &amp; Smooth]]></title><link>https://example.com/1</link><pubDate>Fri, 01 Jan 2027</pubDate></item>
            <item><title>Second <b>Item</b></title><link>https://example.com/2</link></item>
        </channel></rss>"#;
        let items = parse_rss_atom(rss, "Tech", 5);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Rust 1.92 & Smooth");
        assert_eq!(items[0].link, "https://example.com/1");
        assert_eq!(items[1].title, "Second Item");

        let atom = r#"<feed><entry><title>Release v1.0</title><link rel="alternate" href="https://github.com/a/b/releases/1"/><updated>2027-01-01</updated></entry></feed>"#;
        let items = parse_rss_atom(atom, "GitHub", 5);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].link, "https://github.com/a/b/releases/1");
    }

    #[test]
    fn parses_crypto_quotes_and_json_metrics() {
        let q = parse_coingecko_simple(r#"{"bitcoin":{"usd":95200.5,"usd_24h_change":2.4},"ethereum":{"usd":3450.25,"usd_24h_change":-1.1}}"#, "usd");
        assert_eq!(q.len(), 2);
        let btc = q.iter().find(|x| x.symbol == "BTC").unwrap();
        assert_eq!(format_price(btc.price, &btc.currency), "$95200");

        let m = parse_json_metric(r#"{"stats":{"users":1420}}"#, "/stats/users", "Users", "").unwrap();
        assert_eq!(m.value, "1420");
    }

    #[test]
    fn computes_github_summary_and_streaks() {
        let today = Date::new(2027, 1, 10);
        let days = vec![(today.add(-4), 1, 2), (today.add(-3), 2, 5), (today.add(-2), 0, 0), (today.add(-1), 2, 4), (today, 3, 6)];
        let s = github_summary(&days, today);
        assert_eq!((s.total, s.today, s.week, s.current_streak, s.best_streak), (17, 6, 17, 2, 2));
    }

    #[test]
    fn validates_https_and_loopback_urls() {
        assert!(https_url("https://api.github.com/users/octocat").is_some());
        assert!(https_url("http://example.com").is_none());
        assert!(is_loopback_http("http://127.0.0.1:11434/api/tags"));
        assert!(is_loopback_http("http://localhost:1234/v1/models"));
        assert!(!is_loopback_http("http://192.168.1.10:11434/api/tags"));
    }
}
