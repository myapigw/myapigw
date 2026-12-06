//! myapigw-core — MyAPIGW 的核心逻辑。
//!
//! - [`scan`]：多模 Secret 扫描（Aho-Corasick）
//! - [`policy`]：Luau 沙盒策略引擎（mlua vendored，无 JIT）
//! - [`audit`]：Parquet 审计 Schema（长期契约）与归档写入
//! - [`quota`]：内存态配额（DashMap 分片）

pub mod audit;
pub mod policy;
pub mod quota;
pub mod scan;

/// Crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
