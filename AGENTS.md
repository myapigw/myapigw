# AGENTS.md

MyAPIGW — 本地优先的 AI 与 GitHub API 安全审计与策略网关（Monorepo）。
本文件只放可公开的结论与工程约定；过程与决策记录在项目私有记忆库。

## 结构

- `crates/core` — myapigw-core：扫描原语（Aho-Corasick）、Luau 策略引擎
  （mlua vendored）、Parquet 审计 Schema、内存态配额（DashMap）
- `crates/myapigw` — `myapigw` 单二进制：`up`（本地 Broker）/ `serve`
  （控制面，rust-embed 内嵌 webapp 产物）
- `app/` — MyAPIGW Desktop（Tauri v2，托盘）；**独立 workspace**，不并入根
  Cargo workspace
- `webapp/` — 控制台前端（Vite + React + TS）；构建产物同时被 server 与桌面端内嵌
- `docs/` — 官网与文档（VitePress）
- `npm/`、`jsr/` — 注册表分发（npm 走 OIDC workflow；JSR 暂缓）

## 常用命令

```bash
cargo check && cargo test          # 根 workspace（core + cli）
npm --prefix webapp run build      # 前端产物 → webapp/dist（serve 内嵌用）
npm --prefix docs run dev          # 文档站本地预览
cd app && npm install && npm run dev   # 桌面端（需 webapp dev server 或产物）
```

## 约定

- Rust 依赖版本集中在根 `Cargo.toml` 的 `[workspace.dependencies]`；edition 2021
- 策略引擎为 Luau 沙盒（无 io/os，内存 + 指令数上限）；宿主 API 契约见
  `docs/guide/policy.md`，按版本逐步落地，不超前实现
- 审计 Schema（`crates/core/src/audit.rs`）是长期契约，改动必须在 PR 中显式说明
- npm 发布只走 `.github/workflows/publish-npm.yml`（OIDC，手动触发）；
  不要在本地 `npm publish`
- `myapigw.github.io` 官网新增页面时同步 `sitemap.xml`
