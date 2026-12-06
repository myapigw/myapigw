//! 内存态配额（DashMap 分片，读路径无全局锁）。
//!
//! 员工/部门维度在控制面展开；单机版以虚拟 key 或会话为 key。

use std::sync::atomic::{AtomicU64, Ordering};

use dashmap::DashMap;

/// 内存态配额追踪器。
#[derive(Default)]
pub struct QuotaTracker {
    limits: DashMap<String, u64>,
    used: DashMap<String, AtomicU64>,
}

impl QuotaTracker {
    /// 创建空追踪器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设定某个 key 的配额上限。
    pub fn set_limit(&self, key: &str, limit: u64) {
        self.limits.insert(key.to_owned(), limit);
    }

    /// 尝试扣减 n；超限返回 false（硬熔断语义）。
    ///
    /// v0 实现：先加后判、超了回退；并发下的精确语义后续打磨。
    pub fn consume(&self, key: &str, n: u64) -> bool {
        let limit = self.limits.get(key).map(|v| *v).unwrap_or(u64::MAX);
        let entry = self.used.entry(key.to_owned()).or_default();
        let prev = entry.fetch_add(n, Ordering::Relaxed);
        if prev + n > limit {
            entry.fetch_sub(n, Ordering::Relaxed);
            return false;
        }
        true
    }

    /// 当前用量。
    pub fn usage(&self, key: &str) -> u64 {
        self.used.get(key).map(|v| v.load(Ordering::Relaxed)).unwrap_or(0)
    }

    /// 所有 key 的（上限, 已用）。
    ///
    /// 控制面要画配额表 —— 有上限但没用过的 key 也要列出来，
    /// 「还没用」和「没有配额」是两件事。
    pub fn snapshot(&self) -> Vec<(String, u64, u64)> {
        let mut out: Vec<(String, u64, u64)> = self
            .limits
            .iter()
            .map(|entry| {
                let key = entry.key().clone();
                let limit = *entry.value();
                let used = self.usage(&key);
                (key, limit, used)
            })
            .collect();
        // 用过但没设上限的，也要看得见。
        for entry in self.used.iter() {
            let key = entry.key().clone();
            if !out.iter().any(|(k, _, _)| *k == key) {
                out.push((key, u64::MAX, entry.load(Ordering::Relaxed)));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_stops_at_limit() {
        let q = QuotaTracker::new();
        q.set_limit("vk-alice", 10);
        assert!(q.consume("vk-alice", 6));
        assert!(q.consume("vk-alice", 4));
        assert!(!q.consume("vk-alice", 1));
        assert_eq!(q.usage("vk-alice"), 10);
    }
}
