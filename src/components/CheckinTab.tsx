import React from "react";
import { getLuluAsset } from "../assets/luluAssets";
import type { AccountView, AppSettings, CheckinLogEntry } from "../types";

interface CheckinTabProps {
  accounts: AccountView[];
  logs: CheckinLogEntry[];
  settings: AppSettings;
  onUpdateSettings: (next: AppSettings) => void;
  onCheckinOne: (accountId: string, e: React.MouseEvent<HTMLButtonElement>) => void;
  onCheckinAll: (e: React.MouseEvent<HTMLButtonElement>) => void;
}

const SwitchToggle: React.FC<{ checked: boolean; onClick: () => void; label: string }> = ({
  checked,
  onClick,
  label,
}) => (
  <button
    type="button"
    role="switch"
    aria-label={label}
    aria-checked={checked}
    onClick={onClick}
    className={`relative inline-flex h-7 w-12 shrink-0 cursor-pointer rounded-full border-2 border-[var(--border)] transition-all p-0.5 ${
      checked ? "bg-[var(--primary)] justify-end" : "bg-[var(--background)] justify-start"
    }`}
  >
    <span
      className={`inline-block h-5 w-5 rounded-full border border-[var(--border)] transition-transform ${
        checked ? "bg-[var(--primary-foreground)]" : "bg-[var(--muted-foreground)]"
      }`}
    />
  </button>
);

