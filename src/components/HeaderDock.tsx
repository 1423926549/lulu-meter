import React from "react";
import { getLuluAsset } from "../assets/luluAssets";
import type { SiteFilter, TabId } from "../types";

interface HeaderDockProps {
  activeTab: TabId;
  onTabChange: (tab: TabId) => void;
  siteFilter: SiteFilter;
  onSiteFilterChange: (filter: SiteFilter) => void;
  accountCount: number;
  readyCheckins: number;
  lastSyncedAt: string;
  theme: "light" | "dark";
  onToggleTheme: () => void;
  refreshing: boolean;
  onRefreshAll: (e: React.MouseEvent<HTMLButtonElement>) => void;
  onCheckinAll: (e: React.MouseEvent<HTMLButtonElement>) => void;
  onOpenLogin: () => void;
  onOpenGallery: () => void;
}

export const HeaderDock: React.FC<HeaderDockProps> = ({
  activeTab,
  onTabChange,
  siteFilter,
  onSiteFilterChange,
  accountCount,
  readyCheckins,
  lastSyncedAt,
  theme,
  onToggleTheme,
  refreshing,
  onRefreshAll,
  onCheckinAll,
  onOpenLogin,
  onOpenGallery,
}) => {
  const tabs: { id: TabId; label: string; badge?: number; badgeColor?: string }[] = [
    { id: "overview", label: "♨️ 积分总览" },
    { id: "accounts", label: "🍊 账号管理", badge: accountCount },
    {
      id: "checkin",
      label: "🎫 每日签到",
      badge: readyCheckins > 0 ? readyCheckins : undefined,
      badgeColor: "bg-[var(--success)] text-[var(--primary-foreground)] anim-wiggle",
    },
    { id: "models", label: "🍡 模型与倍率" },
    { id: "dsh", label: "⚡ DSH Token" },
  ];

  return (
    <header className="sticky top-0 z-30 px-3 sm:px-6 pt-3 pb-2 pointer-events-none">
      <div className="max-w-7xl mx-auto toy-card rounded-3xl px-3 sm:px-5 py-2.5 pointer-events-auto flex flex-col gap-2.5">
        <div className="flex flex-wrap items-center justify-between gap-2.5">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="w-9 h-9 rounded-2xl tint-3 border-2 border-[var(--border)] flex items-center justify-center shrink-0 overflow-hidden p-0.5">
              <img
                src={getLuluAsset("heroChill")}
                alt="水豚噜噜"
                className="w-full h-full object-contain lulu-sticker"
              />
            </div>
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-bold text-sm tracking-tight truncate">
                  噜噜能量屋 · LuluMeter
                </span>
                <span className="hidden md:inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-xs bg-[var(--background)] border border-[var(--border)]">
                  <span className="w-2 h-2 rounded-full bg-[var(--success)] animate-pulse" />
                  <span className="tabular-nums text-[var(--muted-foreground)]">
                    {lastSyncedAt} 已同步
                  </span>
                </span>
              </div>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="inline-flex items-center rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] p-0.5 text-xs">
              {(
                [
                  { id: "all", label: "全部" },
                  { id: "workbuddy", label: "国内 CN" },
                  { id: "workbuddy-ai", label: "国际 AI" },
                ] as { id: SiteFilter; label: string }[]
              ).map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onSiteFilterChange(item.id)}
                  className={`px-2.5 py-1 rounded-xl font-semibold transition-all cursor-pointer ${
                    siteFilter === item.id
                      ? "bg-[var(--primary)] text-[var(--primary-foreground)]"
                      : "text-[var(--muted-foreground)] hover:text-[var(--foreground)]"
                  }`}
                >
                  {item.label}
                </button>
              ))}
            </div>

            <button
              type="button"
              onClick={onToggleTheme}
              title="切换浅色 / 夜间主题"
              className="bouncy-btn px-2.5 py-1.5 rounded-2xl text-xs font-semibold bg-[var(--card)] cursor-pointer"
            >
              {theme === "light" ? "🌙 夜间" : "☀️ 日间"}
            </button>

            <button
              type="button"
              onClick={onOpenGallery}
              className="bouncy-btn inline-flex items-center gap-1.5 px-3 py-1.5 rounded-2xl text-xs font-semibold tint-4 cursor-pointer"
            >
              <span>🎨 噜噜图鉴</span>
            </button>

            <button
              type="button"
              disabled={refreshing}
              onClick={onRefreshAll}
              className="bouncy-btn inline-flex items-center gap-1.5 px-3 py-1.5 rounded-2xl text-xs font-semibold bg-[var(--card)] cursor-pointer disabled:opacity-60"
            >
              <span className={refreshing ? "inline-block animate-spin" : ""}>🔄</span>
              <span>{refreshing ? "同步中" : "刷新"}</span>
            </button>

            <button
              type="button"
              onClick={onCheckinAll}
              className="bouncy-btn inline-flex items-center gap-1.5 px-3 py-1.5 rounded-2xl text-xs font-semibold tint-3 cursor-pointer"
            >
              <span>🍊 一键领橘</span>
              {readyCheckins > 0 && (
                <span className="anim-wiggle px-1.5 py-0.5 rounded-full text-xs bg-[var(--error)] text-[var(--primary-foreground)] tabular-nums">
                  {readyCheckins}
                </span>
              )}
            </button>

            <button
              type="button"
              onClick={onOpenLogin}
              className="bouncy-btn bouncy-btn-primary inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-2xl text-xs font-semibold bg-[var(--primary)] text-[var(--primary-foreground)] cursor-pointer"
            >
              <span>✨ 新住客</span>
            </button>
          </div>
        </div>

        <nav className="flex items-center gap-1.5 overflow-x-auto no-scrollbar pt-1 border-t border-[var(--card-border)]">
          {tabs.map((tab) => {
            const active = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => onTabChange(tab.id)}
                className={`flex items-center gap-2 px-3.5 py-1.5 rounded-2xl text-xs font-semibold whitespace-nowrap transition-all cursor-pointer ${
                  active
                    ? "bg-[var(--primary)] text-[var(--primary-foreground)] border-2 border-[var(--border)]"
                    : "text-[var(--muted-foreground)] hover:bg-[var(--accent)] hover:text-[var(--foreground)]"
                }`}
              >
                <span>{tab.label}</span>
                {tab.badge !== undefined && (
                  <span
                    className={`px-1.5 py-0.5 rounded-full text-xs tabular-nums ${
                      tab.badgeColor ?? "bg-[var(--background)] border border-[var(--border)] text-[var(--foreground)]"
                    }`}
                  >
                    {tab.badge}
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      </div>
    </header>
  );
};
