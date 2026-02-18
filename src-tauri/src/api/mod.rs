pub mod client;
pub mod warmup;

use serde::{Deserialize, Deserializer, Serialize};
use std::path::PathBuf;

const DEFAULT_CN_BASE_ORIGIN: &str = "https://open.bigmodel.cn";
const DEFAULT_QUOTA_PATH: &str = "/api/monitor/usage/quota/limit";
const DEFAULT_CODING_CHAT_PATH: &str = "/api/coding/paas/v4/chat/completions";

pub(crate) fn truncate_response_for_log(response: &str) -> String {
    const MAX_LOG_CHARS: usize = 200;

    let mut chars = response.chars();
    let preview: String = chars.by_ref().take(MAX_LOG_CHARS).collect();
    if chars.next().is_some() {
        format!("{preview}...(truncated)")
    } else {
        preview
    }
}

fn deserialize_null_as_zero<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<f64>::deserialize(deserializer)?;
    Ok(opt.unwrap_or(0.0))
}

fn deserialize_null_as_empty_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<String>::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiConfig {
    pub enabled: bool,
    pub api_key: String,
    pub base_url: String,
    pub quota_url: String,
}

impl Default for ApiConfig {
    fn default() -> Self {
        let base_url = DEFAULT_CN_BASE_ORIGIN.to_string();
        Self {
            enabled: true,
            api_key: String::new(),
            quota_url: derive_quota_url(&base_url)
                .unwrap_or_else(|| format!("{DEFAULT_CN_BASE_ORIGIN}{DEFAULT_QUOTA_PATH}")),
            base_url,
        }
    }
}

impl ApiConfig {
    pub fn is_zai(&self) -> bool {
        matches!(
            parse_http_host(&self.base_url).as_deref(),
            Some("api.z.ai") | Some("z.ai")
        )
    }

    pub fn is_zhipu(&self) -> bool {
        matches!(
            parse_http_host(&self.base_url).as_deref(),
            Some("open.bigmodel.cn") | Some("dev.bigmodel.cn")
        )
    }

    pub fn is_glm(&self) -> bool {
        self.is_zai() || self.is_zhipu()
    }

    pub fn get_service_name(&self) -> &'static str {
        if self.is_zai() {
            "Z.ai"
        } else if self.is_zhipu() {
            "GLM"
        } else {
            "未知"
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GlmResponse<T> {
    #[serde(default)]
    pub code: Option<i32>,
    #[serde(default)]
    pub msg: Option<String>,
    pub data: T,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct QuotaLimitItem {
    #[serde(
        rename = "type",
        default,
        deserialize_with = "deserialize_null_as_empty_string"
    )]
    pub limit_type: String,
    #[serde(default, deserialize_with = "deserialize_null_as_zero")]
    pub percentage: f64,
    #[serde(
        rename = "currentValue",
        default,
        deserialize_with = "deserialize_null_as_zero"
    )]
    pub current_value: f64,
    #[serde(default, deserialize_with = "deserialize_null_as_zero")]
    pub usage: f64,
    #[serde(default, deserialize_with = "deserialize_null_as_zero")]
    pub remaining: f64,
    #[serde(rename = "nextResetTime", default)]
    pub next_reset_time: Option<i64>,
    #[serde(rename = "usageDetails", default)]
    pub usage_details: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct QuotaLimitData {
    #[serde(default)]
    pub limits: Vec<QuotaLimitItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlmUsageData {
    pub tokens_percentage: f64,
    pub time_percentage: f64,
    pub mcp_current: f64,
    pub mcp_total: f64,
    pub tokens_remaining: f64,
    pub time_remaining: f64,
    pub next_reset_time: Option<i64>,
    pub is_exhausted: bool,
}

impl Default for GlmUsageData {
    fn default() -> Self {
        Self {
            tokens_percentage: 0.0,
            time_percentage: 0.0,
            mcp_current: 0.0,
            mcp_total: 0.0,
            tokens_remaining: 0.0,
            time_remaining: 0.0,
            next_reset_time: None,
            is_exhausted: false,
        }
    }
}

impl GlmUsageData {
    pub fn from_quota_limits(limits: &[QuotaLimitItem]) -> Self {
        let mut data = Self::default();

        for limit in limits {
            match limit.limit_type.as_str() {
                "TOKENS_LIMIT" => {
                    data.tokens_percentage = limit.percentage;
                    data.tokens_remaining = limit.remaining;
                    data.next_reset_time = limit.next_reset_time;
                }
                "TIME_LIMIT" => {
                    data.mcp_current = limit.current_value.max(0.0);
                    data.mcp_total = limit.usage.max(0.0);
                    let time_percentage = if data.mcp_total > 0.0 {
                        data.mcp_current / data.mcp_total * 100.0
                    } else {
                        limit.percentage
                    };
                    data.time_percentage = time_percentage.clamp(0.0, 100.0);
                    data.time_remaining = (100.0 - data.time_percentage).clamp(0.0, 100.0);
                }
                _ => {}
            }
        }

        data.is_exhausted = data.tokens_percentage >= 100.0 || data.time_percentage >= 100.0;
        data
    }
}

fn get_claude_settings_path() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join(".claude").join("settings.json"))
}

