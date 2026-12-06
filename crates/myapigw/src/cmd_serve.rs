//! `myapigw serve` —— 企业自托管控制面。
//!
//! v0：API 健康检查 + rust-embed 内嵌的 Web UI（webapp 构建产物）。

use anyhow::Result;
use axum::{routing::get, Router};

/// 启动控制面。
pub async fn run(host: &str, port: u16) -> Result<()> {
    let app = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .fallback(crate::web::static_handler);

    let listener = tokio::net::TcpListener::bind((host, port)).await?;
    tracing::info!("control plane on http://{host}:{port}");
    axum::serve(listener, app).await?;
    Ok(())
}
