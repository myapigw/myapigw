# 架构

MyAPIGW 是本地优先（Local-first）的安全网关：数据面全部本地直转，没有云端中转。

## 数据面

- 默认监听 `127.0.0.1`，零配置秒启；
- 每次 LLM / GitHub API 调用经过：**扫描 → 策略判定 →（可选）脱敏/改道 → 透传 → 审计**；
- 审计事件写本地热存储，后台归档为 ZSTD 压缩、Hive 分区的 Parquet。

## 引擎分层

| 层 | 技术 | 职责 |
| --- | --- | --- |
| 原语层 | Rust（Aho-Corasick / DFA / 信息熵） | 亚毫秒级内容扫描 |
| 策略层 | Luau（mlua vendored，无 JIT 沙盒） | 可编程判定：阻断 / 脱敏 / 改道 |
| 配额层 | DashMap 内存态计数 | 员工 / 部门配额硬熔断 |
| 存储层 | SQLite / 日志 → Parquet 归档 | 热数据本地，重分析解耦 |

## 交付形态

- `myapigw` 单二进制：`up`（个人本地 Broker）/ `serve`（企业控制面，内嵌 Web UI）；
- MyAPIGW Desktop（Tauri）：托盘常驻与桌面拦截告警。
