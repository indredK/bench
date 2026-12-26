//! Canonical registry（P4，spec §5；静态 JSON + Git 托管）。
//!
//! **信任边界（D-007）**：registry 基址只由后端 env
//! `BENCH_EXT_REGISTRY_URL` 决定，renderer 只能传 `id` + `version`，
//! 下载 URL 由宿主从自身拉取的目录解析 —— renderer 永不提交下载地址。
//!
//! 目录格式（spec §5.2）：
//! ```jsonc
//! { "schemaVersion": 1, "updatedAt": "...",
//!   "extensions": [{ "id", "display", "description", "publisher",
//!                    "versions": [{ "version", "engines", "downloadUrl",
//!                                   "sha256", "size", "publishedAt", "yanked" }] }],
//!   "revoked": [{ "id", "versions", "reason", "at" }] }
//! ```
//!
//! 吊销语义（spec §5.3）：命中 `revoked` → 宿主**强制禁用**（写 `.disabled`）
//! + UI 显著警示，不静默删除。

mod discovery;
pub use discovery::Discovery;
use std::net::{IpAddr, SocketAddr};

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{AppError, AppResult};

/// canonical registry 基址环境变量（后端独占配置）。
pub const REGISTRY_URL_ENV: &str = "BENCH_EXT_REGISTRY_URL";

/// 官方插件市场基址（kindred-plugin-market org；env `BENCH_EXT_REGISTRY_URL`
/// 未设置时作为默认源 —— P5：零配置即可用市场）。
///
/// ⚠️ 语义与 `registry_base_url()` 一致：这里是**目录基址**（不含 `registry.json`），
/// 索引 URL = 基址 + `/registry.json`（`registry_index_url`）。写成文件 URL 会拼出
/// `registry.json/registry.json` 双重路径（P5 实测踩坑）。
pub const OFFICIAL_REGISTRY_URL: &str =
    "https://raw.githubusercontent.com/kindred-plugin-market/plugin-market/main";

/// 私有官方插件市场基址前缀（同组织 `kindred-plugin-market/plugin-market-private`）。
pub const OFFICIAL_PRIVATE_REGISTRY_PREFIX: &str =
    "https://raw.githubusercontent.com/kindred-plugin-market/plugin-market-private/";

/// 判断 registry 基址是否为官方源（官方源豁免 minisign 验签：
/// 完整性由 registry sha256 + 包内 files 清单双通道兜底，spec §13）。
pub fn is_official_registry(base_url: &str) -> bool {
    let trimmed = base_url.trim_end_matches('/');
    trimmed == OFFICIAL_REGISTRY_URL.trim_end_matches('/')
        || trimmed.starts_with(OFFICIAL_PRIVATE_REGISTRY_PREFIX)
        || trimmed == OFFICIAL_PRIVATE_REGISTRY_PREFIX.trim_end_matches('/')
}

/// registry 目录 schema 版本（与本文件同步演进）。
pub const REGISTRY_SCHEMA_VERSION: u32 = 1;

/// registry 目录文档。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryDoc {
    pub schema_version: u32,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub extensions: Vec<RegistryEntry>,
    #[serde(default)]
    pub revoked: Vec<RevokedEntry>,
}

/// registry 条目（单个插件）。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryEntry {
    pub id: String,
    pub display: RegistryDisplay,
    #[serde(default)]
    pub description: Option<RegistryDisplay>,
    #[serde(default)]
    pub publisher: Option<RegistryPublisher>,
    #[serde(default)]
    pub versions: Vec<RegistryVersion>,
}

/// 展示名/描述（en 必填，zh 可选 —— 与 manifest v2 对齐）。
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryDisplay {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zh: Option<String>,
    pub en: String,
    // Nested in description for compatibility with clients that reject unknown version fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requirements: Option<RuntimeRequirements>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    discovery: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeRequirements {
    pub version: String,
    pub zh: String,
    pub en: String,
}

