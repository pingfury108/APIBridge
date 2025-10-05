mod config;
mod converter;
mod models;
mod server;

use crate::config::Config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 初始化日志
    env_logger::init();

    // 解析配置
    let config = Config::new()?;

    log::info!("Starting APIBridge proxy server");
    log::info!("Target URL: {}", config.target_url);
    log::info!("Listening on: {}:{}", config.host, config.port);

    // 创建路由
    let routes = server::routes::create_routes(config.clone());

    // 启动服务器
    let addr: std::net::SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    warp::serve(routes)
        .run(addr)
        .await;

    Ok(())
}
