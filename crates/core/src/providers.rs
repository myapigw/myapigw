//! 上游 provider 表 —— 「哪一批 API 走网关」的清单。
//!
//! 静态白名单：代理只转发到表内的 host，表外一律 404 —— 网关不做开放代理
//! （SSRF 边界）。新 provider 在这里加一行就是全部接入工作。

/// 批次。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// LLM 推理 API。
    Llm,
    /// GitHub API 家族。
    Github,
    /// Hugging Face 家族。
    Hf,
    /// 常用 SaaS API。
    Saas,
}

impl Category {
    /// 展示名。
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Llm => "llm",
            Category::Github => "github",
            Category::Hf => "hf",
            Category::Saas => "saas",
        }
    }
}

/// 一个上游。
#[derive(Debug, Clone, Copy)]
pub struct Provider {
    /// 路径段名：客户端把 base URL 指到 `http://127.0.0.1:8410/<name>`。
    pub name: &'static str,
    /// 批次。
    pub category: Category,
    /// 上游 base URL（第一个为默认；其余是等价站，供区域切换）。
    pub bases: &'static [&'static str],
}

impl Provider {
    /// 默认上游。
    pub fn base(&self) -> &'static str {
        self.bases[0]
    }
}

/// 内置表。
pub const PROVIDERS: &[Provider] = &[
    // ---- LLM ----
    Provider { name: "openai", category: Category::Llm, bases: &["https://api.openai.com"] },
    Provider { name: "anthropic", category: Category::Llm, bases: &["https://api.anthropic.com"] },
    Provider { name: "gemini", category: Category::Llm, bases: &["https://generativelanguage.googleapis.com"] },
    Provider { name: "deepseek", category: Category::Llm, bases: &["https://api.deepseek.com"] },
    Provider { name: "moonshot", category: Category::Llm, bases: &["https://api.moonshot.cn"] },
    Provider { name: "zhipu", category: Category::Llm, bases: &["https://open.bigmodel.cn"] },
    Provider { name: "qwen", category: Category::Llm, bases: &["https://dashscope.aliyuncs.com"] },
    Provider { name: "minimax", category: Category::Llm, bases: &["https://api.minimax.chat", "https://api.minimaxi.com"] },
    Provider { name: "openrouter", category: Category::Llm, bases: &["https://openrouter.ai"] },
    Provider { name: "groq", category: Category::Llm, bases: &["https://api.groq.com"] },
    Provider { name: "mistral", category: Category::Llm, bases: &["https://api.mistral.ai"] },
    Provider { name: "xai", category: Category::Llm, bases: &["https://api.x.ai"] },
    Provider { name: "together", category: Category::Llm, bases: &["https://api.together.xyz"] },
    Provider { name: "cohere", category: Category::Llm, bases: &["https://api.cohere.com"] },
    Provider { name: "siliconflow", category: Category::Llm, bases: &["https://api.siliconflow.cn"] },
    Provider { name: "volcengine", category: Category::Llm, bases: &["https://ark.cn-beijing.volces.com"] },
    // 本地模型 —— 敏感代码的改道目标。
    Provider { name: "ollama", category: Category::Llm, bases: &["http://127.0.0.1:11434"] },
    // ---- GitHub ----
    Provider { name: "github", category: Category::Github, bases: &["https://api.github.com"] },
    Provider { name: "github-uploads", category: Category::Github, bases: &["https://uploads.github.com"] },
    Provider { name: "github-raw", category: Category::Github, bases: &["https://raw.githubusercontent.com"] },
    Provider { name: "github-codeload", category: Category::Github, bases: &["https://codeload.github.com"] },
    // ---- Hugging Face ----
    Provider { name: "hf", category: Category::Hf, bases: &["https://huggingface.co"] },
    Provider { name: "hf-inference", category: Category::Hf, bases: &["https://router.huggingface.co", "https://api-inference.huggingface.co"] },
    // ---- 常用 SaaS ----
    // slack：AI agent 的通知通道，xoxb- token 泄露高发。
    // （stripe 曾在此 —— AI 研发链路没有"调 Stripe"的场景，已移出；
    // 防 Stripe 密钥靠扫描规则在 LLM/GitHub 流量里拦，见 issues。）
    Provider { name: "slack", category: Category::Saas, bases: &["https://slack.com"] },
];

/// 按名字查。
pub fn find(name: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_resolvable() {
        for (i, p) in PROVIDERS.iter().enumerate() {
            assert!(
                !PROVIDERS[..i].iter().any(|q| q.name == p.name),
                "duplicate provider name: {}",
                p.name
            );
            assert!(find(p.name).is_some());
        }
    }

    #[test]
    fn bases_are_urls() {
        for p in PROVIDERS {
            assert!(!p.bases.is_empty(), "{} has no base", p.name);
            for base in p.bases {
                assert!(
                    base.starts_with("https://") || base.starts_with("http://127.0.0.1"),
                    "{}: {base} 既不是 https 也不是本地回环",
                    p.name
                );
            }
        }
    }
}