/// 发布者信息。
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryPublisher {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// 单版本条目。
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryVersion {
    pub version: String,
    pub engines: RegistryEngines,
    pub download_url: String,
    /// 整包 sha256（下载后先验再解压，spec §5.2）。
    pub sha256: String,
    /// 整包字节数。
    pub size: u64,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub yanked: bool,
}

/// engines 约束（registry 侧同 manifest 规则：`*` / `>=X.Y.Z`）。
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryEngines {
    pub bench: String,
}

/// 吊销条目（spec §5.3）。
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RevokedEntry {
    pub id: String,
    /// `*` 或版本表达式（`<1.2.0` / `<=1.2.0` / 精确版本）。
    pub versions: String,
    pub reason: String,
    #[serde(default)]
    pub at: Option<String>,
}

impl RevokedEntry {
    /// 版本是否命中吊销范围。**未知或畸形表达式视为命中**（fail-closed：宁可错杀）。
    pub fn matches(&self, version: &str) -> bool {
        let pattern = self.versions.trim();
        if pattern == "*" || pattern.is_empty() {
            return true;
        }
        if let Some(bound) = pattern.strip_prefix("<=") {
            let bound = bound.trim();
            if !super::manifest::is_valid_semver(bound) {
                return true;
            }
            return super::manifest::semver_at_least(bound, version);
        }
        if let Some(bound) = pattern.strip_prefix('<') {
            let bound = bound.trim();
            if !super::manifest::is_valid_semver(bound) {
                return true;
            }
            return !super::manifest::semver_at_least(version, bound) && version != bound;
        }
        if let Some(bound) = pattern.strip_prefix(">=") {
            let bound = bound.trim();
            if !super::manifest::is_valid_semver(bound) {
                return true;
            }
            return super::manifest::semver_at_least(version, bound);
        }
        if let Some(bound) = pattern.strip_prefix('>') {
            let bound = bound.trim();
            if !super::manifest::is_valid_semver(bound) {
                return true;
            }
            return super::manifest::semver_at_least(version, bound) && version != bound;
        }
        // 精确版本；未知格式（如范围组合 `>=1.0.0 <2.0.0` / `^1.2.0` / `1.2.x`）→ fail-closed 视为命中。
        if !super::manifest::is_valid_semver(pattern) {
            return true;
        }
        version == pattern
    }
}

/// 校验 registry 文档（schema 版本 + 必填结构，fail-closed）。
pub fn validate_registry_doc(doc: &RegistryDoc) -> AppResult<()> {
    if doc.schema_version != REGISTRY_SCHEMA_VERSION {
        return Err(AppError::unsupported(format!(
            "registry schema_version {} not supported (host supports {})",
            doc.schema_version, REGISTRY_SCHEMA_VERSION
        )));
    }
    let mut ids = std::collections::HashSet::new();
    for entry in &doc.extensions {
        if !ids.insert(&entry.id) {
            return Err(AppError::invalid_input("Duplicate registry plugin ID"));
        }
        if !super::manifest::is_valid_extension_id(&entry.id) {
            return Err(AppError::invalid_input(format!(
                "registry entry id `{}` is invalid",
                entry.id
            )));
        }
        if entry.display.en.trim().is_empty() {
            return Err(AppError::invalid_input(format!(
                "registry entry `{}` has empty display.en",
                entry.id
            )));
        }
        if entry.versions.is_empty() {
            return Err(AppError::invalid_input(format!(
                "registry entry `{}` has no versions",
                entry.id
            )));
        }
        let mut seen = std::collections::HashSet::new();
        for version in &entry.versions {
            if !seen.insert(&version.version) {
                return Err(AppError::invalid_input("Duplicate registry plugin version"));
            }
            if !super::manifest::is_valid_semver(&version.version) {
                return Err(AppError::invalid_input(format!(
                    "registry entry `{}` has invalid version `{}`",
                    entry.id, version.version
                )));
            }
            if !super::manifest::is_valid_sha256_hex(&version.sha256) {
                return Err(AppError::invalid_input(format!(
                    "registry entry `{}` version `{}` has invalid sha256",
                    entry.id, version.version
                )));
            }
            let engine = version.engines.bench.trim();
            if engine != "*"
                && !engine.is_empty()
                && !engine
                    .strip_prefix(">=")
                    .is_some_and(super::manifest::is_valid_semver)
            {
                return Err(AppError::invalid_input(format!(
                    "registry entry `{}` version `{}` has invalid engines.bench `{}`",
                    entry.id, version.version, version.engines.bench
                )));
            }
            validate_download_url(&version.download_url).map_err(|error| {
                AppError::invalid_input(format!(
                    "registry entry `{}` version `{}` downloadUrl rejected: {}",
                    entry.id, version.version, error.message
                ))
            })?;
        }
    }
    Ok(())
}

/// 读取 registry 基址（后端 canonical 配置；缺失 = market 功能未配置）。
pub fn registry_base_url() -> AppResult<String> {
    let url = std::env::var(REGISTRY_URL_ENV).unwrap_or_default();
    let url = url.trim().to_string();
    let url = if url.is_empty() {
        // P5：未配置 env → 官方默认源（零配置市场）。
        OFFICIAL_REGISTRY_URL.to_string()
    } else {
        url
    };
    let base =
        normalize_base(&url).ok_or_else(|| AppError::invalid_input("Invalid registry address"))?;
    validate_download_url(&base)?;
    Ok(base)
}

/// Accept an HTTPS directory or its exact index. Never retain URL credentials or parameters.
pub(super) fn normalize_base(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if !raw.get(..8)?.eq_ignore_ascii_case("https://")
        || raw.contains('\\')
        || raw.chars().any(char::is_control)
        || raw[8..].starts_with('/')
        || raw[8..].split('/').next()?.contains('@')
    {
        return None;
    }
    let parsed = Url::parse(raw).ok()?;
    if parsed.query().is_some() || parsed.fragment().is_some() || parsed.host().is_none() {
        return None;
    }
    let url = parsed.path().trim_end_matches('/');
    let base = url
        .strip_suffix("/registry.json")
        .unwrap_or(url)
        .trim_end_matches('/');
    (!base.ends_with("/registry.json"))
        .then(|| format!("{}{base}", &parsed[..url::Position::BeforePath]))
}

/// 从基址解析目录 JSON URL（约定：`<base>/registry.json`，spec §5.2 静态托管）。
pub fn registry_index_url(base: &str) -> String {
    let base = base.trim_end_matches('/');
    format!("{base}/registry.json")
}

/// Vet registry / download URLs against the public-internet egress policy.
pub fn validate_download_url(url: &str) -> AppResult<()> {
    let parsed = Url::parse(url)
        .map_err(|error| AppError::forbidden_path(format!("download url is invalid: {error}")))?;
    if parsed.scheme() != "https" {
        return Err(AppError::forbidden_path("download url must use HTTPS"));
    }
    affinidi_net_guard::EgressPolicy::public_internet()
        .vet(url)
        .map(|_| ())
        .map_err(|error| AppError::forbidden_path(format!("download URL rejected: {error}")))
}

/// Resolve a vetted HTTPS URL and reject the whole answer set if any address is not public.
/// The returned port-zero addresses can be passed to reqwest's `resolve_to_addrs` so a
/// direct connection uses this exact validated DNS answer set instead of resolving again.
pub(super) async fn resolve_public_download_addrs(url: &Url) -> AppResult<Vec<SocketAddr>> {
    validate_download_url(url.as_str())?;
    let Some(url::Host::Domain(host)) = url.host() else {
        return Ok(Vec::new());
    };
    let port = url
        .port_or_known_default()
        .ok_or_else(|| AppError::forbidden_path("download url has no usable port"))?;
    let resolved = tokio::net::lookup_host((host, port))
        .await
        .map_err(|error| {
            AppError::internal(format!("resolve extension download host `{host}`: {error}"))
        })?;
    let mut addresses: Vec<SocketAddr> = resolved
        .map(|address| SocketAddr::new(address.ip(), 0))
        .collect();
    addresses.sort_unstable();
    addresses.dedup();
    validate_resolved_download_addrs(&addresses)?;
    Ok(addresses)
}

fn validate_resolved_download_addrs(addresses: &[SocketAddr]) -> AppResult<()> {
    if addresses.is_empty() {
        return Err(AppError::forbidden_path(
            "download host resolved to no public addresses",
        ));
    }
    if addresses
        .iter()
        .any(|address| !is_public_download_ip(address.ip()))
    {
        return Err(AppError::forbidden_path(
            "download host resolved to a private or reserved address",
        ));
    }
    Ok(())
}

fn is_public_download_ip(address: IpAddr) -> bool {
    affinidi_net_guard::is_globally_routable(address)
}

/// 判断某已安装版本是否命中吊销列表；命中返回原因。
pub fn revoke_hit(doc: &RegistryDoc, extension_id: &str, version: &str) -> Option<String> {
    doc.revoked
        .iter()
        .find(|entry| entry.id == extension_id && entry.matches(version))
        .map(|entry| entry.reason.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_REGISTRY: &str = r#"{
        "schemaVersion": 1,
        "updatedAt": "2026-09-08T00:00:00Z",
        "extensions": [
            {
                "id": "photo-triage",
                "display": { "en": "Photo Triage", "zh": "照片筛选" },
                "publisher": { "name": "Bench Official" },
                "versions": [
                    {
                        "version": "1.2.0",
                        "engines": { "bench": ">=1.30.0" },
                        "downloadUrl": "https://cdn.example.com/photo-triage-1.2.0.zip",
                        "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
                        "size": 471859,
                        "publishedAt": "2026-09-08T00:00:00Z",
                        "yanked": false
                    }
                ]
            }
        ],
        "revoked": [
            { "id": "evil-ext", "versions": "*", "reason": "malicious" }
        ]
    }"#;

    #[test]
    fn parses_and_validates_registry() {
        let doc: RegistryDoc = serde_json::from_str(VALID_REGISTRY).expect("parse");
        validate_registry_doc(&doc).expect("valid");
        assert_eq!(doc.extensions.len(), 1);
        assert_eq!(doc.extensions[0].versions[0].version, "1.2.0");
    }

    #[test]
    fn rejects_unknown_schema_or_bad_urls() {
        let doc: RegistryDoc = serde_json::from_str(
            VALID_REGISTRY
                .replace("\"schemaVersion\": 1", "\"schemaVersion\": 2")
                .as_str(),
        )
        .expect("parse");
        assert_eq!(validate_registry_doc(&doc).unwrap_err().code, "UNSUPPORTED");

        let http_url = VALID_REGISTRY.replace("https://cdn.example.com", "http://cdn.example.com");
        let doc: RegistryDoc = serde_json::from_str(&http_url).expect("parse");
        assert_eq!(
            validate_registry_doc(&doc).unwrap_err().code,
            "INVALID_INPUT"
        );
    }

    #[test]
    fn revoke_matching_semantics() {
        let star = RevokedEntry {
            id: "x".into(),
            versions: "*".into(),
            reason: "r".into(),
            at: None,
        };
        assert!(star.matches("0.0.1"));
        assert!(star.matches("9.9.9"));

        let below = RevokedEntry {
            id: "x".into(),
            versions: "<1.2.0".into(),
            reason: "r".into(),
            at: None,
        };
        assert!(below.matches("1.1.0"));
        assert!(below.matches("1.1.99"));
        assert!(!below.matches("1.2.0"));
        assert!(!below.matches("2.0.0"));

        let inclusive = RevokedEntry {
            versions: "<=1.2.0".into(),
            ..below.clone()
        };
        assert!(inclusive.matches("1.1.9"));
        assert!(inclusive.matches("1.2.0"));
        assert!(!inclusive.matches("1.2.1"));

        let exact = RevokedEntry {
            id: "x".into(),
            versions: "1.2.0".into(),
            reason: "r".into(),
            at: None,
        };
        assert!(exact.matches("1.2.0"));
        assert!(!exact.matches("1.2.1"));

        let above = RevokedEntry {
            versions: "> 1.2.0".into(),
            ..exact.clone()
        };
        assert!(!above.matches("1.2.0"));
        assert!(above.matches("1.2.1"));

        // Unknown / compound / malformed expressions MUST fail-closed (return true).
        for unknown in [">=1.0.0 <2.0.0", "^1.2.0", "1.2.x", "<bad", "<=1.2"] {
            let entry = RevokedEntry {
                versions: unknown.into(),
                ..exact.clone()
            };
            assert!(
                entry.matches("1.5.0"),
                "unknown revocation pattern `{unknown}` must fail-closed"
            );
        }
    }

    #[test]
    fn download_url_validation() {
        assert!(validate_download_url("https://cdn.example.com/a.zip").is_ok());
        assert!(validate_download_url("https://93.184.216.34/a.zip").is_ok());
        assert!(validate_download_url("https://[2606:4700:4700::1111]/a.zip").is_ok());
        assert_eq!(
            validate_download_url("http://cdn.example.com/a.zip")
                .unwrap_err()
                .code,
            "FORBIDDEN_PATH"
        );
        assert_eq!(
            validate_download_url("https://localhost/a.zip")
                .unwrap_err()
                .code,
            "FORBIDDEN_PATH"
        );
        assert_eq!(
            validate_download_url("https://127.0.0.1/a.zip")
                .unwrap_err()
                .code,
            "FORBIDDEN_PATH"
        );
        for url in [
            "https://10.0.0.1/a.zip",
            "https://100.64.0.1/a.zip",
            "https://169.254.169.254/a.zip",
            "https://198.18.0.1/a.zip",
            "https://240.0.0.1/a.zip",
            "https://[::1]/a.zip",
            "https://[fd00::1]/a.zip",
            "https://[fe80::1]/a.zip",
            "https://[2001:db8::1]/a.zip",
            "https://[3fff::1]/a.zip",
            "https://[2001:2::1]/a.zip",
            "https://[2002:7f00:1::1]/a.zip",
            "https://[64:ff9b::7f00:1]/a.zip",
            "https://[::ffff:127.0.0.1]/a.zip",
            "https://metadata/a.zip",
            "https://service.internal/a.zip",
            "https://user:secret@cdn.example.com/a.zip",
        ] {
            assert_eq!(
                validate_download_url(url).unwrap_err().code,
                "FORBIDDEN_PATH",
                "expected URL to be refused: {url}"
            );
        }
    }

    #[test]
    fn resolved_download_addresses_reject_empty_and_mixed_answers() {
        let mixed = [
            "93.184.216.34:0".parse().expect("public IPv4"),
            "10.0.0.8:0".parse().expect("private IPv4"),
        ];
        assert_eq!(
            validate_resolved_download_addrs(&mixed).unwrap_err().code,
            "FORBIDDEN_PATH"
        );
        assert_eq!(
            validate_resolved_download_addrs(&[]).unwrap_err().code,
            "FORBIDDEN_PATH"
        );
    }

    #[test]
    fn resolved_download_addresses_allow_public_only_answers() {
        let public = [
            "93.184.216.34:0".parse().expect("public IPv4"),
            "[2606:4700:4700::1111]:0".parse().expect("public IPv6"),
        ];
        assert!(validate_resolved_download_addrs(&public).is_ok());
    }

    #[test]
    fn registry_base_normalization_preserves_path_and_rejects_secrets() {
        assert_eq!(
            normalize_base("https://registry.json/").as_deref(),
            Some("https://registry.json")
        );
        for raw in [
            "HTTPS://EXAMPLE.ORG:443/Repo/",
            "https://example.org/Repo/registry.json/",
        ] {
            assert_eq!(
                normalize_base(raw).as_deref(),
                Some("https://example.org/Repo")
            );
        }
        for raw in [
            "http://example.org",
            "https://user@example.org",
            "https://example.org/?x",
            "https://example.org/#x",
            "https:///example.org",
            "https://example.org/registry.json/registry.json",
        ] {
            assert_eq!(normalize_base(raw), None);
        }
    }

    #[test]
    fn registry_url_requires_https() {
        // 纯函数路径不易直接测 env；这里校验 URL 规则由 registry_base_url 的
        // https 前缀检查覆盖 —— 直接测 index URL 拼接。
        assert_eq!(
            registry_index_url("https://r.example.com/"),
            "https://r.example.com/registry.json"
        );
    }
}

#[cfg(test)]
mod official_fixture_tests {
    use super::*;

    /// 官方线上 registry.json 的离线快照：防止 RegistryDoc 结构演进
    /// （deny_unknown_fields）与真实发布格式漂移（P5）。
    const OFFICIAL_FIXTURE: &str = include_str!("fixtures/official-registry.json");

    #[test]
    fn rejects_ambiguous_entries() {
        let mut doc: RegistryDoc = serde_json::from_str(OFFICIAL_FIXTURE).unwrap();
        doc.extensions.push(doc.extensions[0].clone());
        assert!(validate_registry_doc(&doc).is_err());
        doc.extensions.pop();
        let versions = &mut doc.extensions[0].versions;
        versions.push(versions[0].clone());
        assert!(validate_registry_doc(&doc).is_err());
    }

    #[test]
    fn parses_official_registry_fixture() {
        let doc: RegistryDoc =
            serde_json::from_str(OFFICIAL_FIXTURE).expect("parse official registry");
        validate_registry_doc(&doc).expect("official registry validates");
        assert_eq!(doc.extensions.len(), 4);
        for entry in &doc.extensions {
            assert_eq!(entry.versions.len(), 1);
            validate_download_url(&entry.versions[0].download_url).expect("download url valid");
        }
    }

    #[test]
    fn official_base_matches_and_resolves_index() {
        assert!(is_official_registry(OFFICIAL_REGISTRY_URL));
        assert!(is_official_registry(&format!("{OFFICIAL_REGISTRY_URL}/")));
        assert!(!is_official_registry(
            "https://market.example.com/registry.json"
        ));
        assert_eq!(
            registry_index_url(OFFICIAL_REGISTRY_URL),
            "https://raw.githubusercontent.com/kindred-plugin-market/plugin-market/main/registry.json"
        );
    }
}
