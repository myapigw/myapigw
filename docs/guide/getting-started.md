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

# 企业自托管控制面（内嵌 Web UI）
myapigw serve
# 打开 http://127.0.0.1:8420
```

## 把 SDK 指向网关

Broker 是透明反向代理：`http://127.0.0.1:8410/<provider>/<原始路径>`。
把 SDK 的 base URL 换过来即可，其余什么都不用改：

| Provider | base URL 示例 |
| --- | --- |
| OpenAI | `http://127.0.0.1:8410/openai/v1` |
| Anthropic | `http://127.0.0.1:8410/anthropic` |
| DeepSeek | `http://127.0.0.1:8410/deepseek` |
| GitHub | `http://127.0.0.1:8410/github` |
| Hugging Face | `http://127.0.0.1:8410/hf` |

全部 24 个上游（LLM 17 / GitHub 4 / HF 2 / SaaS 1）见
`curl http://127.0.0.1:8410/api/providers`。每个请求经过：
策略判定（Secret 命中直接 403）→ 转发（SSE 流式透传）→ 本地审计归档。

```bash
# 试一把策略判定（v0 演示端点）
curl -X POST http://127.0.0.1:8410/inspect \
  -H 'content-type: application/json' \
  -d '{"body":"token = ghp_xxx"}'
# => {"action":"deny"}
```