pub fn get_glm_config_from_claude_settings() -> Option<ApiConfig> {
    let settings_path = get_claude_settings_path()?;
    if !settings_path.exists() {
        return None;
    }

    let content = std::fs::read_to_string(&settings_path).ok()?;
    let settings: serde_json::Value = serde_json::from_str(&content).ok()?;
    let env = settings.get("env")?;
    let base_url = env.get("ANTHROPIC_BASE_URL")?.as_str()?;
    let auth_token = env.get("ANTHROPIC_AUTH_TOKEN")?.as_str()?;

    let host = parse_http_host(base_url)?;
    if !is_allowed_glm_host(&host) {
        return None;
    }

    let quota_url = derive_quota_url(base_url)?;
    Some(ApiConfig {
        enabled: true,
        api_key: auth_token.to_string(),
        base_url: base_url.to_string(),
        quota_url,
    })
}

fn parse_url_with_default_scheme(url: &str) -> Option<reqwest::Url> {
    let raw = url.trim();
    if raw.is_empty() {
        return None;
    }

    if let Ok(parsed) = reqwest::Url::parse(raw) {
        return Some(parsed);
    }

    if raw.contains("://") {
        return None;
    }

    reqwest::Url::parse(&format!("https://{raw}")).ok()
}

fn extract_origin(url: &str) -> Option<String> {
    let parsed = parse_url_with_default_scheme(url)?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host = parsed.host_str()?;
    let port = parsed.port().map(|p| format!(":{p}")).unwrap_or_default();
    Some(format!("{}://{}{}", parsed.scheme(), host, port))
}

fn parse_http_host(url: &str) -> Option<String> {
    let parsed = parse_url_with_default_scheme(url)?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }

    parsed.host_str().map(|host| host.to_ascii_lowercase())
}

fn is_allowed_glm_host(host: &str) -> bool {
    matches!(
        host,
        "z.ai" | "api.z.ai" | "open.bigmodel.cn" | "dev.bigmodel.cn"
    )
}

pub fn derive_quota_url(base_url: &str) -> Option<String> {
    let origin = extract_origin(base_url)?;
    Some(format!("{origin}{DEFAULT_QUOTA_PATH}"))
}

pub fn derive_warmup_url(base_url: &str) -> Option<String> {
    let parsed = parse_url_with_default_scheme(base_url)?;
    let origin = extract_origin(base_url)?;
    let path = parsed.path().trim_end_matches('/');

    if path.ends_with("/chat/completions") {
        if path.is_empty() {
            return Some(format!("{origin}{DEFAULT_CODING_CHAT_PATH}"));
        }
        return Some(format!("{origin}{path}"));
    }

    if path.is_empty() {
        return Some(format!("{origin}{DEFAULT_CODING_CHAT_PATH}"));
    }

    if path.eq_ignore_ascii_case("/api/coding/paas/v4") || path.eq_ignore_ascii_case("/v1") {
        return Some(format!("{origin}{path}/chat/completions"));
    }

    if path.eq_ignore_ascii_case("/api/anthropic")
        || path.eq_ignore_ascii_case("/anthropic")
        || path.starts_with("/api/anthropic/")
    {
        return Some(format!("{origin}{DEFAULT_CODING_CHAT_PATH}"));
    }

    if path.eq_ignore_ascii_case("/api/paas/v4") {
        return Some(format!("{origin}{DEFAULT_CODING_CHAT_PATH}"));
    }

    Some(format!("{origin}{path}/chat/completions"))
}
