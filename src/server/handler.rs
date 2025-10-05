use crate::{
    config::Config,
    converter::{convert_request, convert_response},
    models::ClaudeRequest,
};
use anyhow::Result;
use reqwest::Client;
use serde_json::Value;
use warp::{reply::Reply, Rejection};

/// 处理Claude格式的聊天请求
pub async fn handle_chat(
    body: ClaudeRequest,
    config: Config,
    client: Client,
    headers: warp::http::HeaderMap,
) -> Result<impl Reply, Rejection> {
    // 转换为OpenAI格式
    let openai_request = convert_request(body);

    // 转发到目标服务
    let target_url = format!("{}{}", config.target_url, config.chat_endpoint);

    log::debug!("Forwarding request to: {}", target_url);
    log::debug!("Request body: {:?}", openai_request);
    log::debug!("Request headers: {:?}", headers);

    let mut request_builder = client.post(&target_url).json(&openai_request);

    // 转换认证头：Claude的 x-api-key -> OpenAI的 Authorization: Bearer
    if let Some(claude_api_key) = headers.get("x-api-key") {
        if let Ok(key_str) = claude_api_key.to_str() {
            let openai_auth = format!("Bearer {}", key_str);
            request_builder = request_builder.header("Authorization", openai_auth);
            log::debug!("Converted x-api-key to Authorization header");
        }
    }

    let response = request_builder.send()
        .await
        .map_err(|e| {
            log::error!("Failed to forward request: {}", e);
            warp::reject::custom(ServerError::NetworkError(e.to_string()))
        })?;

    let status = response.status();
    let response_body = response
        .text()
        .await
        .map_err(|e| warp::reject::custom(ServerError::NetworkError(e.to_string())))?;

    log::debug!("Response status: {}", status);
    log::debug!("Response body: {}", response_body);

    // 根据状态码处理响应
    if status.is_success() {
        // 成功响应：转换为Claude格式
        let openai_response: Value = serde_json::from_str(&response_body)
            .map_err(|e| warp::reject::custom(ServerError::ParseError(e.to_string())))?;

        // 尝试解析为OpenAI响应格式
        if let Ok(openai_resp) = serde_json::from_value::<crate::models::OpenAIResponse>(openai_response.clone()) {
            let claude_response = convert_response(openai_resp);
            Ok(warp::reply::with_status(
                warp::reply::json(&claude_response),
                status,
            ))
        } else {
            // 如果不是预期的OpenAI响应格式，直接返回原始响应
            Ok(warp::reply::with_status(
                warp::reply::json(&openai_response),
                status,
            ))
        }
    } else {
        // 错误响应：保持原始错误格式
        Ok(warp::reply::with_status(
            warp::reply::json(&serde_json::from_str::<Value>(&response_body).unwrap_or(Value::Null)),
            status,
        ))
    }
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
        warp::reply::json(&serde_json::from_str::<serde_json::Value>(&response_body).unwrap_or(serde_json::Value::Null)),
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

