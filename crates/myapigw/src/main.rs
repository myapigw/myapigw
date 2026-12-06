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
    /// 管理本机上的 Broker 服务（launchd 托管）
    #[cfg(target_os = "macos")]
    Service {
        #[command(subcommand)]
        command: ServiceCommands,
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

/// 管 Broker 的那些事。
#[cfg(target_os = "macos")]
#[derive(Subcommand)]
enum ServiceCommands {
    /// 装上（开机自启、崩了自动回来）
    Install {
        /// Broker 监听的端口
        #[arg(short, long, default_value_t = 8410)]
        port: u16,
    },
    /// 卸掉
    Uninstall,
    /// 现在什么状态
    Status {
        #[arg(short, long, default_value_t = 8410)]
        port: u16,
    },
    /// 启动
    Start,
    /// 停止
    Stop,
    /// 重启
    Restart,
    /// 永远别自己起来
    Disable,
    /// 允许它自己起来
    Enable,
    /// 看日志
    Logs {
        /// 多少行
        #[arg(short, long, default_value_t = 40)]
        lines: usize,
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
        #[cfg(target_os = "macos")]
        Commands::Service { command } => {
            use myapigw_core::service;
            let paths = service::Paths::for_user()?;
            match command {
                ServiceCommands::Install { port } => {
                    // CLI 装的 Broker 就是自己这个二进制。
                    let exe = std::env::current_exe()
                        .map_err(|e| anyhow::anyhow!("找不到自己的可执行文件：{e}"))?;
                    service::install(&paths, &exe, port)?;
                    println!("装好了：{}", paths.plist.display());
                    println!("日志：{}", paths.out_log.display());
                }
                ServiceCommands::Uninstall => {
                    service::uninstall(&paths)?;
                    println!("卸掉了。");
                }
                ServiceCommands::Status { port } => {
                    let status = service::status(&paths, port)?;
                    println!("状态    {}", status.state.as_str());
                    if status.disabled {
                        println!("        已被手动关掉，开机不会自己起来");
                    }
                    if let Some(pid) = status.pid {
                        println!("进程    {pid}");
                    }
                    println!("端口    {}", status.port);
                    println!("配置    {}", status.paths.plist.display());
                    println!("日志    {}", status.paths.out_log.display());
                }
                ServiceCommands::Start => service::start(&paths)?,
                ServiceCommands::Stop => service::stop(&paths)?,
                ServiceCommands::Restart => service::restart(&paths)?,
                ServiceCommands::Disable => service::disable(&paths)?,
                ServiceCommands::Enable => service::enable(&paths)?,
                ServiceCommands::Logs { lines } => {
                    for line in service::logs(&paths, lines)? {
                        println!("{line}");
                    }
                }
            }
            Ok(())
        }
    }
}
