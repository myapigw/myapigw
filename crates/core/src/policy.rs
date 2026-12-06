//! Luau 沙盒策略引擎（mlua vendored，无 JIT，兼容 Mac App Store 审核）。
//!
//! 宿主强制预算：内存上限 + 指令 tick 熔断；策略拿不到 io/os/ffi。
//! 宿主 API 的完整契约（ctx.scan / pii / action / quota / audit）逐版本落地，
//! 当前实现 request.body 与 scan.secrets 两个最小切面。

use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};

use mlua::{Lua, Table};
use thiserror::Error;

/// 策略引擎错误。
#[derive(Debug, Error)]
pub enum PolicyError {
    /// Luau 运行时错误。
    #[error("lua runtime error: {0}")]
    Lua(#[from] mlua::Error),
}

/// 沙盒化的 Luau 策略引擎。
pub struct PolicyEngine {
    lua: Lua,
}

impl PolicyEngine {
    /// 创建引擎并施加内存上限。
    pub fn new(memory_limit_bytes: usize) -> Result<Self, PolicyError> {
        let lua = Lua::new();
        lua.set_memory_limit(memory_limit_bytes)?;
        Ok(Self { lua })
    }

    /// 指令级熔断：每 tick 计数一次，超过 max_ticks 即中断策略执行。
    pub fn set_instruction_guard(&self, max_ticks: u32) {
        let ticks = Arc::new(AtomicU32::new(0));
        self.lua.set_interrupt(move |_| {
            if ticks.fetch_add(1, Ordering::Relaxed) >= max_ticks {
                return Err(mlua::Error::RuntimeError(
                    "policy instruction budget exceeded".into(),
                ));
            }
            Ok(mlua::VmState::Continue)
        });
    }

    /// 加载策略源码（定义 on_request / on_response 全局函数）。
    pub fn load_policy(&self, source: &str) -> Result<(), PolicyError> {
        self.lua.load(source).exec()?;
        Ok(())
    }

    /// 以给定 body 构造 ctx 并调用策略的 on_request，返回 action 字符串。
    pub fn run_on_request(&self, body: &str) -> Result<String, PolicyError> {
        let ctx = self.build_ctx(body)?;
        let f: mlua::Function = self.lua.globals().get("on_request")?;
        let res: Table = f.call(ctx)?;
        Ok(res.get("action")?)
    }

    fn build_ctx(&self, body: &str) -> Result<Table, PolicyError> {
        let ctx = self.lua.create_table()?;
        let request = self.lua.create_table()?;
        request.set("body", body)?;
        ctx.set("request", request)?;

        let scan = self.lua.create_table()?;
        let scanner = Arc::new(crate::scan::SecretScanner::new());
        scan.set(
            "secrets",
            self.lua.create_function(move |lua, s: String| {
                let hits = scanner.scan(s.as_bytes());
                let out = lua.create_table()?;
                for (i, h) in hits.iter().enumerate() {
                    let t = lua.create_table()?;
                    t.set("rule", h.rule)?;
                    t.set("start", h.start)?;
                    t.set("end", h.end)?;
                    out.set(i + 1, t)?;
                }
                Ok(out)
            })?,
        )?;
        ctx.set("scan", scan)?;
        Ok(ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY: &str = r#"
        function on_request(ctx)
          local hits = ctx.scan.secrets(ctx.request.body)
          if #hits > 0 then
            return { action = "deny" }
          end
          return { action = "allow" }
        end
    "#;

    #[test]
    fn denies_secret_and_allows_clean() {
        let e = PolicyEngine::new(16 << 20).unwrap();
        e.load_policy(POLICY).unwrap();
        assert_eq!(e.run_on_request("key = ghp_abc").unwrap(), "deny");
        assert_eq!(e.run_on_request("nothing here").unwrap(), "allow");
    }
}
