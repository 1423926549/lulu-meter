import React from "react";
import { fmtNum } from "../api/tauri";
import { getLuluAsset } from "../assets/luluAssets";
import type { AccountView } from "../types";

interface AccountDrawerProps {
  account: AccountView | null;
  onClose: () => void;
}

export const AccountDrawer: React.FC<AccountDrawerProps> = ({ account, onClose }) => {
  if (!account) return null;

  const baseLeft = Math.max(0, account.baseTotal - account.baseUsed);
  const extraLeft = Math.max(0, account.extraTotal - account.extraUsed);
  const totalLeft = baseLeft + extraLeft;
  const totalCap = account.baseTotal + account.extraTotal;
  const recent7 = account.dailyHistory.slice(-7);
  const maxDay = Math.max(10, ...recent7.map((h) => h.base + h.extra + h.slice));

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      className="fixed inset-0 z-40 bg-black/40 flex justify-end"
    >
      <div className="anim-pop w-full max-w-md bg-[var(--card)] border-l-2 border-[var(--border)] h-full overflow-y-auto p-5 space-y-4">
        <div className="flex items-start justify-between gap-3 pb-3 border-b-2 border-[var(--card-border)]">
          <div className="flex items-center gap-3 min-w-0">
            <img
              src={getLuluAsset(account.avatarKey)}
              alt={account.name}
              className="w-12 h-12 object-contain lulu-sticker shrink-0"
            />
            <div className="min-w-0">
              <div className="text-base font-bold truncate">
                {account.name} · {account.siteLabel}
              </div>
              <div className="text-xs text-[var(--muted-foreground)] mt-0.5 truncate">
                {account.enterprise} | {account.authType}
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="bouncy-btn px-3 py-1 rounded-xl bg-[var(--background)] text-xs font-bold cursor-pointer"
          >
            收好
          </button>
        </div>

        <div className="space-y-3 text-xs">
          <div className="p-3.5 rounded-2xl tint-3 border-2 border-[var(--border)] space-y-2 tabular-nums">
            <div className="flex justify-between">
              <span className="text-[var(--muted-foreground)]">今日已耗积分</span>
              <span className="font-extrabold text-[var(--primary)]">
                {fmtNum(account.todayCreditsUsed)} 积分
              </span>
            </div>
            <div className="flex justify-between">
              <span className="text-[var(--muted-foreground)]">周期重置</span>
              <span className="font-semibold">{account.cycleResetAt}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-[var(--muted-foreground)]">最早过期 (runsOutAt)</span>
              <span className="font-bold text-[var(--warning)]">
                {account.runsOutAt} ({fmtNum(account.runsOutAmount)})
              </span>
            </div>
            <div className="flex justify-between">
              <span className="text-[var(--muted-foreground)]">跨周期保留 (outlasts)</span>
              <span className="font-bold text-[var(--success)]">{fmtNum(account.outlasts)}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-[var(--muted-foreground)]">合计剩余</span>
              <span className="font-extrabold">
                {fmtNum(totalLeft)} / {fmtNum(totalCap)}
              </span>
            </div>
          </div>

          {recent7.length > 0 && (
            <>
              <div className="flex items-center justify-between pt-1">
                <span className="font-bold">📅 近 7 天每日积分消耗</span>
                <span className="px-2 py-0.5 rounded-full bg-[var(--background)] border border-[var(--border)] text-[11px] font-semibold text-[var(--muted-foreground)]">
                  {account.usageSource === "api" ? "📡 官方账单" : "📸 快照差分"}
                </span>
              </div>
              <div className="p-3 rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] space-y-2">
                {recent7.map((h) => {
                  const daySum = h.base + h.extra + h.slice;
                  const wPct = Math.min(100, (daySum / maxDay) * 100);
                  return (
                    <div key={h.date} className="flex items-center gap-2 text-xs tabular-nums">
                      <span className="w-12 text-[var(--muted-foreground)] shrink-0">
                        {h.label}
                      </span>
                      <div className="flex-1 h-2.5 rounded-full bg-[var(--card)] border border-[var(--border)] overflow-hidden">
                        <div
                          className="h-full rounded-full bg-[var(--primary)]"
                          style={{ width: `${wPct.toFixed(1)}%` }}
                        />
                      </div>
                      <span className="w-24 text-right font-bold shrink-0">
                        {h.requestCount ? (
                          <>
                            <span className="font-normal text-[var(--muted-foreground)] mr-1">
                              {h.requestCount}次
                            </span>
                            {fmtNum(daySum)}
                          </>
                        ) : (
                          fmtNum(daySum)
                        )}
                      </span>
                    </div>
                  );
                })}
              </div>
            </>
          )}

          <div className="font-bold pt-1">🎒 积分包篮子明细</div>
          {account.packages.length > 0 ? (
            account.packages.map((p) => (
              <div
                key={p.code + p.endAt}
                className="p-3 rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] space-y-1"
              >
                <div className="flex justify-between font-bold">
                  <span>{p.label}</span>
                  <span className="font-mono text-[var(--muted-foreground)]">{p.kind}</span>
                </div>
                <div className="flex justify-between text-[var(--muted-foreground)] tabular-nums">
                  <span className="font-mono">{p.code}</span>
                  <span>
                    剩 {fmtNum(p.left)} / {fmtNum(p.total)}
                  </span>
                </div>
                <div className="text-[var(--muted-foreground)]">到期：{p.endAt}</div>
              </div>
            ))
          ) : (
            <div className="p-3 rounded-2xl bg-[var(--background)] border border-[var(--border)] text-[var(--muted-foreground)]">
              暂无积分资源包明细
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
