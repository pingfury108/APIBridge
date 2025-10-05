mod config;
mod converter;
mod models;
mod server;

use crate::config::Config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 初始化日志 - 支持环境变量 RUST_LOG，未设置时默认为info
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Info)
        .parse_default_env()
        .init();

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
