use serde_json::Value;
use warp::http::HeaderMap;

/// 日志工具模块，提供结构化的debug日志功能

pub struct RequestLog {
    pub source_url: String,
    pub target_url: String,
    pub source_headers: HeaderMap,
    pub target_headers: HeaderMap,
    pub source_body: Option<Value>,
    pub target_body: Option<Value>,
}

pub struct ResponseLog {
    pub status: u16,
    pub source_headers: HeaderMap,
    pub target_headers: Option<HeaderMap>,
    pub source_body: Option<Value>,
    pub target_body: Option<Value>,
}

impl RequestLog {
    pub fn log_request(&self) {
        log::debug!("\n🔄 ===== [请求转换] =====");

        // URL映射
        log::debug!("📍 URL映射: {} -> {}", self.source_url, self.target_url);

        // 请求头转换
        log::debug!("📋 请求头转换:");
        self.log_header_changes();

        // 请求body转换
        if let (Some(source), Some(target)) = (&self.source_body, &self.target_body) {
            log::debug!("📦 请求body转换:");
            log::debug!(
                "  源格式: {}",
                serde_json::to_string_pretty(source).unwrap_or_else(|_| "Invalid JSON".to_string())
            );
            log::debug!(
                "  目标格式: {}",
                serde_json::to_string_pretty(target).unwrap_or_else(|_| "Invalid JSON".to_string())
            );
        }

        log::debug!(""); // 空行分隔
    }

    fn log_header_changes(&self) {
        // 记录重要头部的变化
        let important_headers = vec!["authorization", "x-api-key", "content-type", "user-agent"];

        for header_name in important_headers {
            let source_value = self.source_headers.get(header_name);
            let target_value = self.target_headers.get(header_name);

            match (source_value, target_value) {
                (Some(src), Some(tgt)) => {
                    let src_str =
                        self.sanitize_header_value(header_name, src.to_str().unwrap_or("Invalid"));
                    let tgt_str =
                        self.sanitize_header_value(header_name, tgt.to_str().unwrap_or("Invalid"));
                    log::debug!("  - {}: {} -> {}", header_name, src_str, tgt_str);
                }
                (Some(src), None) => {
                    let src_str =
                        self.sanitize_header_value(header_name, src.to_str().unwrap_or("Invalid"));
                    log::debug!("  - {}: {} -> (移除)", header_name, src_str);
                }
                (None, Some(tgt)) => {
                    let tgt_str =
                        self.sanitize_header_value(header_name, tgt.to_str().unwrap_or("Invalid"));
                    log::debug!("  - {}: (新增) -> {}", header_name, tgt_str);
                }
                _ => {}
            }
        }
    }

    fn sanitize_header_value(&self, header_name: &str, value: &str) -> String {
        // 对敏感信息进行脱敏处理
        if header_name.contains("authorization") || header_name.contains("api-key") {
            if value.len() > 10 {
                format!("{}***{}", &value[..4], &value[value.len() - 4..])
            } else {
                "***".to_string()
            }
        } else {
            value.to_string()
        }
    }
}

impl ResponseLog {
    pub fn log_response(&self) {
        log::debug!("\n⬅️  ===== [响应转换] =====");

        // 响应状态
        log::debug!("📊 响应状态: {}", self.status);

        // 响应头
        log::debug!("📤 响应头:");
        for (name, value) in self.source_headers.iter() {
            let value_str = value.to_str().unwrap_or("Invalid");
            log::debug!("  {}: {}", name, value_str);
        }

        // 响应body转换
        if let (Some(source), Some(target)) = (&self.source_body, &self.target_body) {
            log::debug!("📄 响应body转换:");
            log::debug!(
                "  源格式: {}",
                serde_json::to_string_pretty(source).unwrap_or_else(|_| "Invalid JSON".to_string())
            );
            log::debug!(
                "  返回格式: {}",
                serde_json::to_string_pretty(target).unwrap_or_else(|_| "Invalid JSON".to_string())
            );
        } else if let Some(source) = &self.source_body {
            log::debug!(
                "📄 响应body: {}",
                serde_json::to_string_pretty(source).unwrap_or_else(|_| "Invalid JSON".to_string())
            );
        }

        log::debug!(""); // 空行分隔
    }
}

/// 快速脱敏函数
pub fn sanitize_json_for_log(value: &Value) -> Value {
    let mut sanitized = value.clone();
    sanitize_value(&mut sanitized);
    sanitized
}

fn sanitize_value(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, val) in map.iter_mut() {
                if key.contains("api_key")
                    || key.contains("apikey")
                    || key.contains("key")
                    || key.contains("token")
                {
                    if let Value::String(s) = val {
                        if s.len() > 8 {
                            *val = Value::String(format!("{}***{}", &s[..4], &s[s.len() - 4..]));
                        } else {
                            *val = Value::String("***".to_string());
                        }
                    }
                } else {
                    sanitize_value(val);
                }
            }
        }
        Value::Array(arr) => {
            for val in arr.iter_mut() {
                sanitize_value(val);
            }
        }
        _ => {}
    }
}
