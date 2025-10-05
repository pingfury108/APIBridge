use clap::Parser;
use std::env;

#[derive(Parser, Debug)]
#[command(name = "apibridge")]
#[command(about = "Claude to OpenAI format conversion proxy")]
pub struct Cli {
    /// Target OpenAI-compatible service URL
    #[arg(long)]
    pub target_url: String,

    /// Proxy server port
    #[arg(long, default_value = "8080")]
    pub port: u16,

    /// Proxy server host
    #[arg(long, default_value = "127.0.0.1")]
    pub host: String,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub target_url: String,
    pub port: u16,
    pub host: String,
}

impl From<Cli> for Config {
    fn from(cli: Cli) -> Self {
        Self {
            target_url: cli.target_url,
            port: cli.port,
            host: cli.host,
        }
    }
}

impl Config {
    pub fn new() -> anyhow::Result<Self> {
        let cli = Cli::parse();

        // 优先使用环境变量
        let target_url = env::var("TARGET_URL")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or(cli.target_url);

        let port = env::var("PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(cli.port);

        let host = env::var("HOST")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or(cli.host);

        // 验证配置
        if target_url.is_empty() {
            return Err(anyhow::anyhow!("TARGET_URL is required"));
        }

        Ok(Self {
            target_url,
            port,
            host,
        })
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}