use crate::{
    config::Config,
    converter::{convert_request, convert_response},
    models::ClaudeRequest,
};
use anyhow::Result;
use reqwest::Client;
use serde_json::Value;
use warp::{http::StatusCode, reply::Reply, Rejection};

/// 处理Claude格式的聊天请求
pub async fn handle_chat(
    body: ClaudeRequest,
    config: Config,
    client: Client,
) -> Result<impl Reply, Rejection> {
    // 转换为OpenAI格式
    let openai_request = convert_request(body);

    // 转发到目标服务
    let target_url = format!("{}/v1/chat/completions", config.target_url);
    let response = client
        .post(&target_url)
        .json(&openai_request)
        .send()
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

    // 返回JSON响应
    Ok(warp::reply::with_status(
        warp::reply::json(&serde_json::from_str::<serde_json::Value>(&response_body).unwrap_or(serde_json::Value::Null)),
        status,
    ))
}

/// 自定义错误类型
#[derive(Debug)]
pub enum ServerError {
    NetworkError(String),
    ParseError(String),
}

impl warp::reject::Reject for ServerError {}

/// 错误处理
pub async fn handle_rejection(err: Rejection) -> Result<impl Reply, std::convert::Infallible> {
    let (code, message) = if err.is_not_found() {
        (StatusCode::NOT_FOUND, "Not Found".to_string())
    } else if let Some(e) = err.find::<ServerError>() {
        match e {
            ServerError::NetworkError(msg) => (StatusCode::BAD_GATEWAY, msg.clone()),
            ServerError::ParseError(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
        }
    } else {
        (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error".to_string())
    };

    let error_response = serde_json::json!({
        "error": {
            "message": message,
            "type": "api_error"
        }
    });

    Ok(warp::reply::with_status(
        warp::reply::json(&error_response),
        code,
    ))
}