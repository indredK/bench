//! Optional presentation metadata. Never authorizes an install or broadens manifest support.
use super::RegistryEntry;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Discovery {
    pub version: String,
    #[serde(skip_serializing)]
    sha256: String,
    pub platforms: Vec<String>,
    pub aliases: Vec<String>,
    pub tags: Vec<String>,
    pub categories: Vec<String>,
}

impl Discovery {
    pub fn excludes_host(&self, version: &str) -> bool {
        self.version == version
            && !self
                .platforms
                .iter()
                .any(|p| p == super::super::manifest::host_platform())
    }
}

fn valid_labels(values: &[String]) -> bool {
    let mut seen = HashSet::new();
    values.len() <= 16 && values.iter().all(|value| {
        !value.is_empty()
            && value.trim() == value
            && value.chars().count() <= 64
            && !value.chars().any(|c| c.is_control() || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
            && seen.insert(value.to_lowercase())
    })
}

impl RegistryEntry {
    pub fn discovery(&self) -> Option<Discovery> {
        let value = self.description.as_ref()?.discovery.as_ref()?;
        let data = Discovery::deserialize(value).ok()?;
        if !self
            .versions
            .iter()
            .any(|v| !v.yanked && v.version == data.version && v.sha256 == data.sha256)
            || data.platforms.is_empty()
            || data.platforms.len() > 2
            || data
                .platforms
                .iter()
                .any(|p| !matches!(p.as_str(), "macos" | "windows"))
            || data.platforms.windows(2).any(|p| p[0] == p[1])
            || ![&data.aliases, &data.tags, &data.categories]
                .into_iter()
                .all(|values| valid_labels(values))
        {
            return None;
        }
        Some(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stale_or_malformed_search_fields_do_not_hide_a_legacy_entry() {
        let digest = "a".repeat(64);
        let mut raw = json!({
            "id":"notes","display":{"en":"Notes"},
            "description":{"en":"Local","discovery":{
                "version":"1.0.0","sha256":digest,"platforms":["macos"],
                "aliases":["笔记"],"tags":["local"],"categories":["Tools"]
            }},
            "versions":[{"version":"1.0.0","sha256":digest,"size":7,"engines":{"bench":"*"},
                "downloadUrl":"https://example.org/archive.zip"}]
        });
        let parse = |value| {
            serde_json::from_value::<RegistryEntry>(value)
                .unwrap()
                .discovery()
        };
        assert_eq!(parse(raw.clone()).unwrap().aliases, ["笔记"]);
        for (field, invalid) in [
            ("version", json!("1.1.0")),
            ("sha256", json!("b".repeat(64))),
            ("platforms", json!(["unknown"])),
            ("aliases", json!(["x", "X"])),
            ("tags", json!(["a\nb"])),
            ("categories", json!(["a".repeat(65)])),
        ] {
            let mut candidate = raw.clone();
            candidate["description"]["discovery"][field] = invalid;
            assert!(parse(candidate).is_none());
        }
        raw["versions"][0]["yanked"] = json!(true);
        assert!(parse(raw).is_none());
    }
}
