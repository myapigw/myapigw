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
use myapigw_core::audit::{AuditEvent, AuditSink};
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

/// Broker 手上有的东西。
struct Broker {
    engine: Arc<PolicyEngine>,
    audit: Arc<AuditSink>,
}

/// 启动本地 Broker。
pub async fn run(port: u16) -> Result<()> {
    let engine = PolicyEngine::new(64 << 20)?;
    engine.set_instruction_guard(10_000);
    // 和控制面读的是同一份策略文件 —— 控制面上改的，Broker 用的是同一个。
    let store = PolicyStore::from_env();
    engine.load_policy(&store.read())?;

    // 审计归档和控制面读的是同一个目录。
    let data_dir = std::env::var("MYAPIGW_DATA_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            std::path::PathBuf::from(home).join(".myapigw")
        });
    let audit = Arc::new(AuditSink::new(data_dir.join("audit")));

    // 攒着的审计记录定期落盘 —— 每个请求写一个 Parquet 文件太浪费。
    {
        let audit = audit.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                if let Err(error) = audit.flush() {
                    tracing::warn!("审计归档写不下去：{error}");
                }
            }
        });
    }

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/inspect", post(inspect))
        .with_state(Arc::new(Broker { engine: Arc::new(engine), audit }));

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    tracing::info!("local broker on http://127.0.0.1:{port} (POST /inspect 试策略)");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn inspect(
    State(broker): State<Arc<Broker>>,
    Json(req): Json<InspectReq>,
) -> Json<InspectRes> {
    let action = broker
        .engine
        .run_on_request(&req.body)
        .unwrap_or_else(|e| format!("error: {e}"));

    // 每一个判定都留下一条审计 —— 这是"研发全链路审计"的起点。
    let mut event = AuditEvent::new("local", "/inspect", &action);
    event.bytes_in = req.body.len() as u64;
    broker.audit.record(event);

    Json(InspectRes { action })
}
