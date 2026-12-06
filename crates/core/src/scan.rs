//! 多模 Secret 扫描（Aho-Corasick）。
//!
//! v0 内置最小高危前缀集；商业规则库后续以签名包热更新下发。

use aho_corasick::AhoCorasick;

/// 一次命中。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// 命中的规则名。
    pub rule: &'static str,
    /// 命中区间（字节偏移）。
    pub start: usize,
    /// 命中区间结束（字节偏移，不含）。
    pub end: usize,
}

/// 内置规则：(规则名, 模式串)。
const BUILTIN_RULES: &[(&str, &str)] = &[
    ("aws-access-key", "AKIA"),
    ("github-pat", "ghp_"),
    ("github-fine-grained-pat", "github_pat_"),
    ("openai-project-key", "sk-proj-"),
    ("anthropic-key", "sk-ant-"),
    ("slack-bot-token", "xoxb-"),
    ("private-key-block", "-----BEGIN"),
];

/// 内置规则：(规则名, 模式串)。
///
/// 这些是产品的一部分 —— 控制面要把它们列出来给人看，
/// 「哪条规则命中了」得有个说法。
pub fn rules() -> Vec<(&'static str, &'static str)> {
    BUILTIN_RULES.to_vec()
}

/// Aho-Corasick 多模扫描器。
pub struct SecretScanner {
    ac: AhoCorasick,
}

impl SecretScanner {
    /// 用内置规则集构建。
    pub fn new() -> Self {
        let patterns: Vec<&str> = BUILTIN_RULES.iter().map(|(_, p)| *p).collect();
        let ac = AhoCorasick::new(patterns).expect("builtin patterns must compile");
        Self { ac }
    }

    /// 扫描字节流，返回全部命中。
    pub fn scan(&self, haystack: &[u8]) -> Vec<Hit> {
        self.ac
            .find_iter(haystack)
            .map(|m| Hit {
                rule: BUILTIN_RULES[m.pattern().as_usize()].0,
                start: m.start(),
                end: m.end(),
            })
            .collect()
    }

    /// 是否命中（短路版，给热路径用）。
    pub fn is_hit(&self, haystack: &[u8]) -> bool {
        self.ac.is_match(haystack)
    }
}

impl Default for SecretScanner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_github_pat() {
        let s = SecretScanner::new();
        let hits = s.scan(b"token = ghp_abcdef123456");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule, "github-pat");
    }

    #[test]
    fn clean_text_passes() {
        let s = SecretScanner::new();
        assert!(s.scan(b"hello world").is_empty());
        assert!(!s.is_hit(b"hello world"));
    }
}
