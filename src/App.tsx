import React, { useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { spawnParticles, tauriApi } from "./api/tauri";
import { AccountDrawer } from "./components/AccountDrawer";
import { AccountsTab } from "./components/AccountsTab";
import { CheckinTab } from "./components/CheckinTab";
import { DshTab } from "./components/DshTab";
import { GalleryModal } from "./components/GalleryModal";
import { HeaderDock } from "./components/HeaderDock";
import { LoginModal } from "./components/LoginModal";
import { ModelsTab } from "./components/ModelsTab";
import { OverviewTab } from "./components/OverviewTab";
import type {
  AppSettings,
  DashboardPayload,
  ModelItem,
  SiteFilter,
  TabId,
} from "./types";

export function App() {
  const [payload, setPayload] = useState<DashboardPayload | null>(null);
  const [models, setModels] = useState<ModelItem[]>([]);
  const [activeTab, setActiveTab] = useState<TabId>("overview");
  const [siteFilter, setSiteFilter] = useState<SiteFilter>("all");
  const [drawerAccountId, setDrawerAccountId] = useState<string | null>(null);
  const [loginOpen, setLoginOpen] = useState(false);
  const [galleryOpen, setGalleryOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [dshRefreshNonce, setDshRefreshNonce] = useState(0);
  const toastSeqRef = useRef(0);
  const [toast, setToast] = useState<{ id: number; emoji: string; text: string } | null>(null);

  const showToast = (text: string, emoji = "🍊") => {
    toastSeqRef.current += 1;
    setToast({ id: toastSeqRef.current, emoji, text });
  };

  const applyTheme = (theme: "light" | "dark") => {
    document.documentElement.setAttribute("data-theme", theme);
  };

  const loadAll = async () => {
    try {
      const dash = await tauriApi.getDashboard();
      setPayload(dash);
      applyTheme(dash.settings.theme);
      const list = await tauriApi.fetchModels();
      setModels(list);
    } catch (err) {
      showToast(`加载数据失败: ${String(err)}`, "⚠️");
    }
  };

  useEffect(() => {
    loadAll();
    const unlistenPromise = listen<DashboardPayload>("dashboard-updated", (event) => {
      setPayload(event.payload);
      applyTheme(event.payload.settings.theme);
    });
    return () => {
      unlistenPromise.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (!toast) return;
    const delay = toast.emoji === "⚠️" ? 5500 : 3500;
    const timer = window.setTimeout(() => {
      setToast(null);
    }, delay);
    return () => window.clearTimeout(timer);
  }, [toast]);

  const filteredAccounts = useMemo(() => {
    if (!payload) return [];
    if (siteFilter === "all") return payload.accounts;
    return payload.accounts.filter((a) => a.site === siteFilter);
  }, [payload, siteFilter]);

  const readyCheckins = useMemo(() => {
    if (!payload) return 0;
    return payload.accounts.filter(
      (a) => a.site === "workbuddy" && a.checkinStatus === "ready"
    ).length;
  }, [payload]);

  const drawerAccount = useMemo(() => {
    if (!payload || !drawerAccountId) return null;
    return payload.accounts.find((a) => a.id === drawerAccountId) ?? null;
  }, [payload, drawerAccountId]);

  const handleRefreshAll = async (e: React.MouseEvent<HTMLButtonElement>) => {
    setRefreshing(true);
    try {
      const next = await tauriApi.refreshAllAccounts();
      setPayload(next);
      const list = await tauriApi.fetchModels();
      setModels(list);
      if (activeTab === "dsh") {
        setDshRefreshNonce((n) => n + 1);
      }
      spawnParticles(e.clientX, e.clientY, 14);
      showToast("全部账号积分包与每日快照已刷新完毕！", "♨️");
    } catch (err) {
      showToast(String(err), "⚠️");
    } finally {
      setRefreshing(false);
    }
  };

  const handleCheckinAll = async (e: React.MouseEvent<HTMLButtonElement>) => {
    try {
      const next = await tauriApi.checkinAllCn();
      setPayload(next);
      spawnParticles(e.clientX, e.clientY, 22);
      showToast("已完成国内版账号签到检查！", "🍊");
    } catch (err) {
      showToast(String(err), "⚠️");
    }
  };

  const handleCheckinOne = async (
    accountId: string,
    e: React.MouseEvent<HTMLButtonElement>
  ) => {
    try {
      const next = await tauriApi.checkinAccount(accountId);
      setPayload(next);
      spawnParticles(e.clientX, e.clientY, 22);
      showToast("打卡盖章成功！", "🍊");
    } catch (err) {
      showToast(String(err), "⚠️");
    }
  };

  const handleRenewToken = async (
    accountId: string,
    e: React.MouseEvent<HTMLButtonElement>
  ) => {
    try {
      const next = await tauriApi.renewAccountToken(accountId);
      setPayload(next);
      spawnParticles(e.clientX, e.clientY, 16);
      showToast("Token 已经满血续期啦！", "🔋");
    } catch (err) {
      showToast(String(err), "⚠️");
    }
  };

  const handleRemoveAccount = async (accountId: string) => {
    try {
      const next = await tauriApi.removeAccount(accountId);
      setPayload(next);
      if (drawerAccountId === accountId) setDrawerAccountId(null);
      showToast("已为该住客办理退房~", "👋");
    } catch (err) {
      showToast(String(err), "⚠️");
    }
  };

  const handleUpdateSettings = async (nextSettings: AppSettings) => {
    try {
      applyTheme(nextSettings.theme);
      const next = await tauriApi.updateSettings(nextSettings);
      setPayload(next);
    } catch (err) {
      showToast(String(err), "⚠️");
    }
  };

  if (!payload) {
    return (
      <div className="lulu-bg min-h-screen flex items-center justify-center text-sm font-bold">
        🍊 噜噜正在烧水泡温泉，加载中...
      </div>
    );
  }

  return (
    <div className="lulu-bg min-h-screen flex flex-col">
      <HeaderDock
        activeTab={activeTab}
        onTabChange={setActiveTab}
        siteFilter={siteFilter}
        onSiteFilterChange={setSiteFilter}
        accountCount={filteredAccounts.length}
        readyCheckins={readyCheckins}
        lastSyncedAt={payload.lastSyncedAt}
        theme={payload.settings.theme}
        onToggleTheme={() =>
          handleUpdateSettings({
            ...payload.settings,
            theme: payload.settings.theme === "light" ? "dark" : "light",
          })
        }
        refreshing={refreshing}
        onRefreshAll={handleRefreshAll}
        onCheckinAll={handleCheckinAll}
        onOpenLogin={() => setLoginOpen(true)}
        onOpenGallery={() => setGalleryOpen(true)}
      />

      <main className="flex-1 w-full max-w-7xl mx-auto px-3 sm:px-6 py-4 space-y-5 min-w-0">
        {activeTab === "overview" && (
          <OverviewTab
            accounts={filteredAccounts}
            theme={payload.settings.theme}
            onOpenDrawer={setDrawerAccountId}
            onCheckinAll={handleCheckinAll}
            onOpenLogin={() => setLoginOpen(true)}
          />
        )}

        {activeTab === "accounts" && (
          <AccountsTab
            accounts={filteredAccounts}
            onOpenLogin={() => setLoginOpen(true)}
            onRenewToken={handleRenewToken}
            onOpenDrawer={setDrawerAccountId}
            onRemoveAccount={handleRemoveAccount}
          />
        )}

        {activeTab === "checkin" && (
          <CheckinTab
            accounts={payload.accounts}
            logs={payload.checkinLogs}
            settings={payload.settings}
            onUpdateSettings={handleUpdateSettings}
            onCheckinOne={handleCheckinOne}
            onCheckinAll={handleCheckinAll}
          />
        )}

        {activeTab === "models" && (
          <ModelsTab models={models} siteFilter={siteFilter} />
        )}

        {activeTab === "dsh" && (
          <DshTab
            theme={payload.settings.theme}
            refreshNonce={dshRefreshNonce}
            onToast={showToast}
          />
        )}
      </main>

      <AccountDrawer
        account={drawerAccount}
        onClose={() => setDrawerAccountId(null)}
      />

      <GalleryModal open={galleryOpen} onClose={() => setGalleryOpen(false)} />

      <LoginModal
        open={loginOpen}
        onClose={() => setLoginOpen(false)}
        onSuccessRefresh={async (msg) => {
          await loadAll();
          showToast(msg, "🐣");
        }}
        onError={(msg) => showToast(msg, "⚠️")}
      />

      {toast && (
        <div
          className="fixed bottom-5 right-5 z-[70] pointer-events-none max-w-[calc(100vw-2rem)] sm:max-w-md"
          role="status"
          aria-live="polite"
        >
          <div
            key={toast.id}
            className={`pointer-events-auto anim-pop toy-card rounded-2xl px-4 py-3 text-xs flex items-center justify-between gap-3 ${
              toast.emoji === "⚠️" ? "tint-err" : ""
            }`}
          >
            <div className="flex items-center gap-2 min-w-0">
              <span className="text-sm shrink-0">{toast.emoji}</span>
              <span className="font-medium leading-relaxed break-words">
                {toast.text}
              </span>
            </div>
            <button
              type="button"
              onClick={() => setToast(null)}
              className="px-2 py-0.5 rounded-lg bg-[var(--background)] border border-[var(--border)] text-xs cursor-pointer shrink-0"
            >
              好哒
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
