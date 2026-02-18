use crate::api::{derive_warmup_url, ApiConfig};
use reqwest::blocking::Client;
use serde::Serialize;

/// OpenAI 格式的消息
#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

/// OpenAI 格式的请求体
#[derive(Debug, Serialize)]
struct ChatRequest {
    model: String,
    max_tokens: u32,
    messages: Vec<ChatMessage>,
}

pub fn send_warmup_request(client: &Client, config: &ApiConfig) -> Result<String, String> {
    if config.api_key.trim().is_empty() {
        return Err("预热失败：API Key 为空".to_string());
    }

    let endpoint = derive_warmup_url(&config.base_url)
        .ok_or_else(|| "无法从 Base URL 推导预热接口，请检查配置".to_string())?;

    let request = ChatRequest {
        model: "glm-4.7".to_string(),
        max_tokens: 1,
        messages: vec![ChatMessage {
            role: "user".to_string(),
            content: "hi".to_string(),
        }],
    };

    // 智谱 API 使用 Bearer token
    let auth_header = format!("Bearer {}", config.api_key.trim());
    let response = client
        .post(endpoint)
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .json(&request)
        .send()
        .map_err(|e| format!("发送预热请求失败: {e}"))?;

    let status = response.status();
    let body = response.text().unwrap_or_default();

    if !status.is_success() {
        if body.trim().is_empty() {
            return Err(format!("HTTP {}", status));
        }
        return Err(body);
    }

    // 直接返回官方原始响应，不做拼接和截断
    Ok(body)
}
