//! myapigw — Server / CLI 合一单二进制。
//!
//! `myapigw up`：个人本地 Broker；`myapigw serve`：企业自托管控制面（内嵌 Web UI）。

mod cmd_serve;
mod cmd_up;
mod web;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "myapigw",
    version,
    about = "Local-first AI & GitHub API security gateway"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 个人本地 Broker：127.0.0.1 零配置秒启
    Up {
        /// 监听端口
        #[arg(short, long, default_value_t = 8410)]
        port: u16,
    },
    /// 企业自托管控制面（内嵌 Web UI）
    Serve {
        /// 监听地址
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        /// 监听端口
        #[arg(short, long, default_value_t = 8420)]
        port: u16,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "myapigw=info".into()),
        )
        .init();

    match Cli::parse().command {
        Commands::Up { port } => cmd_up::run(port).await,
        Commands::Serve { host, port } => cmd_serve::run(&host, port).await,
    }
}
