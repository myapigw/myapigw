// MyAPIGW 控制面。
//
// 四个页面：**概览 / 策略 / 规则 / 配额**。
//
// **不引 router** —— 一个控制台就这么几个页面，状态切视图比路由库轻，
// 也少一层依赖。等页面真的多了再说。

import { useState } from "react";
import Overview from "./views/Overview";
import Policy from "./views/Policy";
import Rules from "./views/Rules";
import QuotaView from "./views/Quota";

const PAGES = [
  { id: "overview", label: "概览" },
  { id: "policy", label: "策略" },
  { id: "rules", label: "规则" },
  { id: "quota", label: "配额" },
] as const;

type PageId = (typeof PAGES)[number]["id"];

export default function App() {
  const [page, setPage] = useState<PageId>("overview");

  return (
    <div className="wrap">
      <header className="head">
        <div>
          <h1>MyAPIGW Console</h1>
          <p className="muted">本地优先的 AI 与 GitHub API 安全审计与策略网关</p>
        </div>
        <nav className="tabs">
          {PAGES.map((item) => (
            <button
              key={item.id}
              className={page === item.id ? "tab active" : "tab"}
              onClick={() => setPage(item.id)}
            >
              {item.label}
            </button>
          ))}
        </nav>
      </header>

      {page === "overview" && <Overview />}
      {page === "policy" && <Policy />}
      {page === "rules" && <Rules />}
      {page === "quota" && <QuotaView />}
    </div>
  );
}
