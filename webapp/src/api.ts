// 控制面接口。
//
// **出错的时候不要吞掉** —— 策略编译不过、改不了，页面得说得出来为什么。

export type PolicyInfo = {
  source: string;
  path: string;
  updated_at: number | null;
};

export type CheckResult = {
  ok: boolean;
  error: string | null;
};

export type TestResult = {
  action: string | null;
  error: string | null;
};

export type Rule = {
  name: string;
  pattern: string;
};

export type Quota = {
  key: string;
  limit: number | null;
  used: number;
};

async function ask<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, {
    ...init,
    headers: { "Content-Type": "application/json", ...(init?.headers ?? {}) },
  });
  if (!response.ok) {
    let message = `${response.status} ${response.statusText}`;
    try {
      const body = await response.json();
      if (body?.error) message = body.error;
    } catch {
      // 回答不是 JSON —— 那就用状态码说话。
    }
    throw new Error(message);
  }
  return (await response.json()) as T;
}

export const getPolicy = () => ask<PolicyInfo>("/api/policy");

export const savePolicy = (source: string) =>
  ask<{ ok: boolean }>("/api/policy", {
    method: "PUT",
    body: JSON.stringify({ source }),
  });

export const validatePolicy = (source: string) =>
  ask<CheckResult>("/api/policy/validate", {
    method: "POST",
    body: JSON.stringify({ source }),
  });

export const testPolicy = (source: string | null, body: string) =>
  ask<TestResult>("/api/policy/test", {
    method: "POST",
    body: JSON.stringify({ source, body }),
  });

export const getRules = () => ask<Rule[]>("/api/rules");

export const getQuota = () => ask<Quota[]>("/api/quota");

export type DaySummary = {
  calls: number;
  blocked: number;
  bytes: number;
  by_provider: Record<string, { calls: number; blocked: number; bytes: number }>;
};

export const getAuditSummary = (day?: string) =>
  ask<DaySummary>(
    day ? `/api/audit/summary?day=${encodeURIComponent(day)}` : "/api/audit/summary",
  ).catch(() => ({ calls: 0, blocked: 0, bytes: 0, by_provider: {} }));

export const getHealth = () =>
  fetch("/api/health").then((r) => (r.ok ? "正常" : `异常（${r.status}）`));
