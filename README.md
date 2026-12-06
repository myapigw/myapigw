# MyAPIGW

**Local-first AI & GitHub API security gateway.**
本地优先的 AI 与 GitHub API 安全审计与策略网关。

- 官网：<https://myapigw.github.io/>（[中文](https://myapigw.github.io/zh/)）
- 状态：早期开发中（v0 骨架）。

## Monorepo 结构

```
crates/
  core/      # myapigw-core：扫描原语 / Luau 策略引擎 / 审计 Schema / 配额
  myapigw/   # Server + CLI 合一单二进制（up / serve）
app/         # MyAPIGW Desktop（Tauri 托盘，独立 workspace）
webapp/      # 控制台前端（Vite + React + TS，产物内嵌进 server 与桌面端）
docs/        # 官网与文档（VitePress）
npm/         # npm 分发（OIDC workflow 发布）
jsr/         # JSR 分发（暂缓）
```

## 构建与运行

```bash
# 前端产物（serve 内嵌 Web UI 需要）
npm --prefix webapp install && npm --prefix webapp run build

# 单二进制
cargo build --release -p myapigw

# 个人本地 Broker
./target/release/myapigw up

# 企业控制面（内嵌 Web UI）
./target/release/myapigw serve

# 测试
cargo test
```

桌面端与文档站见 `app/README.md` 与 `docs/`。

## 包名保留 / Package name reservation

| Registry | Name | 目录 |
| --- | --- | --- |
| crates.io | `myapigw` | `crates/myapigw` |
| npm | `myapigw` | `npm/` |
| JSR | `@myapigw/myapigw`（暂缓发布） | `jsr/` |
