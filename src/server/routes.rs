use crate::{config::Config, server::handler};
use reqwest::Client;
use warp::Filter;

/// 创建所有路由
pub fn create_routes(
    config: Config,
) -> impl Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    let client = Client::new();
    let config_filter = warp::any().map(move || config.clone());
    let client_filter = warp::any().map(move || client.clone());

    // 聊天路由：POST /v1/messages -> 转换为 /chat/completions
    let chat_route = warp::path!("v1" / "messages")
        .and(warp::post())
        .and(warp::body::json())
        .and(config_filter.clone())
        .and(client_filter.clone())
        .and(warp::header::headers_cloned())
        .and_then(handler::handle_chat);

    // 代理路由：其他所有路由直接转发（排除聊天路由）
    let proxy_route = warp::any()
        .and(warp::path::full())
        .and_then(move |path: warp::path::FullPath| async move {
            // 排除聊天路由
            if path.as_str() == "/v1/messages" {
                return Err(warp::reject::not_found());
            }
            Ok(path)
        })
        .and(warp::method())
        .and(warp::header::headers_cloned())
        .and(warp::body::bytes())
        .and(config_filter)
        .and(client_filter)
        .and_then(
            |path, method, headers, body: warp::hyper::body::Bytes, config, client| async move {
                handler::handle_proxy(path, method, headers, Some(body.to_vec()), config, client)
                    .await
            },
        );

    // 自定义访问日志中间件
    let access_log = warp::log::custom(|info| {
        let method = info.method();
        let path = info.path();
        let status = info.status().as_u16();
        let user_agent = info
            .user_agent()
            .unwrap_or("-")
            .split('/')
            .next()
            .unwrap_or("-");

        log::info!(
            "{} {} {} {} {:?}",
            method,
            path,
            status,
            user_agent,
            info.elapsed()
        );
    });

    // 组合路由
    chat_route.or(proxy_route).with(access_log)
}
