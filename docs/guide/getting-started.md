# 快速开始

> 项目处于早期开发阶段（v0 骨架），以下命令反映当前仓库的真实状态。

## 构建

```bash
# 前端产物（服务端内嵌与桌面端共用）
npm --prefix webapp install && npm --prefix webapp run build

# 单二进制（Server / CLI 合一）
cargo build --release -p myapigw
```

## 运行

```bash
# 个人本地 Broker（127.0.0.1 零配置）
myapigw up

# 试一把策略判定（v0 演示端点）
curl -X POST http://127.0.0.1:8410/inspect \
  -H 'content-type: application/json' \
  -d '{"body":"token = ghp_xxx"}'
# => {"action":"deny"}

# 企业自托管控制面（内嵌 Web UI）
myapigw serve
# 打开 http://127.0.0.1:8420
```
