//! Parquet 审计 Schema v0 —— 长期契约，改动需在 PR 中显式说明。
//!
//! 分区布局：`dt=YYYY-MM-DD/provider=<p>/`；压缩：ZSTD；
//! 核心定长列 + 稀疏动态属性（attrs MAP，无值存 NULL）。

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use arrow::array::RecordBatch;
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
