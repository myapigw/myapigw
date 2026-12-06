// 策略编排 —— 控制面最重要的一页。
//
// **底线：不用离开页面就能知道策略对不对。**
// 所以三件事都在这一页上：写、校验、试跑 —— 试跑不碰正在跑的那份策略。

import { useEffect, useState } from "react";
import Editor from "../components/Editor";
import {
  getPolicy,
  savePolicy,
  testPolicy,
  validatePolicy,
  type CheckResult,
  type PolicyInfo,
  type TestResult,
} from "../api";

const SAMPLE = `token = ghp_abcdefghijklmnopqrstuvwxyz0123456789`;

export default function Policy() {
  const [policy, setPolicy] = useState<PolicyInfo | null>(null);
  const [source, setSource] = useState("");
  const [body, setBody] = useState(SAMPLE);
  const [check, setCheck] = useState<CheckResult | null>(null);
  const [test, setTest] = useState<TestResult | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    getPolicy()
      .then((info) => {
        setPolicy(info);
        setSource(info.source);
      })
      .catch((e) => setError(String(e.message ?? e)));
  }, []);

  /** 干一件事，期间把按钮禁掉，出错就把话说出来。 */
  const run = async (name: string, action: () => Promise<void>) => {
    setBusy(name);
    setError(null);
    setNote(null);
    try {
      await action();
    } catch (e) {
      setError(String((e as Error).message ?? e));
    } finally {
      setBusy(null);
    }
  };

  const validate = () =>
    run("校验", async () => {
      const result = await validatePolicy(source);
      setCheck(result);
      setTest(null);
    });

  const tryIt = () =>
    run("试跑", async () => {
      const result = await testPolicy(source, body);
      setTest(result);
      setCheck(null);
    });

  const save = () =>
    run("保存", async () => {
      await savePolicy(source);
      setNote("存好了。Broker 下次启动就用这份。");
      setCheck(null);
      const fresh = await getPolicy();
      setPolicy(fresh);
    });

  const dirty =
    policy !== null && source !== policy.source && check === null;

  return (
    <section className="page">
      <div className="page-head">
        <div>
          <h2>策略</h2>
          <p className="muted">
            策略是一段 Luau。它决定每个请求是放行还是拦下。
          </p>
        </div>
        <div className="actions">
          <button onClick={validate} disabled={busy !== null}>
            {busy === "校验" ? "校验中…" : "校验"}
          </button>
          <button onClick={tryIt} disabled={busy !== null}>
            {busy === "试跑" ? "试跑中…" : "试跑"}
          </button>
          <button
            className="primary"
            onClick={save}
            disabled={busy !== null || !dirty}
          >
            {busy === "保存" ? "保存中…" : "保存"}
          </button>
        </div>
      </div>

      {policy && (
        <p className="muted small">
          {policy.path}
          {policy.updated_at
            ? ` · 最后改动于 ${new Date(policy.updated_at * 1000).toLocaleString("zh-CN")}`
            : ""}
        </p>
      )}

      {error && <div className="banner error">{error}</div>}
      {note && <div className="banner ok">{note}</div>}
      {check && !check.ok && <div className="banner error">{check.error}</div>}
      {check?.ok && <div className="banner ok">编译通过。</div>}

      <Editor value={source} onChange={(v) => { setSource(v); setCheck(null); }} />

      <div className="split">
        <div>
          <h3>试跑</h3>
          <p className="muted small">
            拿一段请求体过一遍策略。**试跑不碰正在跑的那份** —— 它在一个一次性的
            引擎里跑。
          </p>
          <textarea
            className="plain"
            rows={6}
            value={body}
            spellCheck={false}
            onChange={(e) => setBody(e.target.value)}
          />
          {test && (
            <div className={test.action === "deny" ? "banner error" : "banner ok"}>
              {test.error ? test.error : `判定：${test.action}`}
            </div>
          )}
        </div>
        <div>
          <h3>怎么用</h3>
          <ol className="muted small howto">
            <li>写完点「校验」—— 编译不过这里就会红。</li>
            <li>贴一段请求体，点「试跑」—— 看它拦不拦。</li>
            <li>满意了点「保存」。</li>
          </ol>
          <p className="muted small">
            策略里能拿到 <code>ctx.request.body</code> 和
            <code>ctx.scan.secrets(body)</code>（会返回命中的规则）。
          </p>
        </div>
      </div>
    </section>
  );
}
