//! Search request — Windows port of `StationRequest` (src/api/station_request.rs).
//! Serialized as a query string exactly like the Linux version.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StationRequest {
    pub name: Option<String>,
    pub name_exact: Option<bool>,
    pub country: Option<String>,
    pub country_exact: Option<bool>,
    pub countrycode: Option<String>,
    pub state: Option<String>,
    pub state_exact: Option<bool>,
    pub language: Option<String>,
    pub language_exact: Option<bool>,
    pub tag: Option<String>,
    pub tag_exact: Option<bool>,
    pub bitrate_min: Option<u32>,
    pub bitrate_max: Option<u32>,
    pub has_geo_info: Option<bool>,
    pub has_extended_info: Option<bool>,
    pub is_https: Option<bool>,
    pub order: Option<String>,
    pub reverse: Option<bool>,
    pub offset: Option<u32>,
    pub limit: Option<u32>,
    pub hidebroken: Option<bool>,
}

impl StationRequest {
    pub fn search_for_name(name: Option<String>, limit: u32) -> Self {
        Self {
            name,
            limit: Some(limit),
            order: Some(String::from("votes")),
            reverse: Some(true),
            ..Default::default()
        }
    }

    pub fn url_encode(&self) -> String {
        // Manual form-urlencoding of the query string.
        let json = serde_json::to_value(self).unwrap_or(serde_json::Value::Null);
        let mut pairs: Vec<String> = Vec::new();
        collect_pairs("", &json, &mut pairs);
        pairs.join("&")
    }
}

fn collect_pairs(prefix: &str, value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                collect_pairs(&key, v, out);
            }
        }
        serde_json::Value::Null => {}
        other => {
            let val = match other {
                serde_json::Value::Bool(b) => b.to_string(),
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::String(s) => encode(s),
                _ => return,
            };
            out.push(format!("{}={}", encode(prefix), val));
        }
    }
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
