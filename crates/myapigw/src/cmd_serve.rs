//! `myapigw serve` —— 企业自托管控制面。
//!
//! v0：策略编排的接口（读 / 校验 / 试跑 / 存）+ 扫描规则 + 配额 + 内嵌 Web UI。
//!
//! **策略是一份文件**（`~/.myapigw/policy.lua`），Broker 和控制面读的是同一份。
//! 控制面上改的东西，Broker 下次启动就用上了。

use std::sync::Arc;

use anyhow::Result;
use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use myapigw_core::audit::{self, AuditSink, DaySummary};
use myapigw_core::policy::{self, PolicyEngine, PolicyStore};
use myapigw_core::quota::QuotaTracker;
use serde::{Deserialize, Serialize};

/// 控制面手上有的东西。
struct Api {
    /// 正在跑的引擎。
    engine: Arc<PolicyEngine>,
    /// 策略文件。
    store: PolicyStore,
    /// 配额。
    quota: Arc<QuotaTracker>,
    /// 审计归档（和 Broker 读的是同一个目录）。
    audit: Arc<AuditSink>,
}

/// 出错的时候说的话。
struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn bad(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({ "ok": false, "error": self.message })),
        )
            .into_response()
    }
}

/// 现在这份策略。
#[derive(Serialize)]
struct PolicyInfo {
    source: String,
    path: String,
    /// 最后一次改动的时间（秒）。
    updated_at: Option<u64>,
}

/// 一份策略源码。
#[derive(Deserialize)]
struct PolicySource {
    source: String,
}

/// 试跑用的一段 body。
#[derive(Deserialize)]
struct TestBody {
    /// 要试的策略；不给就用现在这份。
    #[serde(default)]
    source: Option<String>,
    body: String,
}

/// 校验的结果。
#[derive(Serialize)]
struct CheckResult {
    ok: bool,
    error: Option<String>,
}

/// 试跑的结果。
#[derive(Serialize)]
struct TestResult {
    action: Option<String>,
    error: Option<String>,
}

/// 扫描规则。
#[derive(Serialize)]
struct Rule {
    name: String,
    pattern: String,
}

/// 一条配额。
#[derive(Serialize)]
struct Quota {
    key: String,
    limit: Option<u64>,
    used: u64,
}

/// 启动控制面。
pub async fn run(host: &str, port: u16) -> Result<()> {
    let store = PolicyStore::from_env();
    let engine = Arc::new(PolicyEngine::new(64 << 20)?);
    engine.set_instruction_guard(10_000);
    // 控制面和 Broker 读的是同一份策略文件。
    engine.load_policy(&store.read())?;

    let quota = Arc::new(QuotaTracker::new());
    if let Ok(limit) = std::env::var("MYAPIGW_QUOTA_LIMIT") {
        if let Ok(limit) = limit.parse::<u64>() {
            quota.set_limit("default", limit);
        }
    }

    let audit = Arc::new(AuditSink::new(store.root().join("audit")));
    let api = Arc::new(Api {
        engine,
        store,
        quota,
        audit,
    });

    let app = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/policy", get(get_policy).put(put_policy))
        .route("/api/policy/validate", post(validate_policy))
        .route("/api/policy/test", post(test_policy))
        .route("/api/rules", get(get_rules))
        .route("/api/quota", get(get_quota))
        .route("/api/audit/summary", get(audit_summary))
        .with_state(api)
        .fallback(crate::web::static_handler);

    let listener = tokio::net::TcpListener::bind((host, port)).await?;
    tracing::info!("control plane on http://{host}:{port}");
    axum::serve(listener, app).await?;
    Ok(())
}

/// 现在这份策略。
async fn get_policy(State(api): State<Arc<Api>>) -> Json<PolicyInfo> {
    Json(PolicyInfo {
        source: api.store.read(),
        path: api.store.path().display().to_string(),
        updated_at: api.store.updated_at().and_then(|t| t.parse().ok()),
    })
}

/// 存一份新的。**编译不过不存。**
async fn put_policy(
    State(api): State<Arc<Api>>,
    Json(body): Json<PolicySource>,
) -> Result<Json<serde_json::Value>, ApiError> {
    policy::check(&body.source).map_err(|e| ApiError::bad(e.to_string()))?;
    api.store
        .write(&body.source)
        .map_err(|e| ApiError::bad(e.to_string()))?;
    // 让正在跑的引擎换成新的。
    api.engine
        .load_policy(&body.source)
        .map_err(|e| ApiError::bad(e.to_string()))?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// 编译一遍，报不报得出来。
async fn validate_policy(
    State(_api): State<Arc<Api>>,
    Json(body): Json<PolicySource>,
) -> Json<CheckResult> {
    match policy::check(&body.source) {
        Ok(()) => Json(CheckResult { ok: true, error: None }),
        Err(error) => Json(CheckResult {
            ok: false,
            error: Some(error.to_string()),
        }),
    }
}

/// 拿一段 body 试跑。
///
/// **在一个一次性的引擎里跑** —— 试跑不该动正在跑的那个。
async fn test_policy(
    State(api): State<Arc<Api>>,
    Json(body): Json<TestBody>,
) -> Json<TestResult> {
    let source = body.source.unwrap_or_else(|| api.store.read());
    let engine = match PolicyEngine::new(64 << 20) {
        Ok(engine) => engine,
        Err(error) => {
            return Json(TestResult {
                action: None,
                error: Some(error.to_string()),
            })
        }
    };
    engine.set_instruction_guard(10_000);
    if let Err(error) = engine.load_policy(&source) {
        return Json(TestResult {
            action: None,
            error: Some(error.to_string()),
        });
    }
    match engine.run_on_request(&body.body) {
        Ok(action) => Json(TestResult {
            action: Some(action),
            error: None,
        }),
        Err(error) => Json(TestResult {
            action: None,
            error: Some(error.to_string()),
        }),
    }
}

/// 会拦人的规则。
async fn get_rules(State(_api): State<Arc<Api>>) -> Json<Vec<Rule>> {
    Json(
        myapigw_core::scan::rules()
            .into_iter()
            .map(|(name, pattern)| Rule {
                name: name.to_string(),
                pattern: pattern.to_string(),
            })
            .collect(),
    )
}

/// 今天的审计汇总。
///
/// `?day=YYYY-MM-DD` 可以看别的日子。
async fn audit_summary(
    State(api): State<Arc<Api>>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Json<DaySummary> {
    let day = query
        .get("day")
        .cloned()
        .unwrap_or_else(audit::today);
    Json(
        api.audit
            .summary(&day)
            .unwrap_or_else(|e| {
                tracing::warn!("审计汇总读不出来：{e}");
                DaySummary::default()
            }),
    )
}

/// 配额。
async fn get_quota(State(api): State<Arc<Api>>) -> Json<Vec<Quota>> {
    Json(
        api.quota
            .snapshot()
            .into_iter()
            .map(|(key, limit, used)| Quota {
                key,
                limit: (limit != u64::MAX).then_some(limit),
                used,
            })
            .collect(),
    )
}
