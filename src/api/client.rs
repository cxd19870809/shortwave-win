//! Minimal asynchronous client for the community RadioBrowser catalogue.
//!
//! The configured lookup domain is tried first, then well-known community
//! mirrors. This keeps search usable when one volunteer server is slow.

use std::time::Duration;

use crate::models::StationMetadata;
use crate::station_request::StationRequest;

const USER_AGENT: &str = "Shortwave/0.1 (Windows; internet radio player)";
const FALLBACK_DOMAINS: [&str; 4] = [
    "https://all.api.radio-browser.info",
    "https://de1.api.radio-browser.info",
    "https://nl1.api.radio-browser.info",
    "https://at1.api.radio-browser.info",
];

fn normalise_domain(input: &str) -> Option<String> {
    let value = input.trim().trim_end_matches('/');
    if value.is_empty() {
        return None;
    }
    let with_scheme = if value.starts_with("https://") || value.starts_with("http://") {
        value.to_string()
    } else {
        format!("https://{value}")
    };
    let parsed = url::Url::parse(&with_scheme).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return None;
    }
    Some(with_scheme)
}

fn domains(configured: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(first) = normalise_domain(configured) {
        out.push(first);
    }
    for domain in FALLBACK_DOMAINS {
        if !out.iter().any(|item| item == domain) {
            out.push(domain.to_string());
        }
    }
    out
}

/// Search stations using the full `StationRequest` query. The catalogue is a
/// public community service, so only the GET search endpoint is used here.
pub async fn search_stations(
    configured_domain: &str,
    request: &StationRequest,
) -> Result<Vec<StationMetadata>, String> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(16))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|error| format!("无法初始化网络客户端：{error}"))?;
    let query = request.url_encode();
    let mut last_error = String::from("没有可用的 RadioBrowser 服务器");

    for domain in domains(configured_domain) {
        let url = format!("{domain}/json/stations/search?{query}");
        match client.get(&url).header("Accept", "application/json").send().await {
            Ok(response) if response.status().is_success() => {
                match response.json::<Vec<StationMetadata>>().await {
                    Ok(stations) => return Ok(stations),
                    Err(error) => last_error = format!("电台目录返回了无法识别的数据：{error}"),
                }
            }
            Ok(response) => {
                last_error = format!("电台目录暂时不可用（HTTP {}）", response.status().as_u16());
            }
            Err(error) => {
                last_error = if error.is_timeout() {
                    "连接电台目录超时".to_string()
                } else {
                    format!("无法连接电台目录：{error}")
                };
            }
        }
    }
    Err(last_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_domain_is_tried_first_and_deduplicated() {
        let list = domains("all.api.radio-browser.info");
        assert_eq!(list[0], "https://all.api.radio-browser.info");
        assert_eq!(list.len(), FALLBACK_DOMAINS.len());
        let custom = domains("https://radio.example.org/");
        assert_eq!(custom[0], "https://radio.example.org");
        assert!(domains("javascript:alert(1)").len() == FALLBACK_DOMAINS.len());
    }
}