export const CheckinTab: React.FC<CheckinTabProps> = ({
  accounts,
  logs,
  settings,
  onUpdateSettings,
  onCheckinOne,
  onCheckinAll,
}) => {
  const cnAccounts = accounts.filter((a) => a.site === "workbuddy");
  const allDone = cnAccounts.length > 0 && cnAccounts.every((a) => a.checkinStatus !== "ready");
  const days = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
  const jsDay = new Date().getDay(); // 0=Sun..6=Sat
  const todayIdx = jsDay === 0 ? 6 : jsDay - 1;

  return (
    <section className="anim-pop space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-bold">🎫 每日集章与自动签到</h1>
          <p className="text-xs text-[var(--muted-foreground)] mt-0.5">
            仅国内版 (`workbuddy`) 支持每日积分领取，签到所得积分不会混入「今日已耗积分」
          </p>
        </div>
        <button
          type="button"
          onClick={onCheckinAll}
          className="bouncy-btn bouncy-btn-primary px-4 py-2 rounded-2xl text-xs font-bold bg-[var(--primary)] text-[var(--primary-foreground)] cursor-pointer"
        >
          🍊 一键盖章领积分
        </button>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <div className="lg:col-span-2 toy-card rounded-3xl p-4 sm:p-5 tint-3 space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-bold">🐾 本周噜噜集章卡</h2>
            <span className="px-2.5 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] text-xs font-bold">
              {allDone ? "今日集章已完成 ♨️" : "等待盖章领橘 🍊"}
            </span>
          </div>
          <div className="grid grid-cols-7 gap-2 text-center text-xs">
            {days.map((d, i) => {
              const stamped = i < todayIdx || (i === todayIdx && allDone);
              const isToday = i === todayIdx;
              return (
                <div
                  key={d}
                  className={`p-2 rounded-2xl border-2 flex flex-col items-center gap-1 ${
                    isToday
                      ? "border-[var(--primary)] bg-[var(--card)]"
                      : "border-[var(--border)] bg-[var(--background)]"
                  }`}
                >
                  <span className="font-bold text-[var(--muted-foreground)]">{d}</span>
                  <span
                    className={`text-lg ${
                      stamped ? (isToday ? "anim-stamp" : "") : "opacity-35"
                    }`}
                  >
                    {stamped ? "🍊" : "⭕"}
                  </span>
                </div>
              );
            })}
          </div>
        </div>

        <div className="toy-card rounded-3xl p-4 sm:p-5 space-y-3 text-xs flex flex-col justify-between">
          <div className="flex items-center justify-between gap-3">
            <div>
              <div className="text-sm font-bold">⏰ 每日定时自动签到</div>
              <div className="text-[var(--muted-foreground)] mt-0.5">
                按北京时间自动调用签到接口
              </div>
            </div>
            <SwitchToggle
              label="每日定时自动签到"
              checked={settings.autoCheckin}
              onClick={() =>
                onUpdateSettings({ ...settings, autoCheckin: !settings.autoCheckin })
              }
            />
          </div>

          <div className="flex items-center justify-between gap-3">
            <div>
              <div className="font-bold">📌 关闭窗口时最小化到托盘</div>
              <div className="text-[var(--muted-foreground)]">
                常驻后台定时领橘与刷新积分快照
              </div>
            </div>
            <SwitchToggle
              label="最小化到系统托盘"
              checked={settings.minimizeToTray}
              onClick={() =>
                onUpdateSettings({ ...settings, minimizeToTray: !settings.minimizeToTray })
              }
            />
          </div>

          <div className="flex items-center justify-between gap-2 p-2.5 rounded-2xl bg-[var(--background)] border border-[var(--border)]">
            <label htmlFor="checkin-time-input" className="text-[var(--muted-foreground)]">
              每日触发 (UTC+8)
            </label>
            <input
              id="checkin-time-input"
              type="time"
              value={settings.checkinTime}
              onChange={(e) =>
                onUpdateSettings({ ...settings, checkinTime: e.target.value })
              }
              className="px-2 py-1 rounded-xl bg-[var(--card)] border border-[var(--border)] font-mono text-xs"
            />
          </div>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <div className="lg:col-span-2 toy-card rounded-3xl p-4 sm:p-5 space-y-3">
          <h2 className="text-sm font-bold">🎀 国内版住客领橘队列</h2>
          {cnAccounts.length === 0 ? (
            <div className="p-6 rounded-2xl bg-[var(--background)] border border-[var(--border)] text-xs text-center text-[var(--muted-foreground)]">
              暂无国内版 (`workbuddy`) 账号
            </div>
          ) : (
            <div className="space-y-3">
              {cnAccounts.map((a) => {
                const isReady = a.checkinStatus === "ready";
                const isDone = a.checkinStatus === "done";
                return (
                  <div
                    key={a.id}
                    className="relative p-3.5 rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] flex flex-wrap items-center justify-between gap-3 text-xs overflow-hidden"
                  >
                    <div className="flex items-center gap-3">
                      <img
                        src={getLuluAsset(a.avatarKey)}
                        alt={a.name}
                        className="w-12 h-12 object-contain lulu-sticker shrink-0"
                      />
                      <div>
                        <div className="font-bold text-sm">
                          {a.name}{" "}
                          <span className="text-xs font-normal text-[var(--muted-foreground)]">
                            · {a.enterprise}
                          </span>
                        </div>
                        <div
                          className={`mt-0.5 font-semibold ${
                            isDone
                              ? "text-[var(--success)]"
                              : isReady
                              ? "text-[var(--primary)]"
                              : "text-[var(--warning)]"
                          }`}
                        >
                          {isDone
                            ? "✨ 今日已领小橘子"
                            : isReady
                            ? "🍊 今日小橘子积分待领取"
                            : "📱 需在官方客户端内手动完成 (1002)"}{" "}
                          · {a.checkinReward}
                        </div>
                      </div>
                    </div>
                    <div>
                      {isReady ? (
                        <button
                          type="button"
                          onClick={(e) => onCheckinOne(a.id, e)}
                          className="bouncy-btn bouncy-btn-primary px-4 py-2 rounded-2xl bg-[var(--primary)] text-[var(--primary-foreground)] font-bold cursor-pointer"
                        >
                          🍊 戳我领积分
                        </button>
                      ) : isDone ? (
                        <span className="inline-block anim-stamp px-3 py-1 rounded-xl border-2 border-[var(--success)] text-[var(--success)] font-extrabold">
                          已盖章 ✓
                        </span>
                      ) : (
                        <span className="px-3 py-1 rounded-xl bg-[var(--card)] border border-[var(--border)] text-[var(--muted-foreground)]">
                          不可领
                        </span>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="toy-card rounded-3xl p-4 sm:p-5 space-y-3">
          <h2 className="text-sm font-bold">📓 噜噜记账本</h2>
          <div className="space-y-2.5 text-xs max-h-96 overflow-y-auto">
            {logs.length === 0 ? (
              <div className="p-4 rounded-2xl bg-[var(--background)] border border-[var(--border)] text-center text-[var(--muted-foreground)]">
                暂无签到执行记录
              </div>
            ) : (
              logs.map((l) => (
                <div
                  key={l.id}
                  className="p-2.5 rounded-2xl bg-[var(--background)] border border-[var(--border)] space-y-1"
                >
                  <div className="flex items-center justify-between font-bold">
                    <span className="truncate">{l.account}</span>
                    <span className="text-[var(--muted-foreground)] tabular-nums shrink-0">
                      {l.time}
                    </span>
                  </div>
                  <div
                    className={
                      l.status === "success"
                        ? "text-[var(--success)]"
                        : l.status === "warn"
                        ? "text-[var(--warning)]"
                        : "text-[var(--error)]"
                    }
                  >
                    {l.detail}
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    </section>
  );
};
