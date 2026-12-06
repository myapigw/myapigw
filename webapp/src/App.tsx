import { useEffect, useState } from "react";

export default function App() {
  const [health, setHealth] = useState("checking…");

  useEffect(() => {
    fetch("/api/health")
      .then((r) => (r.ok ? r.text() : Promise.reject(new Error(String(r.status)))))
      .then(setHealth)
      .catch(() => setHealth("unreachable"));
  }, []);

  return (
    <main className="wrap">
      <h1>MyAPIGW Console</h1>
      <p className="muted">本地优先的 AI 与 GitHub API 安全审计与策略网关</p>
      <section className="cards">
        <div className="card">
          <h2>控制面状态</h2>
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
      </section>
      <p className="muted">v0 骨架 —— 审计看板与策略编排陆续入驻。</p>
    </main>
  );
}
