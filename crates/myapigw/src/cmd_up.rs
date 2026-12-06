//! `myapigw up` —— 个人本地 Broker。
//!
//! 透明反向代理：`/{provider}/{*rest}` → 上游白名单（`myapigw_core::providers`）。
//! 每个请求：扫描 → 策略判定 → 转发（SSE 流式透传）→ 审计 →（拦截时）桌面告警。
//! 客户端把 SDK 的 base URL 指向 `http://127.0.0.1:8410/<provider>` 即可。

use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use axum::{
    body::{to_bytes, Body},
    extract::{Path, RawQuery, State},
    http::{header, HeaderMap, HeaderName, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{any, get, post},
    Json, Router,
};
use myapigw_core::audit::{AuditEvent, AuditSink};
use myapigw_core::events::{BlockEvent, EventRing};
use myapigw_core::policy::{PolicyEngine, PolicyStore, Verdict};
use myapigw_core::providers;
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
    /// 最近拦截（桌面告警轮询这里）。
    events: Arc<EventRing>,
    /// 转发用的 HTTP 客户端。
    client: reqwest::Client,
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

    // 网关自己就是代理 —— 别再被环境变量里的 http_proxy 劫一道。
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .no_proxy()
        .build()?;

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/inspect", post(inspect))
        .route("/api/events", get(events))
        .route("/api/providers", get(list_providers))
        .route("/{provider}/{*rest}", any(proxy))
        .with_state(Arc::new(Broker {
            engine: Arc::new(engine),
            audit,
            events: Arc::new(EventRing::new()),
            client,
        }));

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    tracing::info!("local broker on http://127.0.0.1:{port}（/<provider>/... 代理到上游；GET /api/providers 看清单）");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn inspect(
    State(broker): State<Arc<Broker>>,
    Json(req): Json<InspectReq>,
) -> Json<InspectRes> {
    let verdict = broker
        .engine
        .run_on_request_verdict(&req.body)
        .unwrap_or_else(|e| Verdict {
            action: format!("error: {e}"),
            message: None,
        });

    // 每一个判定都留下一条审计 —— 这是"研发全链路审计"的起点。
    let mut event = AuditEvent::new("local", "/inspect", &verdict.action);
    event.bytes_in = req.body.len() as u64;
    broker.audit.record(event);

    // 拦下的推进事件环 —— 托盘在轮询 /api/events，会把它弹成桌面通知。
    if verdict.action == "deny" {
        broker
            .events
            .push("local", "/inspect", verdict.message.clone());
    }

    Json(InspectRes {
        action: verdict.action,
    })
}

/// `?after=<seq>` 之后的拦截事件 —— 托盘每几秒来问一次。
async fn events(
    State(broker): State<Arc<Broker>>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Json<Vec<BlockEvent>> {
    let after = query
        .get("after")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    Json(broker.events.after(after))
}

/// 上游白名单。
async fn list_providers() -> Json<Vec<serde_json::Value>> {
    Json(
        providers::PROVIDERS
            .iter()
            .map(|p| {
                serde_json::json!({
                    "name": p.name,
                    "category": p.category.as_str(),
                    "base": p.base(),
                })
            })
            .collect(),
    )
}

/// 请求体上限（出站扫描要缓冲全文；响应是流式，不缓冲）。
const MAX_BODY: usize = 16 << 20;

/// 透明代理：`/{provider}/{*rest}` → 白名单上游。
///
/// 顺序：策略判定（deny 在这里就停，根本不会碰到上游）→ 转发 → 流式回传 → 审计。
async fn proxy(
    State(broker): State<Arc<Broker>>,
    Path((provider, rest)): Path<(String, String)>,
    method: Method,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let started = Instant::now();
    let Some(upstream) = providers::find(&provider) else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": format!("未知 provider：{provider}"),
                "hint": "GET /api/providers 看白名单",
            })),
        )
            .into_response();
    };

    let body = match to_bytes(body, MAX_BODY).await {
        Ok(b) => b,
        Err(_) => {
            return (StatusCode::PAYLOAD_TOO_LARGE, "request body too large").into_response()
        }
    };

    // 出站方向先过策略。body 不一定是 UTF-8（比如文件上传），
    // 用 lossy 转换 —— Secret 模式都是 ASCII，不受影响。
    let text = String::from_utf8_lossy(&body);
    let verdict = broker
        .engine
        .run_on_request_verdict(&text)
        .unwrap_or_else(|e| Verdict {
            action: format!("error: {e}"),
            message: None,
        });
    let denied = verdict.action == "deny";

    let mut event = AuditEvent::new(
        upstream.name,
        &format!("/{rest}"),
        if denied { "deny" } else { "allow" },
    );
    event.model = extract_model(&headers, &body);
    event.bytes_in = body.len() as u64;

    if denied {
        event.latency_ms = Some(started.elapsed().as_millis() as u32);
        broker.events.push(upstream.name, &format!("/{rest}"), verdict.message.clone());
        broker.audit.record(event);
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": verdict.message.unwrap_or_else(|| "blocked by policy".to_string()),
            })),
        )
            .into_response();
    }

    // 转发到上游。
    let mut url = format!("{}/{}", upstream.base(), rest);
    if let Some(q) = &query {
        url = format!("{url}?{q}");
    }
    let mut req = broker.client.request(method, &url);
    for (name, value) in headers.iter() {
        if is_hop_by_hop(name) || *name == header::HOST || *name == header::CONTENT_LENGTH {
            continue;
        }
        req = req.header(name, value);
    }
    let upstream_res = match req.body(body).send().await {
        Ok(res) => res,
        Err(error) => {
            event.latency_ms = Some(started.elapsed().as_millis() as u32);
            broker.audit.record(event);
            return (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": format!("上游连不上：{error}") })),
            )
                .into_response();
        }
    };

    let status = upstream_res.status();
    event.bytes_out = upstream_res.content_length().unwrap_or(0);
    event.latency_ms = Some(started.elapsed().as_millis() as u32);
    broker.audit.record(event);

    // 流式回传（SSE 不缓冲）。content-length 丢掉，让 hyper 自己定帧。
    let out_headers: Vec<(HeaderName, axum::http::HeaderValue)> = upstream_res
        .headers()
        .iter()
        .filter(|(name, _)| !is_hop_by_hop(name) && **name != header::CONTENT_LENGTH)
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let mut res = Response::new(Body::from_stream(upstream_res.bytes_stream()));
    *res.status_mut() = status;
    for (name, value) in out_headers {
        res.headers_mut().append(name, value);
    }
    res
}

/// 从 JSON body 里掏 model 字段（best-effort，掏不到就算）。
fn extract_model(headers: &HeaderMap, body: &[u8]) -> Option<String> {
    let content_type = headers.get(header::CONTENT_TYPE)?.to_str().ok()?;
    if !content_type.contains("json") {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    value.get("model")?.as_str().map(str::to_string)
}

/// hop-by-hop 头不转发（RFC 9110 §7.6.1；keep-alive 不在 http crate 的常量里，按名字比）。
fn is_hop_by_hop(name: &HeaderName) -> bool {
    *name == header::CONNECTION
        || name.as_str() == "keep-alive"
        || *name == header::PROXY_AUTHENTICATE
        || *name == header::PROXY_AUTHORIZATION
        || *name == header::TE
        || *name == header::TRAILER
        || *name == header::TRANSFER_ENCODING
        || *name == header::UPGRADE
}
