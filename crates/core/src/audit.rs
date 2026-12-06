//! Parquet 审计 Schema v0 —— 长期契约，改动需在 PR 中显式说明。
//!
//! 分区布局：`dt=YYYY-MM-DD/provider=<p>/`；压缩：ZSTD；
//! 核心定长列 + 稀疏动态属性（attrs MAP，无值存 NULL）。

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use arrow::array::{
    Array, FixedSizeBinaryArray, ListArray, MapArray, RecordBatch, StringArray, StructArray,
    UInt16Array, UInt32Array, UInt64Array,
};
use arrow::buffer::{OffsetBuffer, ScalarBuffer};
use arrow::datatypes::{DataType, Field, Fields, Schema, SchemaRef, TimeUnit};
use thiserror::Error;

/// 审计归档错误。
#[derive(Debug, Error)]
pub enum AuditError {
    /// Arrow 层错误。
    #[error("arrow error: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    /// Parquet 层错误。
    #[error("parquet error: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    /// IO 错误。
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// 审计事件 Schema（v0 契约）。
pub fn schema() -> SchemaRef {
    let attrs_entries = Field::new(
        "entries",
        DataType::Struct(Fields::from(vec![
            Field::new("key", DataType::Utf8, false),
            Field::new("value", DataType::Utf8, true),
        ])),
        false,
    );
    Arc::new(Schema::new(vec![
        Field::new(
            "ts",
            DataType::Timestamp(TimeUnit::Microsecond, Some("UTC".into())),
            false,
        ),
        Field::new("event_id", DataType::FixedSizeBinary(16), false),
        Field::new("session_id", DataType::Utf8, false),
        Field::new("virtual_key_id", DataType::Utf8, true),
        Field::new("provider", DataType::Utf8, false),
        Field::new("model", DataType::Utf8, true),
        Field::new("endpoint", DataType::Utf8, false),
        Field::new("direction", DataType::Utf8, false),
        Field::new("action", DataType::Utf8, false),
        Field::new(
            "rule_ids",
            DataType::List(Arc::new(Field::new("item", DataType::UInt16, true))),
            true,
        ),
        Field::new("tokens_in", DataType::UInt32, true),
        Field::new("tokens_out", DataType::UInt32, true),
        Field::new("bytes_in", DataType::UInt64, false),
        Field::new("bytes_out", DataType::UInt64, false),
        Field::new("latency_ms", DataType::UInt32, true),
        Field::new("payload_ref", DataType::Utf8, true),
        Field::new(
            "attrs",
            DataType::Map(Arc::new(attrs_entries), false),
            true,
        ),
    ]))
}

/// 把一个 RecordBatch 写成 ZSTD 压缩的 Parquet 文件（归档写盘的 v0 形态）。
pub fn write_parquet(path: &Path, batch: &RecordBatch) -> Result<(), AuditError> {
    let file = File::create(path)?;
    let props = parquet::file::properties::WriterProperties::builder()
        .set_compression(parquet::basic::Compression::ZSTD(
            parquet::basic::ZstdLevel::default(),
        ))
        .build();
    let mut writer = parquet::arrow::ArrowWriter::try_new(file, batch.schema(), Some(props))?;
    writer.write(batch)?;
    writer.close()?;
    Ok(())
}


// ---- 事件与归档 ----

/// 一条审计事件。
///
/// 字段和 [`schema`] 一一对应 —— 这是契约，改动要显式说明。
#[derive(Debug, Clone, Default)]
pub struct AuditEvent {
    /// 什么时候（微秒 since epoch）。
    pub ts_micros: i64,
    /// 这次调用的 id（16 字节）。
    pub event_id: [u8; 16],
    /// 会话 id。
    pub session_id: String,
    /// 员工的虚拟密钥 id。
    pub virtual_key_id: Option<String>,
    /// 上游是谁（anthropic / openai / github…）。
    pub provider: String,
    /// 用了哪个模型。
    pub model: Option<String>,
    /// 打到哪个端点。
    pub endpoint: String,
    /// 出站还是入站。
    pub direction: String,
    /// 放行了还是拦下了。
    pub action: String,
    /// 命中的规则。
    pub rule_ids: Option<Vec<u16>>,
    pub tokens_in: Option<u32>,
    pub tokens_out: Option<u32>,
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub latency_ms: Option<u32>,
    /// 大载荷放别处，这里只放个引用。
    pub payload_ref: Option<String>,
    /// 稀疏的动态属性。
    pub attrs: Vec<(String, Option<String>)>,
}

impl AuditEvent {
    /// 现在的时刻（微秒）。
    pub fn now_micros() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_micros() as i64)
            .unwrap_or(0)
    }

    /// 一次调用的骨架。
    pub fn new(provider: &str, endpoint: &str, action: &str) -> Self {
        Self {
            ts_micros: Self::now_micros(),
            event_id: random_id(),
            session_id: String::new(),
            provider: provider.to_string(),
            endpoint: endpoint.to_string(),
            direction: "outbound".to_string(),
            action: action.to_string(),
            ..Default::default()
        }
    }

    /// 这批事件对应的 RecordBatch。
    pub fn to_batch(events: &[AuditEvent]) -> Result<RecordBatch, AuditError> {
        let schema = schema();
        let ids = FixedSizeBinaryArray::try_from_iter(events.iter().map(|e| e.event_id))?;
        let session = StringArray::from_iter_values(events.iter().map(|e| e.session_id.clone()));
        let virtual_key = StringArray::from_iter(events.iter().map(|e| e.virtual_key_id.clone()));
        let provider = StringArray::from_iter_values(events.iter().map(|e| e.provider.clone()));
        let model = StringArray::from_iter(events.iter().map(|e| e.model.clone()));
        let endpoint = StringArray::from_iter_values(events.iter().map(|e| e.endpoint.clone()));
        let direction = StringArray::from_iter_values(events.iter().map(|e| e.direction.clone()));
        let action = StringArray::from_iter_values(events.iter().map(|e| e.action.clone()));

        // rule_ids: list<uint16>
        let mut rule_values = Vec::new();
        let mut rule_offsets = vec![0i32];
        for event in events {
            if let Some(ids) = &event.rule_ids {
                rule_values.extend(ids.iter().copied());
            }
            rule_offsets.push(rule_values.len() as i32);
        }
        let rule_ids = ListArray::new(
            Arc::new(Field::new("item", DataType::UInt16, true)),
            OffsetBuffer::new(ScalarBuffer::from(rule_offsets)),
            Arc::new(UInt16Array::from(rule_values)) as Arc<dyn Array>,
            None,
        );

        let tokens_in = UInt32Array::from_iter(events.iter().map(|e| e.tokens_in));
        let tokens_out = UInt32Array::from_iter(events.iter().map(|e| e.tokens_out));
        let bytes_in = UInt64Array::from_iter(events.iter().map(|e| e.bytes_in));
        let bytes_out = UInt64Array::from_iter(events.iter().map(|e| e.bytes_out));
        let latency = UInt32Array::from_iter(events.iter().map(|e| e.latency_ms));
        let payload_ref = StringArray::from_iter(events.iter().map(|e| e.payload_ref.clone()));

        // attrs: map<string, string?> —— 键是稀疏的，值可以没有。
        let mut keys = Vec::new();
        let mut values = Vec::new();
        let mut offsets = vec![0i32];
        for event in events {
            for (key, value) in &event.attrs {
                keys.push(key.clone());
                values.push(value.clone());
            }
            offsets.push(keys.len() as i32);
        }
        let entries = StructArray::new(
            Fields::from(vec![
                Field::new("key", DataType::Utf8, false),
                Field::new("value", DataType::Utf8, true),
            ]),
            vec![
                Arc::new(StringArray::from_iter_values(keys)) as Arc<dyn Array>,
                Arc::new(StringArray::from_iter(values)) as Arc<dyn Array>,
            ],
            None,
        );
        let attrs = MapArray::new(
            Arc::new(Field::new(
                "entries",
                DataType::Struct(Fields::from(vec![
                    Field::new("key", DataType::Utf8, false),
                    Field::new("value", DataType::Utf8, true),
                ])),
                false,
            )),
            OffsetBuffer::new(ScalarBuffer::from(offsets)),
            entries,
            None,
            false,
        );

        let ts = arrow::array::TimestampMicrosecondArray::from_iter_values(
            events.iter().map(|e| e.ts_micros),
        )
        .with_timezone("UTC");

        Ok(RecordBatch::try_new(
            schema,
            vec![
                Arc::new(ts),
                Arc::new(ids),
                Arc::new(session),
                Arc::new(virtual_key),
                Arc::new(provider),
                Arc::new(model),
                Arc::new(endpoint),
                Arc::new(direction),
                Arc::new(action),
                Arc::new(rule_ids),
                Arc::new(tokens_in),
                Arc::new(tokens_out),
                Arc::new(bytes_in),
                Arc::new(bytes_out),
                Arc::new(latency),
                Arc::new(payload_ref),
                Arc::new(attrs),
            ],
        )?)
    }
}

