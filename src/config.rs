use clap::Parser;
use std::env;

#[derive(Parser, Debug)]
#[command(name = "apibridge")]
#[command(about = "Claude to OpenAI format conversion proxy")]
pub struct Cli {
    /// Target OpenAI-compatible service URL (e.g., https://api.example.com/v1)
    #[arg(long)]
    pub target_url: String,

    /// Chat completions endpoint path (default: /chat/completions)
    #[arg(long, default_value = "/chat/completions")]
    pub chat_endpoint: String,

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
    pub chat_endpoint: String,
    pub port: u16,
    pub host: String,
}

impl From<Cli> for Config {
    fn from(cli: Cli) -> Self {
        Self {
            target_url: cli.target_url,
            chat_endpoint: cli.chat_endpoint,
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

        let chat_endpoint = env::var("CHAT_ENDPOINT")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or(cli.chat_endpoint);

        // 验证配置
        if target_url.is_empty() {
            return Err(anyhow::anyhow!("TARGET_URL is required"));
        }

        Ok(Self {
            target_url,
            chat_endpoint,
            port,
            host,
        })
    }

}