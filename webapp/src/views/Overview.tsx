// 概览 —— 一眼看到现在的样子。

import { useEffect, useState } from "react";
import { getHealth } from "../api";

export default function Overview() {
  const [health, setHealth] = useState("检查中…");

  useEffect(() => {
    getHealth()
      .then(setHealth)
      .catch(() => setHealth("连不上"));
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
          <p>—</p>
        </div>
        <div className="card">
          <h2>今日阻断</h2>
          <p>—</p>
        </div>
      </div>

      <p className="muted small">
        审计看板与告警随网关核心接入后入驻。
      </p>
    </section>
  );
}
