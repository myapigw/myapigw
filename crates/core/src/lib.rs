//! myapigw-core — MyAPIGW 的核心逻辑。
//!
//! - [`scan`]：多模 Secret 扫描（Aho-Corasick）
//! - [`policy`]：Luau 沙盒策略引擎（mlua vendored，无 JIT）
//! - [`audit`]：Parquet 审计 Schema（长期契约）与归档写入
//! - [`quota`]：内存态配额（DashMap 分片）
//! - [`events`]：最近拦截事件的内存环（桌面告警的数据源）
//! - [`providers`]：上游白名单表（LLM / GitHub / HF / SaaS 各批）
//! - [`service`]：launchd 托管（桌面端与 CLI 共用）

pub mod audit;
pub mod events;
pub mod policy;
pub mod providers;
pub mod quota;
pub mod scan;
// 只有 macOS 有 launchd。这个模块在别的平台上是空的 —— 不是因为不需要
// 托管，而是因为那边的托管形态（systemd）是另一套东西（阶段 3）。
#[cfg(target_os = "macos")]
pub mod service;

/// Crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
