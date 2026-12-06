//! 最近拦截事件的内存环 —— 托盘的桌面告警从这里拿。
//!
//! Broker 和托盘是两个进程（Broker 由 launchd 托管），所以托盘通过
//! `GET /api/events?after=<seq>` 轮询。**事件里没有请求体** —— 隐私边界：
//! 告警只需要"什么时候、哪个上游、命中了哪条规则"。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// 一条给托盘看的拦截事件。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BlockEvent {
    /// 序号（单调递增，轮询的游标）。
    pub seq: u64,
    /// 什么时候（微秒 since epoch）。
    pub ts_micros: i64,
    /// 上游是谁。
    pub provider: String,
    /// 打到哪个端点。
    pub endpoint: String,
    /// 策略给的原因（比如命中了哪条规则）。
    pub detail: Option<String>,
}

/// 容量：够托盘补一轮最近的，又不至于把内存当日志用。
const CAPACITY: usize = 256;

/// 最近拦截事件的环。
#[derive(Default)]
pub struct EventRing {
    next: AtomicU64,
    inner: Mutex<VecDeque<BlockEvent>>,
}

impl EventRing {
    /// 空环。
    pub fn new() -> Self {
        Self::default()
    }

    /// 记一条，返回它的序号。
    pub fn push(&self, provider: &str, endpoint: &str, detail: Option<String>) -> u64 {
        let seq = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let mut ring = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if ring.len() >= CAPACITY {
            ring.pop_front();
        }
        ring.push_back(BlockEvent {
            seq,
            ts_micros: crate::audit::AuditEvent::now_micros(),
            provider: provider.to_string(),
            endpoint: endpoint.to_string(),
            detail,
        });
        seq
    }

    /// `after` 之后的事件（seq 严格大于），按序号升序。
    pub fn after(&self, after: u64) -> Vec<BlockEvent> {
        let ring = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        ring.iter().filter(|e| e.seq > after).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_returns_only_newer_events() {
        let ring = EventRing::new();
        let first = ring.push("local", "/inspect", Some("github-pat".into()));
        ring.push("local", "/inspect", None);
        assert_eq!(ring.after(first).len(), 1);
        assert_eq!(ring.after(0).len(), 2);
        assert!(ring.after(u64::MAX).is_empty());
    }

    #[test]
    fn the_ring_is_bounded() {
        let ring = EventRing::new();
        for _ in 0..(CAPACITY + 10) {
            ring.push("local", "/inspect", None);
        }
        assert_eq!(ring.after(0).len(), CAPACITY);
    }
}
