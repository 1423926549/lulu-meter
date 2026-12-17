import React from "react";
import { getLuluAsset } from "../assets/luluAssets";
import type { AccountView } from "../types";

interface AccountsTabProps {
  accounts: AccountView[];
  onOpenLogin: () => void;
  onRenewToken: (accountId: string, e: React.MouseEvent<HTMLButtonElement>) => void;
  onOpenDrawer: (accountId: string) => void;
  onRemoveAccount: (accountId: string) => void;
}

export const AccountsTab: React.FC<AccountsTabProps> = ({
  accounts,
  onOpenLogin,
  onRenewToken,
  onOpenDrawer,
  onRemoveAccount,
}) => {
  return (
    <section className="anim-pop space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-bold">🍊 噜噜住客登记处</h1>
          <p className="text-xs text-[var(--muted-foreground)] mt-0.5">
            支持浏览器 OAuth 1s 轮询、API Key、桌面端只读探测与凭证文件导入
          </p>
        </div>
        <button
          type="button"
          onClick={onOpenLogin}
          className="bouncy-btn bouncy-btn-primary px-4 py-2 rounded-2xl text-xs font-bold bg-[var(--primary)] text-[var(--primary-foreground)] cursor-pointer"
        >
          ✨ 迎接新噜噜入住
        </button>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4 text-xs">
        <div className="toy-card rounded-3xl p-4 tint-2 space-y-1.5">
          <div className="font-bold text-sm">🔋 10 天提前静默续期</div>
          <p className="text-[var(--muted-foreground)] leading-relaxed">
            Access Token 28 天、Refresh 30 天；剩余不足 10 天或遇到 401 时自动续期，防止多端并发刷新顶号。
          </p>
        </div>
        <div className="toy-card rounded-3xl p-4 tint-4 space-y-1.5">
          <div className="font-bold text-sm">🏷️ 个人 / 企业 / 公益分池</div>
          <p className="text-[var(--muted-foreground)] leading-relaxed">
            同一账号下的团队企业版与「公益教育版」按企业名称独立存放（`昵称 · 企业名`），互不覆盖。
          </p>
        </div>
        <div className="toy-card rounded-3xl p-4 tint-3 space-y-1.5">
          <div className="font-bold text-sm">🔐 WorkBuddy 5.6+ 加密木柜</div>
          <p className="text-[var(--muted-foreground)] leading-relaxed">
            新版桌面客户端对 `.info` 登录文件做了系统加密，不可读取时请走「浏览器 OAuth」安全登录。
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {accounts.map((a) => (
          <div
            key={a.id}
            className="toy-card toy-card-interactive rounded-3xl p-4 sm:p-5 space-y-3"
          >
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-3 min-w-0">
                <img
                  src={getLuluAsset(a.avatarKey)}
                  alt={a.name}
                  className="w-14 h-14 object-contain lulu-sticker shrink-0"
                />
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="font-bold text-sm truncate">{a.name}</span>
                    <span className="px-2 py-0.5 rounded-full text-xs font-semibold bg-[var(--background)] border border-[var(--border)]">
                      {a.siteLabel}
                    </span>
                  </div>
                  <div className="text-xs text-[var(--muted-foreground)] mt-0.5">
                    {a.enterprise} · {a.authType}
                  </div>
                </div>
              </div>
              <span
                className={`px-2.5 py-1 rounded-full text-xs font-bold border border-[var(--border)] ${
                  a.health === "ok"
                    ? "tint-2 text-[var(--success)]"
                    : a.health === "renew_soon"
                    ? "tint-3 text-[var(--warning)]"
                    : "tint-err text-[var(--error)]"
                }`}
              >
                {a.healthText}
              </span>
            </div>

            <div className="grid grid-cols-2 gap-2 text-xs tabular-nums">
              <div className="p-2.5 rounded-2xl bg-[var(--background)] border border-[var(--border)]">
                <div className="text-[var(--muted-foreground)]">Access Token</div>
                <div className="font-bold mt-0.5">
                  {a.accessDaysLeft >= 900 ? "长期有效 (Key)" : `剩余 ${a.accessDaysLeft} 天`}
                </div>
              </div>
              <div className="p-2.5 rounded-2xl bg-[var(--background)] border border-[var(--border)]">
                <div className="text-[var(--muted-foreground)]">Refresh Token</div>
                <div className="font-bold mt-0.5">
                  {a.refreshDaysLeft >= 900 ? "无需续期" : `剩余 ${a.refreshDaysLeft} 天`}
                </div>
              </div>
            </div>

            <div className="flex items-center justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={(e) => onRenewToken(a.id, e)}
                className="bouncy-btn px-3 py-1.5 rounded-2xl bg-[var(--background)] text-xs font-bold cursor-pointer"
              >
                ✨ 续期
              </button>
              <button
                type="button"
                onClick={() => onOpenDrawer(a.id)}
                className="bouncy-btn px-3 py-1.5 rounded-2xl bg-[var(--background)] text-xs font-bold cursor-pointer"
              >
                🎒 详情
              </button>
              <button
                type="button"
                onClick={() => onRemoveAccount(a.id)}
                className="bouncy-btn px-3 py-1.5 rounded-2xl tint-err text-xs font-bold text-[var(--error)] cursor-pointer"
              >
                👋 退房
              </button>
            </div>
          </div>
        ))}
      </div>
    </section>
  );
};
