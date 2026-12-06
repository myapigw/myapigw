# Lua 策略

策略即代码：一个 Lua（Luau）文件定义 `on_request` / `on_response` 两个钩子，
在沙盒中执行（无 io/os，内存与指令数有宿主强制上限）。

## 示例：高危 Secret 硬阻断

```lua
function on_request(ctx)
  local hits = ctx.scan.secrets(ctx.request.body)
  if #hits > 0 then
    return { action = "deny", code = 403, message = "secret detected: " .. hits[1].rule }
  end
  return { action = "allow" }
end
```

## ctx 表面（随版本逐步落地）

| API | 语义 | 状态 |
| --- | --- | --- |
| `ctx.request.body` | 出站请求体（可改写） | v0 已可用 |
| `ctx.scan.secrets(s)` | Aho-Corasick 多模 Secret 扫描 | v0 已可用 |
| `ctx.scan.pii(s)` / `ctx.scan.entropy(s)` | PII / 信息熵 | 路线图 |
| `ctx.pii.mask(s)` / `ctx.pii.restore(s)` | 可逆脱敏与流式还原 | 路线图 |
| `ctx.action.route(url)` | 改道内网本地模型（Ollama / vLLM） | 路线图 |
| `ctx.quota.consume(key, n)` | 内存态配额扣减 | 路线图 |
| `ctx.audit.event(kind, attrs)` | 写审计事件 | 路线图 |
