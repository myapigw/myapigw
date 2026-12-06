// 配额 —— 谁快用完了。

import { useEffect, useState } from "react";
import { getQuota, type Quota } from "../api";

export default function QuotaView() {
  const [quota, setQuota] = useState<Quota[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getQuota()
      .then(setQuota)
      .catch((e) => setError(String(e.message ?? e)));
  }, []);

  return (
    <section className="page">
      <div className="page-head">
        <div>
          <h2>配额</h2>
          <p className="muted">
            按人或者按部门的用量上限。超了就是硬熔断 —— 请求直接被拒，不是排队。
          </p>
        </div>
      </div>

      {error && <div className="banner error">{error}</div>}

      {quota && quota.length === 0 && (
        <p className="muted">还没有配配额。</p>
      )}

      {quota && quota.length > 0 && (
        <table className="table">
          <thead>
            <tr>
              <th>对象</th>
              <th>上限</th>
              <th>已用</th>
              <th>余量</th>
            </tr>
          </thead>
          <tbody>
            {quota.map((row) => {
              const left =
                row.limit === null ? null : Math.max(row.limit - row.used, 0);
              return (
                <tr key={row.key}>
                  <td>
                    <code>{row.key}</code>
                  </td>
                  <td>{row.limit === null ? "不限" : row.limit.toLocaleString("zh-CN")}</td>
                  <td>{row.used.toLocaleString("zh-CN")}</td>
                  <td>
                    {left === null ? "—" : left.toLocaleString("zh-CN")}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </section>
  );
}
