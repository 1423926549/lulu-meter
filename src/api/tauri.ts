import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AppSettings,
  DashboardPayload,
  DesktopProbeResult,
  DshTokenSummary,
  ModelItem,
  OAuthPollResult,
  OAuthSessionStart,
  SiteId,
} from "../types";

export const tauriApi = {
  getDashboard: () => invoke<DashboardPayload>("get_dashboard"),
  refreshAllAccounts: () => invoke<DashboardPayload>("refresh_all_accounts"),
  refreshAccount: (accountId: string) =>
    invoke<DashboardPayload>("refresh_account", { accountId }),
  renewAccountToken: (accountId: string) =>
    invoke<DashboardPayload>("renew_account_token", { accountId }),
  startOAuthLogin: (site: SiteId) =>
    invoke<OAuthSessionStart>("start_oauth_login", { site }),
  pollOAuthLogin: (site: SiteId, stateToken: string) =>
    invoke<OAuthPollResult>("poll_oauth_login", { site, stateToken }),
  addApiKeyAccount: (site: SiteId, apiKey: string) =>
    invoke<DashboardPayload>("add_api_key_account", { site, apiKey }),
  probeDesktopLogin: (site: SiteId) =>
    invoke<DesktopProbeResult>("probe_desktop_login", { site }),
  importDesktopLogin: (site: SiteId) =>
    invoke<DashboardPayload>("import_desktop_login", { site }),
  importAuthFile: (site: SiteId, rawJson: string) =>
    invoke<DashboardPayload>("import_auth_file", { site, rawJson }),
  removeAccount: (accountId: string) =>
    invoke<DashboardPayload>("remove_account", { accountId }),
  checkinAccount: (accountId: string) =>
    invoke<DashboardPayload>("checkin_account", { accountId }),
  checkinAllCn: () => invoke<DashboardPayload>("checkin_all_cn"),
  fetchModels: () => invoke<ModelItem[]>("fetch_models"),
  getDshTokenStats: (rangeDays: number, forceRefresh = false) =>
    invoke<DshTokenSummary>("get_dsh_token_stats", { rangeDays, forceRefresh }),
  updateSettings: (settings: AppSettings) =>
    invoke<DashboardPayload>("update_settings", { settings }),
  openExternalUrl: (url: string) => openUrl(url),
};

export function fmtNum(n: number): string {
  return Number(n.toFixed(2)).toLocaleString("zh-CN");
}

export function fmtTokens(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "0";
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 10_000) return `${(n / 1_000).toFixed(1)}K`;
  return Math.round(n).toLocaleString("zh-CN");
}

export function fmtCny(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "¥0.00";
  if (n < 0.01) return `¥${n.toFixed(4)}`;
  return `¥${n.toFixed(2)}`;
}

export function spawnParticles(x: number, y: number, count = 18): void {
  const colors = [
    "var(--chart-1)",
    "var(--chart-2)",
    "var(--chart-3)",
    "var(--chart-4)",
    "var(--primary)",
    "var(--success)",
    "var(--warning)",
  ];
  const shapes = ["🍊", "💧", "✦", "★"];
  for (let i = 0; i < count; i++) {
    const el = document.createElement("span");
    el.className = "spark-particle text-xs font-bold";
    el.textContent = shapes[i % shapes.length];
    el.style.left = `${x}px`;
    el.style.top = `${y}px`;
    el.style.color = colors[i % colors.length];
    const angle = (Math.PI * 2 * i) / count + (Math.random() - 0.5) * 0.4;
    const dist = 36 + Math.random() * 58;
    const dx = Math.cos(angle) * dist;
    const dy = Math.sin(angle) * dist - 16;
    const rot = Math.round((Math.random() - 0.5) * 240);
    document.body.appendChild(el);
    requestAnimationFrame(() => {
      el.style.transform = `translate(${dx}px, ${dy}px) rotate(${rot}deg) scale(1.1)`;
      el.style.opacity = "0";
    });
    window.setTimeout(() => el.remove(), 750);
  }
}