/// 16 字节的 id。
fn random_id() -> [u8; 16] {
    // 没有 rand 依赖 —— 这里只是要"别重复"，不是密码学。
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut id = [0u8; 16];
    id[..8].copy_from_slice(&nanos.to_le_bytes());
    id[8..].copy_from_slice(&(std::process::id() as u64).to_le_bytes());
    id
}

/// 审计归档的落盘处。
#[derive(Debug)]
pub struct AuditSink {
    root: PathBuf,
    buffer: Mutex<Vec<AuditEvent>>,
    /// 分片计数器 —— 让每次 flush 的文件名都不一样。
    parts: AtomicU64,
}

/// 一天的汇总。
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct DaySummary {
    /// 一共多少次调用。
    pub calls: u64,
    /// 拦下多少次。
    pub blocked: u64,
    /// 总字节（进 + 出）。
    pub bytes: u64,
    /// 按上游分。
    pub by_provider: BTreeMap<String, ProviderSummary>,
}

/// 一个上游的汇总。
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct ProviderSummary {
    pub calls: u64,
    pub blocked: u64,
    pub bytes: u64,
}

impl AuditSink {
    /// 归档落在 `root` 底下。
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            buffer: Mutex::new(Vec::new()),
            parts: AtomicU64::new(0),
        }
    }

    /// 记一条。
    pub fn record(&self, event: AuditEvent) {
        let mut buffer = self.buffer.lock().unwrap_or_else(|e| e.into_inner());
        buffer.push(event);
    }

    /// 攒着的有多少条。
    pub fn pending(&self) -> usize {
        self.buffer.lock().map(|b| b.len()).unwrap_or(0)
    }

    /// 把攒着的写成分区文件。
    ///
    /// 按天和上游分：`dt=YYYY-MM-DD/provider=<p>/part-<微秒>-<序号>.parquet`。
    /// **每次 flush 一个新分片** —— 固定文件名会把同一天前一次 flush 的归档截断掉。
    pub fn flush(&self) -> Result<(), AuditError> {
        let mut buffer = self.buffer.lock().unwrap_or_else(|e| e.into_inner());
        if buffer.is_empty() {
            return Ok(());
        }
        let events = std::mem::take(&mut *buffer);

        let mut by_provider: BTreeMap<String, Vec<AuditEvent>> = BTreeMap::new();
        for event in events {
            by_provider
                .entry(event.provider.clone())
                .or_default()
                .push(event);
        }
        for (provider, events) in by_provider {
            let day = day_of(events[0].ts_micros);
            let dir = self
                .root
                .join(format!("dt={day}"))
                .join(format!("provider={provider}"));
            std::fs::create_dir_all(&dir)?;
            let batch = AuditEvent::to_batch(&events)?;
            let part = format!(
                "part-{}-{}.parquet",
                AuditEvent::now_micros(),
                self.parts.fetch_add(1, Ordering::Relaxed)
            );
            write_parquet(&dir.join(part), &batch)?;
        }
        Ok(())
    }

    /// 某天的汇总。读那天的分区。
    pub fn summary(&self, day: &str) -> Result<DaySummary, AuditError> {
        let mut summary = DaySummary::default();
        let dir = self.root.join(format!("dt={day}"));
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Ok(summary);
        };

        for entry in entries.flatten() {
            // 一个 provider 目录里是若干个 part-*.parquet 分片（每次 flush 一片）。
            let Ok(files) = std::fs::read_dir(entry.path()) else {
                continue;
            };
            for file in files.flatten() {
                let path = file.path();
                if path.extension().and_then(|e| e.to_str()) != Some("parquet") {
                    continue;
                }
                let file = File::open(&path)?;
            let reader =
                parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder::try_new(file)?
                    .with_batch_size(8192)
                    .build()?;
            for batch in reader {
                let batch = batch?;
                let actions: Vec<String> = batch
                    .column_by_name("action")
                    .and_then(|c| c.as_any().downcast_ref::<StringArray>())
                    .map(|a| a.iter().map(|v| v.unwrap_or("").to_string()).collect())
                    .unwrap_or_default();
                let providers: Vec<String> = batch
                    .column_by_name("provider")
                    .and_then(|c| c.as_any().downcast_ref::<StringArray>())
                    .map(|a| a.iter().map(|v| v.unwrap_or("").to_string()).collect())
                    .unwrap_or_default();
                let bytes_in: u64 = batch
                    .column_by_name("bytes_in")
                    .and_then(|c| c.as_any().downcast_ref::<UInt64Array>())
                    .map(|a| a.iter().map(|v| v.unwrap_or(0)).sum())
                    .unwrap_or(0);
                let bytes_out: u64 = batch
                    .column_by_name("bytes_out")
                    .and_then(|c| c.as_any().downcast_ref::<UInt64Array>())
                    .map(|a| a.iter().map(|v| v.unwrap_or(0)).sum())
                    .unwrap_or(0);

                for (i, action) in actions.iter().enumerate() {
                    let blocked = action == "deny";
                    summary.calls += 1;
                    if blocked {
                        summary.blocked += 1;
                    }
                    summary.bytes += bytes_in + bytes_out;
                    let name = providers.get(i).cloned().unwrap_or_default();
                    let entry = summary.by_provider.entry(name).or_default();
                    entry.calls += 1;
                    if blocked {
                        entry.blocked += 1;
                    }
                    entry.bytes += bytes_in + bytes_out;
                }
            }
            }
        }
        Ok(summary)
    }
}

