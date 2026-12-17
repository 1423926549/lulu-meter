import React, { useEffect, useRef, useState } from "react";
import { tauriApi } from "../api/tauri";
import type { DesktopProbeResult, SiteId } from "../types";

interface LoginModalProps {
  open: boolean;
  onClose: () => void;
  onSuccessRefresh: (message: string) => Promise<void>;
  onError: (message: string) => void;
}

type MethodTab = "oauth" | "apikey" | "desktop" | "import";

export const LoginModal: React.FC<LoginModalProps> = ({
  open,
  onClose,
  onSuccessRefresh,
  onError,
}) => {
  const [method, setMethod] = useState<MethodTab>("oauth");
  const [site, setSite] = useState<SiteId>("workbuddy");
  const [oauthState, setOauthState] = useState<string | null>(null);
  const [oauthUrl, setOauthUrl] = useState<string | null>(null);
  const [oauthRemaining, setOauthRemaining] = useState(300);
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [importJson, setImportJson] = useState("");
  const [desktopProbe, setDesktopProbe] = useState<DesktopProbeResult | null>(null);
  const [busy, setBusy] = useState(false);

  const pollTimerRef = useRef<number | null>(null);
  const countdownTimerRef = useRef<number | null>(null);

  const stopPolling = () => {
    if (pollTimerRef.current) {
      window.clearInterval(pollTimerRef.current);
      pollTimerRef.current = null;
    }
    if (countdownTimerRef.current) {
      window.clearInterval(countdownTimerRef.current);
      countdownTimerRef.current = null;
    }
    setOauthState(null);
    setOauthUrl(null);
  };

  useEffect(() => {
    if (!open) {
      stopPolling();
    }
  }, [open]);

  useEffect(() => {
    if (open && method === "desktop") {
      tauriApi
        .probeDesktopLogin(site)
        .then(setDesktopProbe)
        .catch((err) => onError(String(err)));
    }
  }, [open, method, site]);

  if (!open) return null;

  const handleStartOAuth = async () => {
    setBusy(true);
    try {
      const res = await tauriApi.startOAuthLogin(site);
      setOauthState(res.stateToken);
      setOauthUrl(res.authUrl);
      setOauthRemaining(300);

      await tauriApi.openExternalUrl(res.authUrl);

      countdownTimerRef.current = window.setInterval(() => {
        setOauthRemaining((sec) => {
          if (sec <= 1) {
            stopPolling();
            onError("OAuth 登录已超时（5 分钟），请重试");
            return 0;
          }
          return sec - 1;
        });
      }, 1000);

      pollTimerRef.current = window.setInterval(async () => {
        try {
          const poll = await tauriApi.pollOAuthLogin(site, res.stateToken);
          if (poll.status === "completed") {
            stopPolling();
            await onSuccessRefresh(`欢迎新住客「${poll.accountName ?? "WorkBuddy"}」入驻！`);
            onClose();
          } else if (poll.status === "failed") {
            stopPolling();
            onError(poll.error || "OAuth 登录失败");
          }
        } catch (err) {
          stopPolling();
          onError(String(err));
        }
      }, 1500);
    } catch (err) {
      onError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleAddApiKey = async () => {
    if (!apiKeyInput.trim()) {
      onError("请先输入有效的 API Key");
      return;
    }
    setBusy(true);
    try {
      await tauriApi.addApiKeyAccount(site, apiKeyInput.trim());
      setApiKeyInput("");
      await onSuccessRefresh("已成功绑定 API Key 账号！");
      onClose();
    } catch (err) {
      onError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleImportDesktop = async () => {
    setBusy(true);
    try {
      await tauriApi.importDesktopLogin(site);
      await onSuccessRefresh("已从 WorkBuddy 桌面端挂载登录态！");
      onClose();
    } catch (err) {
      onError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleFilePicked = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const text = await file.text();
    setImportJson(text);
  };

  const handleImportJson = async () => {
    if (!importJson.trim()) {
      onError("请先选择文件或粘贴凭证 JSON");
      return;
    }
    setBusy(true);
    try {
      await tauriApi.importAuthFile(site, importJson);
      setImportJson("");
      await onSuccessRefresh("已验证并导入凭证文件！");
      onClose();
    } catch (err) {
      onError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const mm = String(Math.floor(oauthRemaining / 60)).padStart(2, "0");
  const ss = String(oauthRemaining % 60).padStart(2, "0");

  return (
    <div className="fixed inset-0 z-50 bg-black/45 flex items-center justify-center p-4">
      <div className="anim-pop w-full max-w-lg toy-card rounded-3xl overflow-hidden">
        <div className="px-5 py-4 border-b-2 border-[var(--card-border)] tint-3 flex items-center justify-between">
          <div>
            <h2 className="text-sm font-bold">✨ 欢迎新噜噜入住能量屋</h2>
            <p className="text-xs text-[var(--muted-foreground)] mt-0.5">
              连接你的 WorkBuddy 账号，实时同步积分、每日消耗与自动签到
            </p>
          </div>
          <button
            type="button"
            onClick={() => {
              stopPolling();
              onClose();
            }}
            className="bouncy-btn px-3 py-1 rounded-xl bg-[var(--card)] text-xs font-bold cursor-pointer"
          >
            取消
          </button>
        </div>

        <div className="px-5 pt-3 border-b-2 border-[var(--card-border)] flex gap-1.5 overflow-x-auto no-scrollbar text-xs">
          {(
            [
              { id: "oauth", label: "🌐 浏览器 OAuth" },
              { id: "apikey", label: "🔑 API Key" },
              { id: "desktop", label: "🖥️ 桌面端同步" },
              { id: "import", label: "📦 文件导入" },
            ] as { id: MethodTab; label: string }[]
          ).map((t) => (
            <button
              key={t.id}
              type="button"
              onClick={() => setMethod(t.id)}
              className={`px-3 py-2 font-bold border-b-2 whitespace-nowrap cursor-pointer ${
                method === t.id
                  ? "border-[var(--primary)] text-[var(--primary)]"
                  : "border-transparent text-[var(--muted-foreground)]"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>

        <div className="p-5 space-y-4 text-xs">
          <div className="space-y-1.5">
            <div className="font-bold">选择要连接的站点</div>
            <div className="grid grid-cols-2 gap-2.5">
              {(
                [
                  { id: "workbuddy", title: "🇨🇳 WorkBuddy 国内版", host: "copilot.tencent.com" },
                  { id: "workbuddy-ai", title: "🌍 WorkBuddy AI 国际版", host: "www.workbuddy.ai" },
                ] as { id: SiteId; title: string; host: string }[]
              ).map((s) => (
                <button
                  key={s.id}
                  type="button"
                  onClick={() => setSite(s.id)}
                  className={`p-3 rounded-2xl border-2 text-left cursor-pointer transition-all ${
                    site === s.id
                      ? "border-[var(--primary)] tint-3"
                      : "border-[var(--border)] bg-[var(--background)] opacity-80"
                  }`}
                >
                  <div className="font-bold">{s.title}</div>
                  <div className="text-[var(--muted-foreground)] mt-0.5 font-mono">{s.host}</div>
                </button>
              ))}
            </div>
          </div>

          {method === "oauth" && (
            <div className="space-y-3">
              <p className="text-[var(--muted-foreground)] leading-relaxed">
                将使用系统默认浏览器打开官方登录页，登录后可在页面挑选「个人 / 企业团队 / 公益教育版」，后台自动轮询回调无需手动复制粘贴。
              </p>
              {!oauthState ? (
                <button
                  type="button"
                  disabled={busy}
                  onClick={handleStartOAuth}
                  className="bouncy-btn bouncy-btn-primary w-full py-2.5 rounded-2xl bg-[var(--primary)] text-[var(--primary-foreground)] font-bold cursor-pointer disabled:opacity-60"
                >
                  {busy ? "正在准备登录页..." : "🚀 打开官方登录页并等待回调"}
                </button>
              ) : (
                <div className="rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] p-4 space-y-3">
                  <div className="flex items-center justify-between">
                    <div className="flex items-center gap-2 font-bold">
                      <span className="w-2.5 h-2.5 rounded-full bg-[var(--primary)] animate-ping" />
                      <span>等待浏览器完成授权中...</span>
                    </div>
                    <span className="font-mono tabular-nums text-[var(--muted-foreground)]">
                      {mm}:{ss}
                    </span>
                  </div>
                  <div className="flex gap-2">
                    {oauthUrl && (
                      <button
                        type="button"
                        onClick={() => tauriApi.openExternalUrl(oauthUrl)}
                        className="bouncy-btn flex-1 py-2 rounded-xl bg-[var(--card)] font-bold cursor-pointer"
                      >
                        重新打开浏览器
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={stopPolling}
                      className="bouncy-btn px-3 py-2 rounded-xl bg-[var(--card)] font-bold cursor-pointer"
                    >
                      中止等待
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}

          {method === "apikey" && (
            <div className="space-y-3">
              <div className="space-y-1.5">
                <label htmlFor="apikey-input" className="block font-bold">
                  输入 API Key
                </label>
                <input
                  id="apikey-input"
                  type="text"
                  value={apiKeyInput}
                  onChange={(e) => setApiKeyInput(e.target.value)}
                  placeholder="ck_live_... 或 pt_..."
                  className="w-full px-3 py-2 rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] font-mono text-xs"
                />
              </div>
              <div className="rounded-2xl bg-[var(--background)] border border-[var(--border)] p-3 text-[var(--muted-foreground)]">
                💡 API Key 模式官方接口不返回剩余积分；仅 `ck_` / `pt_` 前缀的 Key 可读取 `/v3/config` 动态模型列表。
              </div>
              <button
                type="button"
                disabled={busy}
                onClick={handleAddApiKey}
                className="bouncy-btn bouncy-btn-primary w-full py-2.5 rounded-2xl bg-[var(--primary)] text-[var(--primary-foreground)] font-bold cursor-pointer disabled:opacity-60"
              >
                🔑 绑定 API Key
              </button>
            </div>
          )}

          {method === "desktop" && (
            <div className="space-y-3">
              <div className="rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] p-3.5 space-y-1.5">
                <div
                  className={`font-bold ${
                    desktopProbe?.canImport
                      ? "text-[var(--success)]"
                      : "text-[var(--warning)]"
                  }`}
                >
                  {desktopProbe?.message ?? "正在探测本地 WorkBuddy 桌面客户端..."}
                </div>
                {desktopProbe && (
                  <div className="font-mono text-[var(--muted-foreground)] break-all">
                    {desktopProbe.path}
                  </div>
                )}
              </div>
              {desktopProbe?.canImport && (
                <button
                  type="button"
                  disabled={busy}
                  onClick={handleImportDesktop}
                  className="bouncy-btn bouncy-btn-primary w-full py-2.5 rounded-2xl bg-[var(--primary)] text-[var(--primary-foreground)] font-bold cursor-pointer"
                >
                  🖥️ 挂载桌面端当前登录账号
                </button>
              )}
            </div>
          )}

          {method === "import" && (
            <div className="space-y-3">
              <label className="block rounded-2xl border-2 border-dashed border-[var(--border)] bg-[var(--background)] p-4 text-center space-y-1 cursor-pointer hover:border-[var(--primary)]">
                <div className="font-bold">📦 点击选择 `.info` 或 `auth.json` 文件</div>
                <div className="text-[var(--muted-foreground)]">
                  或直接在下方粘贴 JSON 内容
                </div>
                <input
                  type="file"
                  accept=".json,.info,.txt"
                  onChange={handleFilePicked}
                  className="hidden"
                />
              </label>
              <textarea
                rows={4}
                value={importJson}
                onChange={(e) => setImportJson(e.target.value)}
                placeholder='{"accessToken": "...", "refreshToken": "..."}'
                className="w-full p-2.5 rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] font-mono text-xs"
              />
              <div className="rounded-2xl tint-3 border border-[var(--border)] p-2.5 leading-relaxed">
                ⚠️ 导入后会立即向官方刷新一次 Token 以验证有效性，原本导出的客户端登录态将会下线。
              </div>
              <button
                type="button"
                disabled={busy}
                onClick={handleImportJson}
                className="bouncy-btn bouncy-btn-primary w-full py-2.5 rounded-2xl bg-[var(--primary)] text-[var(--primary-foreground)] font-bold cursor-pointer"
              >
                ✨ 验证并导入凭证
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
