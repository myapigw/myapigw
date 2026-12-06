//! Luau 沙盒策略引擎（mlua vendored，无 JIT，兼容 Mac App Store 审核）。
//!
//! 宿主强制预算：内存上限 + 指令 tick 熔断；策略拿不到 io/os/ffi。
//! 宿主 API 的完整契约（ctx.scan / pii / action / quota / audit）逐版本落地，
//! 当前实现 request.body 与 scan.secrets 两个最小切面。

use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicU32, Ordering},
    Arc,
};

use mlua::{Lua, Table};
use thiserror::Error;

/// 默认策略：高危 Secret 硬阻断。
///
/// 放在 core 里，是因为**Broker 和控制面用的是同一份策略** ——
/// 控制面上改的、Broker 跑的是同一个文件。
pub const DEFAULT_POLICY: &str = r#"
function on_request(ctx)
  local hits = ctx.scan.secrets(ctx.request.body)
  if #hits > 0 then
    return { action = "deny", code = 403, message = "secret detected: " .. hits[1].rule }
  end
  return { action = "allow" }
end
"#;

/// 策略引擎错误。
#[derive(Debug, Error)]
pub enum PolicyError {
    /// Luau 运行时错误。
    #[error("lua runtime error: {0}")]
    Lua(#[from] mlua::Error),
    /// 磁盘上的事。
    #[error("{0}")]
    Io(std::io::Error),
}

/// on_request 的完整判定。
#[derive(Debug, Clone)]
pub struct Verdict {
    /// allow / deny / …
    pub action: String,
    /// 策略给的原因（deny 的时候一般会有）。
    pub message: Option<String>,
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
    ///
    /// 编译错误里的位置要指向**用户的策略**，不是指向 Rust 的源码 ——
    /// 所以给这个 chunk 起个名字。
    pub fn load_policy(&self, source: &str) -> Result<(), PolicyError> {
        let chunk = self.lua.load(source).set_name("policy");
        chunk.exec()?;
        Ok(())
    }

    /// 以给定 body 构造 ctx 并调用策略的 on_request，返回 action 字符串。
    pub fn run_on_request(&self, body: &str) -> Result<String, PolicyError> {
        Ok(self.run_on_request_verdict(body)?.action)
    }

    /// 同 [`run_on_request`](Self::run_on_request)，但拿回完整判定（含原因）。
    pub fn run_on_request_verdict(&self, body: &str) -> Result<Verdict, PolicyError> {
        let ctx = self.build_ctx(body)?;
        let f: mlua::Function = self.lua.globals().get("on_request")?;
        let res: Table = f.call(ctx)?;
        Ok(Verdict {
            action: res.get("action")?,
            message: res.get("message")?,
        })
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


/// 在一个一次性的引擎里编译一遍 —— 用来**校验**，不碰正在跑的那个。
///
/// 这一点很重要：控制面上的人正在改策略，如果校验用的是正在跑的那个引擎，
/// 一段写坏的策略会把网关搞挂。校验必须在一个抛弃的引擎里做。
pub fn check(source: &str) -> Result<(), PolicyError> {
    let engine = PolicyEngine::new(64 << 20)?;
    engine.set_instruction_guard(10_000);
    engine.load_policy(source)?;
    // 策略得定义 on_request —— 光编译过不算数。
    engine.lua.globals().get::<mlua::Function>("on_request")?;
    Ok(())
}

/// 策略存在哪儿。
///
/// 默认 `~/.myapigw/policy.lua`，可以用 `MYAPIGW_DATA_DIR` 换地方
/// （企业部署里那是配置目录）。
#[derive(Debug, Clone)]
pub struct PolicyStore {
    path: PathBuf,
}

impl PolicyStore {
    /// 按环境变量定位置。
    pub fn from_env() -> Self {
        let dir = std::env::var("MYAPIGW_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                PathBuf::from(home).join(".myapigw")
            });
        Self {
            path: dir.join("policy.lua"),
        }
    }

    /// 策略文件在哪。
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 数据目录在哪（策略文件就在它底下）。
    pub fn root(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    /// 读策略。没有就用默认的。
    pub fn read(&self) -> String {
        std::fs::read_to_string(&self.path).unwrap_or_else(|_| DEFAULT_POLICY.to_string())
    }

    /// 存策略。**先校验，编译不过不存。**
    pub fn write(&self, source: &str) -> Result<(), PolicyError> {
        check(source)?;
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&self.path, source)
            .map_err(|e| PolicyError::Io(std::io::Error::new(e.kind(), e.to_string())))
    }

    /// 什么时候改的。
    pub fn updated_at(&self) -> Option<String> {
        let meta = std::fs::metadata(&self.path).ok()?;
        let when = meta.modified().ok()?;
        // 没有 chrono：拼一个够用的时间戳。
        let secs = when.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
        Some(format!("{}", secs))
    }
}