/// 今天的日期（UTC），`YYYY-MM-DD`。
pub fn today() -> String {
    day_of(AuditEvent::now_micros())
}

/// 微秒时间戳 → `YYYY-MM-DD`（UTC）。
pub fn day_of(micros: i64) -> String {
    let seconds = micros.div_euclid(1_000_000);
    let days = seconds.div_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// 天数 → 公历年月日（Howard Hinnant 的算法）。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_a_day() {
        // 2026-12-06T00:00:00Z
        assert_eq!(day_of(1_796_515_200_000_000), "2026-12-06");
        assert_eq!(day_of(0), "1970-01-01");
        // 闰年的 2 月 29 日。
        assert_eq!(day_of(1_709_164_800_000_000), "2024-02-29");
    }

    #[test]
    fn events_become_a_batch() {
        let mut event = AuditEvent::new("anthropic", "/v1/messages", "deny");
        event.session_id = "s1".into();
        event.rule_ids = Some(vec![1, 2]);
        event.attrs = vec![("model".into(), Some("opus".into()))];
        let batch = AuditEvent::to_batch(std::slice::from_ref(&event)).unwrap();
        assert_eq!(batch.num_rows(), 1);
        // 列数和 schema 一样 —— 契约改了这里就得改。
        assert_eq!(batch.num_columns(), schema().fields().len());
    }

    #[test]
    fn flushes_do_not_overwrite_each_other() {
        let dir = std::env::temp_dir().join(format!("myapigw-audit-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let sink = AuditSink::new(&dir);
        sink.record(AuditEvent::new("local", "/inspect", "deny"));
        sink.flush().unwrap();
        // 同一天再 flush 一次 —— 旧的写法会用固定文件名把上一次归档截断掉。
        sink.record(AuditEvent::new("local", "/inspect", "allow"));
        sink.record(AuditEvent::new("local", "/inspect", "deny"));
        sink.flush().unwrap();

        let summary = sink.summary(&today()).unwrap();
        assert_eq!(summary.calls, 3);
        assert_eq!(summary.blocked, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
