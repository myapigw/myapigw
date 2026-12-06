// 会拦人的规则 —— 出站请求里带着这些就硬拦。

import { useEffect, useState } from "react";
import { getRules, type Rule } from "../api";

export default function Rules() {
  const [rules, setRules] = useState<Rule[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    getRules()
      .then(setRules)
      .catch((e) => setError(String(e.message ?? e)));
  }, []);

  return (
    <section className="page">
      <div className="page-head">
        <div>
          <h2>扫描规则</h2>
          <p className="muted">
            出站请求里带着这些模式，就按策略拦下（或者脱敏）。
          </p>
        </div>
      </div>

      {error && <div className="banner error">{error}</div>}

      {rules && (
        <table className="table">
          <thead>
            <tr>
              <th>规则</th>
              <th>模式</th>
            </tr>
          </thead>
          <tbody>
            {rules.map((rule) => (
              <tr key={rule.name}>
                <td>
                  <code>{rule.name}</code>
                </td>
                <td>
                  <code>{rule.pattern}</code>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}
