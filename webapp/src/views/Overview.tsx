// 概览 —— 一眼看到现在的样子。

import { useEffect, useState } from "react";
import { getAuditSummary, getHealth, type DaySummary } from "../api";

/** 流量看着像人话。 */
function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

export default function Overview() {
  const [health, setHealth] = useState("检查中…");
  const [audit, setAudit] = useState<DaySummary | null>(null);

  useEffect(() => {
    getHealth()
      .then(setHealth)
      .catch(() => setHealth("连不上"));
    const load = () => getAuditSummary().then(setAudit);
    load();
    // 每 10 秒刷新一次 —— 审计是活的。
    const timer = setInterval(load, 10_000);
    return () => clearInterval(timer);
  }, []);

  return (
    <section className="page">
      <div className="page-head">
        <div>
          <h2>概览</h2>
          <p className="muted">本地优先的 AI 与 GitHub API 安全审计与策略网关。</p>
        </div>
      </div>

      <div className="cards">
        <div className="card">
          <h2>控制面</h2>
          <p>{health}</p>
        </div>
        <div className="card">
          <h2>今日调用</h2>
          <p>{audit ? audit.calls.toLocaleString("zh-CN") : "—"}</p>
        </div>
        <div className="card">
          <h2>今日阻断</h2>
          <p className={audit && audit.blocked > 0 ? "danger" : undefined}>
            {audit ? audit.blocked.toLocaleString("zh-CN") : "—"}
          </p>
        </div>
      </div>

      {audit && Object.keys(audit.by_provider).length > 0 && (
        <table className="table">
          <thead>
            <tr>
              <th>上游</th>
              <th>调用</th>
              <th>阻断</th>
              <th>流量</th>
            </tr>
          </thead>
          <tbody>
            {Object.entries(audit.by_provider).map(([name, row]) => (
              <tr key={name}>
                <td>
                  <code>{name}</code>
                </td>
                <td>{row.calls.toLocaleString("zh-CN")}</td>
                <td className={row.blocked > 0 ? "danger" : undefined}>
                  {row.blocked.toLocaleString("zh-CN")}
                </td>
                <td>{formatBytes(row.bytes)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <p className="muted small">
        数据来自审计归档（Parquet，按天和上游分区）。
      </p>
    </section>
  );
}
