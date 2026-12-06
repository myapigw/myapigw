//! `myapigw up` —— 个人本地 Broker。
//!
//! v0：健康检查 + `/inspect` 策略演示端点（Secret 扫描 + Luau 判定）。
//! LLM / GitHub API 反向代理与 SSE 透传在路线图上。

use std::sync::Arc;

use anyhow::Result;
use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use myapigw_core::policy::{PolicyEngine, PolicyStore};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct InspectReq {
    body: String,
}

#[derive(Serialize)]
struct InspectRes {
    action: String,
}

/// 启动本地 Broker。
pub async fn run(port: u16) -> Result<()> {
    let engine = PolicyEngine::new(64 << 20)?;
    engine.set_instruction_guard(10_000);
    // 和控制面读的是同一份策略文件 —— 控制面上改的，Broker 用的是同一个。
    let store = PolicyStore::from_env();
    engine.load_policy(&store.read())?;

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/inspect", post(inspect))
        .with_state(Arc::new(engine));

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    tracing::info!("local broker on http://127.0.0.1:{port} (POST /inspect 试策略)");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn inspect(
    State(engine): State<Arc<PolicyEngine>>,
    Json(req): Json<InspectReq>,
) -> Json<InspectRes> {
    let action = engine
        .run_on_request(&req.body)
        .unwrap_or_else(|e| format!("error: {e}"));
    Json(InspectRes { action })
}
