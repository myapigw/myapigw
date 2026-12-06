# MyAPIGW

**Local-first AI & GitHub API security gateway.**
本地优先的 AI 与 GitHub API 安全审计与策略网关。

- 官网：<https://myapigw.github.io/>（[中文](https://myapigw.github.io/zh/)）
- 状态：早期开发中。本仓库目前仅包含包名占位，代码即将入驻。

## 包名保留 / Package name reservation

| Registry | Name | 目录 |
| --- | --- | --- |
| crates.io | `myapigw` | `crates/myapigw` |
| npm | `myapigw` | `npm/` |
| JSR | `@myapigw/myapigw`（暂缓发布） | `jsr/` |

## 计划中的 Monorepo 结构

```
crates/    # Rust 核心库与 CLI/Server 合一单二进制
app/       # MyAPIGW Desktop（Tauri，托盘常驻）
webapp/    # 控制台前端（同时内嵌进服务端与桌面端）
docs/      # 官网与文档
npm/       # npm 分发
jsr/       # JSR 分发
```
