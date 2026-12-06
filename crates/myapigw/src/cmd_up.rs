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
use myapigw_core::policy::PolicyEngine;
use serde::{Deserialize, Serialize};

/// v0 默认策略：高危 Secret 硬阻断（契约示例见 docs/guide/policy）。
const DEFAULT_POLICY: &str = r#"
function on_request(ctx)
  local hits = ctx.scan.secrets(ctx.request.body)
  if #hits > 0 then
    return { action = "deny", code = 403, message = "secret detected: " .. hits[1].rule }
  end
  return { action = "allow" }
end
"#;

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
    engine.load_policy(DEFAULT_POLICY)?;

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
