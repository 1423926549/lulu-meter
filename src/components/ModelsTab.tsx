import React, { useMemo, useState } from "react";
import type { ModelItem, SiteFilter } from "../types";

interface ModelsTabProps {
  models: ModelItem[];
  siteFilter: SiteFilter;
}

export const ModelsTab: React.FC<ModelsTabProps> = ({ models, siteFilter }) => {
  const [query, setQuery] = useState("");
  const [freeOnly, setFreeOnly] = useState(false);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return models.filter((m) => {
      if (siteFilter !== "all" && m.site !== siteFilter) return false;
      if (freeOnly && !m.free) return false;
      if (
        q &&
        !m.id.toLowerCase().includes(q) &&
        !m.name.toLowerCase().includes(q) &&
        !m.protocol.toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [models, siteFilter, freeOnly, query]);

  return (
    <section className="anim-pop space-y-5">
      <div>
        <h1 className="text-lg font-bold">🍡 模型与积分倍率</h1>
        <p className="text-xs text-[var(--muted-foreground)] mt-0.5">
          实时拉取已登录账号的 `/v3/config` 模型倍率与促销限免活动
        </p>
      </div>

      <div className="toy-card rounded-3xl p-4 flex flex-wrap items-center justify-between gap-4">
        <div className="flex-1 min-w-52 max-w-sm">
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="🔍 找找模型，如 claude、deepseek..."
            className="w-full px-3.5 py-2 rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] text-xs text-[var(--foreground)] placeholder:text-[var(--placeholder)] focus:outline-none focus:border-[var(--primary)]"
          />
        </div>

        <div className="flex items-center gap-3 text-xs">
          <div className="text-right">
            <div className="font-bold">🆓 只要免费畅饮 (`Free models only`)</div>
            <div className="text-[var(--muted-foreground)]">
              隐藏扣积分与夜间限免模型，守住小橘子
            </div>
          </div>
          <button
            type="button"
            role="switch"
            aria-label="只看免费模型"
            aria-checked={freeOnly}
            onClick={() => setFreeOnly((v) => !v)}
            className={`relative inline-flex h-7 w-12 shrink-0 cursor-pointer rounded-full border-2 border-[var(--border)] transition-all p-0.5 ${
              freeOnly ? "bg-[var(--primary)] justify-end" : "bg-[var(--background)] justify-start"
            }`}
          >
            <span
              className={`inline-block h-5 w-5 rounded-full border border-[var(--border)] transition-transform ${
                freeOnly
                  ? "bg-[var(--primary-foreground)]"
                  : "bg-[var(--muted-foreground)]"
              }`}
            />
          </button>
        </div>
      </div>

      {freeOnly && (
        <div className="anim-pop toy-card rounded-2xl px-4 py-2.5 tint-3 text-xs">
          🛡️ 免费畅饮保护已开启：仅展示全天候 `x0.00` 模型！夜间限免模型（如 `hy4-preview`）按全价计算已隐藏。
        </div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
        {filtered.length > 0 ? (
          filtered.map((m) => {
            const tint = m.free
              ? "tint-2"
              : m.protocol.includes("Anthropic")
              ? "tint-4"
              : "tint-1";
            return (
              <div
                key={`${m.site}-${m.id}`}
                className={`toy-card toy-card-interactive rounded-3xl p-4 ${tint} space-y-2.5 text-xs`}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <div className="font-mono font-bold text-sm truncate">{m.id}</div>
                    {m.name !== m.id && (
                      <div className="text-[var(--muted-foreground)] truncate">{m.name}</div>
                    )}
                  </div>
                  <span className="px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] font-semibold shrink-0">
                    {m.site === "workbuddy" ? "国内 CN" : "国际 AI"}
                  </span>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="px-2 py-0.5 rounded-xl bg-[var(--card)] border border-[var(--border)] font-mono">
                    {m.protocol}
                  </span>
                  <span className="px-2 py-0.5 rounded-xl bg-[var(--card)] border border-[var(--border)] tabular-nums">
                    {m.context}
                  </span>
                </div>

                <div className="flex items-center justify-between pt-2 border-t border-[var(--card-border)]">
                  <div className="tabular-nums font-bold">
                    <span className={m.free ? "text-[var(--success)]" : ""}>{m.rate}</span>
                    {m.rateWas && (
                      <>
                        <span className="ml-1 line-through text-[var(--muted-foreground)] font-normal">
                          {m.rateWas}
                        </span>{" "}
                        <span className="px-1.5 py-0.5 rounded bg-[var(--success)] text-[var(--primary-foreground)]">
                          限免
                        </span>
                      </>
                    )}
                    {m.nightFree && (
                      <span className="ml-1 text-[var(--warning)] font-normal">
                        夜间限免按全价
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-1" title="支持思考档位">
                    {Array.from({ length: 5 }, (_, idx) => (
                      <span
                        key={idx}
                        className={`w-2 h-2 rounded-full ${
                          idx < m.efforts ? "bg-[var(--primary)]" : "bg-[var(--border)]"
                        }`}
                      />
                    ))}
                  </div>
                </div>
              </div>
            );
          })
        ) : (
          <div className="col-span-full toy-card rounded-3xl p-8 text-center text-xs text-[var(--muted-foreground)]">
            {models.length === 0
              ? "🍡 暂无模型目录，请先登录 WorkBuddy 账号以拉取实时模型列表~"
              : "🍡 小卖部里暂时没有符合条件的模型哦~"}
          </div>
        )}
      </div>
    </section>
  );
};
