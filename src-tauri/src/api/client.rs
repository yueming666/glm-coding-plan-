use super::{
    derive_quota_url, truncate_response_for_log, ApiConfig, GlmResponse, GlmUsageData,
    QuotaLimitData,
};
use reqwest::blocking::Client;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ApiClient {
    config: ApiConfig,
    client: Client,
}

impl ApiClient {
    pub fn new(config: ApiConfig) -> Result<Self, String> {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent("glm-monitor-gui/0.1.0")
            .build()
            .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

        Ok(Self { config, client })
    }

    pub fn get_quota_limit(&self) -> Result<GlmUsageData, String> {
        if !self.config.enabled {
            return Err("API 已禁用".to_string());
        }
        if self.config.api_key.trim().is_empty() {
            return Err("API Key 为空，请先在配置中填写".to_string());
        }

        let quota_url = if self.config.quota_url.trim().is_empty() {
            derive_quota_url(&self.config.base_url)
                .ok_or_else(|| "无法从 Base URL 推导 Quota URL，请检查配置".to_string())?
        } else {
            self.config.quota_url.clone()
        };

        let response = self
            .client
            .get(&quota_url)
            .header("Authorization", &self.config.api_key)
            .header("Accept-Language", "zh-CN,zh")
            .header("Content-Type", "application/json")
            .send()
            .map_err(|e| format!("请求配额接口失败: {e}"))?;

        if !response.status().is_success() {
            return Err(format!("配额接口返回异常状态: {}", response.status()));
        }

        let response_text = response
            .text()
            .map_err(|e| format!("读取配额响应失败: {e}"))?;

        let resp: GlmResponse<QuotaLimitData> =
            serde_json::from_str(&response_text).map_err(|e| {
                let preview = truncate_response_for_log(&response_text);
                format!("解析配额 JSON 失败: {e}; 原始响应(截断): {preview}")
            })?;

        let business_code = resp.code.unwrap_or(200);
        if business_code != 200 {
            let message = resp.msg.unwrap_or_else(|| "未知业务错误".to_string());
            return Err(format!(
                "配额接口业务错误: code={business_code}, msg={message}"
            ));
        }

        Ok(GlmUsageData::from_quota_limits(&resp.data.limits))
    }

    pub fn warmup_message(&self) -> Result<String, String> {
        super::warmup::send_warmup_request(&self.client, &self.config)
    }
}
