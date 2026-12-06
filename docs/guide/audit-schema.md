# 审计 Schema

审计事件归档为 **ZSTD 压缩、Hive 分区**（`dt=YYYY-MM-DD/provider=<p>/`）的 Parquet，
可直接用 DuckDB 或任何列式分析器查询。

Schema 是长期契约（实现：`crates/core/src/audit.rs`），核心列：

| 列 | 类型 | 说明 |
| --- | --- | --- |
| ts | timestamp[us, UTC] | 事件时间 |
| event_id | binary(16) | UUIDv7 |
| session_id | utf8 | 客户端会话 |
| virtual_key_id | utf8 | 员工虚拟密钥（个人版为空） |
| provider | utf8 | `llm` / `github` / …（分区键） |
| model | utf8 | 模型名或 API 名 |
| endpoint | utf8 | 上游端点 |
| direction | utf8 | `outbound` / `inbound` |
| action | utf8 | `allow` / `block` / `mask` / `reroute` |
| rule_ids | list&lt;uint16&gt; | 命中的规则 id |
| tokens_in / tokens_out | uint32 | LLM token 计数 |
| bytes_in / bytes_out | uint64 | 流量体积 |
| latency_ms | uint32 | 上游耗时 |
| payload_ref | utf8 | 本地归档原文引用（默认空 = 不留原文） |
| attrs | map&lt;utf8, utf8&gt; | 稀疏动态属性 |
