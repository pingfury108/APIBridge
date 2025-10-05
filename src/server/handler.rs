use crate::{
    config::Config,
    converter::{convert_request, convert_response},
    models::ClaudeRequest,
    server::logger::{RequestLog, ResponseLog},
};
use anyhow::Result;
use reqwest::Client;
use serde_json::Value;
use warp::{Rejection, reply::Reply};

/// 处理Claude格式的聊天请求
pub async fn handle_chat(
    body: ClaudeRequest,
    config: Config,
    client: Client,
    headers: warp::http::HeaderMap,
) -> Result<impl Reply, Rejection> {
    // 转换为OpenAI格式
    let claude_request_json = serde_json::to_value(&body).unwrap_or(Value::Null);
    let openai_request = convert_request(body);
    let openai_request_json = serde_json::to_value(&openai_request).unwrap_or(Value::Null);

    // 转发到目标服务
    let source_url = "/v1/messages";
    let target_url = format!("{}/chat/completions", config.target_url);

    // 构建目标请求头
    let mut target_headers = warp::http::HeaderMap::new();

    // 认证头处理：优先使用已有的Authorization头，如果没有则尝试从x-api-key转换
    if let Some(auth_header) = headers.get("authorization") {
        // 如果已有Authorization头，直接使用
        if let Ok(auth_str) = auth_header.to_str() {
            target_headers.insert("Authorization", auth_str.parse().unwrap());
            log::debug!("Using existing Authorization header");
        }
    } else if let Some(claude_api_key) = headers.get("x-api-key") {
        // 如果没有Authorization头，尝试从x-api-key转换
        if let Ok(key_str) = claude_api_key.to_str() {
            let openai_auth = format!("Bearer {}", key_str);
            target_headers.insert("Authorization", openai_auth.parse().unwrap());
            log::debug!("Converted x-api-key to Authorization header");
        }
    } else {
        log::warn!("No authentication header found in request");
    }

    // 复制其他重要头部
    for header_name in &["content-type", "user-agent", "accept"] {
        if let Some(value) = headers.get(*header_name) {
            target_headers.insert(*header_name, value.clone());
        }
    }

    // 记录详细的请求转换日志
    let request_log = RequestLog {
        source_url: source_url.to_string(),
        target_url: target_url.clone(),
        source_headers: headers.clone(),
        target_headers: target_headers.clone(),
        source_body: Some(claude_request_json),
        target_body: Some(openai_request_json.clone()),
    };
    request_log.log_request();

    let mut request_builder = client.post(&target_url).json(&openai_request);

    // 添加目标请求头
    for (name, value) in target_headers.iter() {
        request_builder = request_builder.header(name, value);
    }

    // 检查是否为流式请求
    let is_stream = openai_request_json
        .get("stream")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if is_stream {
        log::debug!("🌊 检测到流式响应，使用流式处理模式");

        // 流式响应处理
        let response = request_builder.send().await.map_err(|e| {
            log::error!("Failed to forward request: {}", e);
            warp::reject::custom(ServerError::NetworkError(e.to_string()))
        })?;

        let status = response.status();
        let response_headers = response.headers().clone();

        // 对于流式响应，直接返回原始数据流
        log::debug!("⬅️  流式响应状态: {}", status);
        log::debug!("📤 流式响应头: {:?}", response_headers);

        // 创建流式响应
        let stream = response.bytes_stream();
        let body = warp::hyper::Body::wrap_stream(stream);

        let mut reply = warp::reply::Response::new(body);
        *reply.status_mut() = status;

        // 复制重要响应头
        for header_name in &["content-type", "transfer-encoding", "x-request-id"] {
            if let Some(value) = response_headers.get(*header_name) {
                reply.headers_mut().insert(*header_name, value.clone());
            }
        }

        return Ok(reply);
    }

    // 非流式响应处理（原有逻辑）
    let response = request_builder.send().await.map_err(|e| {
        log::error!("Failed to forward request: {}", e);
        warp::reject::custom(ServerError::NetworkError(e.to_string()))
    })?;

    let status = response.status();
    let response_headers = response.headers().clone();
    let response_body = response
        .text()
        .await
        .map_err(|e| warp::reject::custom(ServerError::NetworkError(e.to_string())))?;

    // 处理响应
    let (source_response_json, final_response_json) = if status.is_success() {
        // 成功响应：转换为Claude格式
        let openai_response: Value = serde_json::from_str(&response_body)
            .map_err(|e| warp::reject::custom(ServerError::ParseError(e.to_string())))?;

        let source_response_json = openai_response.clone();

        // 尝试解析为OpenAI响应格式并转换
        if let Ok(openai_resp) =
            serde_json::from_value::<crate::models::OpenAIResponse>(openai_response.clone())
        {
            let claude_response = convert_response(openai_resp);
            let claude_response_json =
                serde_json::to_value(&claude_response).unwrap_or(Value::Null);
            (source_response_json, claude_response_json)
        } else {
            // 如果不是预期的OpenAI响应格式，直接返回原始响应
            (source_response_json.clone(), source_response_json)
        }
    } else {
        // 错误响应：保持原始错误格式
        let error_json: Value = serde_json::from_str(&response_body).unwrap_or(Value::Null);
        (error_json.clone(), error_json)
    };

    // 记录详细的响应转换日志
    let response_log = ResponseLog {
        status: status.as_u16(),
        source_headers: response_headers,
        target_headers: None,
        source_body: Some(source_response_json),
        target_body: Some(final_response_json.clone()),
    };
    response_log.log_response();

    // 返回最终响应
    Ok(warp::reply::with_status(warp::reply::json(&final_response_json), status).into_response())
}

/// 处理其他路由的代理请求
pub async fn handle_proxy(
    path: warp::path::FullPath,
    method: warp::http::Method,
    headers: warp::http::HeaderMap,
    body: Option<Vec<u8>>,
    config: Config,
    client: Client,
) -> Result<impl Reply, Rejection> {
    let target_url = format!("{}{}", config.target_url, path.as_str());

    log::debug!("Forwarding {} request to: {}", method, target_url);
    log::debug!("Request headers: {:?}", headers);
    log::debug!("Request body size: {:?}", body.as_ref().map(|b| b.len()));

    let mut request_builder = client.request(method, &target_url);

    // 复制请求头（除了host）
    for (name, value) in headers.iter() {
        if name != "host" {
            request_builder = request_builder.header(name, value);
        }
    }

    // 添加请求体
    if let Some(body_data) = body {
        request_builder = request_builder.body(body_data);
    }

    let response = request_builder
        .send()
        .await
        .map_err(|e| warp::reject::custom(ServerError::NetworkError(e.to_string())))?;

    let status = response.status();
    let response_body = response
        .text()
        .await
        .map_err(|e| warp::reject::custom(ServerError::NetworkError(e.to_string())))?;

    log::debug!("Response status: {}", status);
    log::debug!("Response body: {}", response_body);

    // 返回JSON响应
    Ok(warp::reply::with_status(
        warp::reply::json(
            &serde_json::from_str::<serde_json::Value>(&response_body)
                .unwrap_or(serde_json::Value::Null),
        ),
        status,
    ))
}

/// 自定义错误类型
#[derive(Debug)]
pub enum ServerError {
    #[allow(dead_code)]
    NetworkError(String),
    #[allow(dead_code)]
    ParseError(String),
}

impl warp::reject::Reject for ServerError {}
