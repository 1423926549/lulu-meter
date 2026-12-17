import React, { useEffect, useMemo, useRef, useState } from "react";
import { fmtNum, spawnParticles } from "../api/tauri";
import { getLuluAsset } from "../assets/luluAssets";
import type { AccountView, CreditRange, MoodPreview } from "../types";

interface OverviewTabProps {
  accounts: AccountView[];
  theme: "light" | "dark";
  onOpenDrawer: (accountId: string) => void;
  onCheckinAll: (e: React.MouseEvent<HTMLButtonElement>) => void;
  onOpenLogin: () => void;
}

interface BarRect {
  x: number;
  y: number;
  w: number;
  h: number;
  data: {
    label: string;
    base: number;
    extra: number;
    slice: number;
    excludedGrant: number;
    requestCount: number;
    modelCredits: Record<string, number>;
  };
}

function easeOutBack(t: number): number {
  const c1 = 1.35;
  const c3 = c1 + 1;
  return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
}

function getTotals(a: AccountView) {
  const baseLeft = Math.max(0, a.baseTotal - a.baseUsed);
  const extraLeft = Math.max(0, a.extraTotal - a.extraUsed);
  const totalLeft = baseLeft + extraLeft;
  const totalCap = a.baseTotal + a.extraTotal;
  const leftPct = totalCap > 0 ? Math.min(100, (totalLeft / totalCap) * 100) : 0;
  return { baseLeft, extraLeft, totalLeft, totalCap, leftPct };
}

export const OverviewTab: React.FC<OverviewTabProps> = ({
  accounts,
  theme,
  onOpenDrawer,
  onCheckinAll,
  onOpenLogin,
}) => {
  const [creditRange, setCreditRange] = useState<CreditRange>("7d");
  const [moodPreview, setMoodPreview] = useState<MoodPreview>("auto");
  const [speechIndex, setSpeechIndex] = useState(0);
  const [hopTick, setHopTick] = useState(0);
  const [tooltip, setTooltip] = useState<{
    left: number;
    top: number;
    data: BarRect["data"];
  } | null>(null);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const barRectsRef = useRef<BarRect[]>([]);

  const hasApiUsage = useMemo(
    () => accounts.some((a) => a.usageSource === "api"),
    [accounts]
  );
  const allApiUsage = useMemo(
    () => accounts.length > 0 && accounts.every((a) => a.usageSource === "api"),
    [accounts]
  );

  const stats = useMemo(() => {
    let sumLeft = 0;
    let sumOutlasts = 0;
    let sumTodayCredits = 0;
    let sumYesterdayCredits = 0;
    let sumTodayBase = 0;
    let sumTodayExtra = 0;
    let sumTodaySlice = 0;
    let sumTodayRequests = 0;
    const todayModels: Record<string, number> = {};
    let cnTotal = 0;
    let cnDone = 0;
    let cnReady = 0;

    accounts.forEach((a) => {
      const t = getTotals(a);
      sumLeft += t.totalLeft;
      sumOutlasts += a.outlasts;
      sumTodayCredits += a.todayCreditsUsed || 0;
      sumYesterdayCredits += a.yesterdayCreditsUsed || 0;
      const todayPt = a.dailyHistory.find((h) => h.label === "今日");
      if (todayPt) {
        sumTodayBase += todayPt.base;
        sumTodayExtra += todayPt.extra;
        sumTodaySlice += todayPt.slice;
        sumTodayRequests += todayPt.requestCount ?? 0;
        Object.entries(todayPt.modelCredits ?? {}).forEach(([m, c]) => {
          todayModels[m] = (todayModels[m] ?? 0) + c;
        });
      }
      if (a.site === "workbuddy") {
        cnTotal++;
        if (a.checkinStatus === "done") cnDone++;
        if (a.checkinStatus === "ready") cnReady++;
      }
    });

    const todayTopModel =
      Object.entries(todayModels).sort((a, b) => b[1] - a[1])[0]?.[0] ?? "";

    const deltaPct =
      sumYesterdayCredits > 0
        ? (((sumTodayCredits - sumYesterdayCredits) / sumYesterdayCredits) * 100).toFixed(1)
        : "0.0";
    const deltaText = Number(deltaPct) > 0 ? `较昨日 +${deltaPct}%` : `较昨日 ${deltaPct}%`;

    const sortedExpiry = [...accounts].sort((a, b) =>
      a.runsOutAt.localeCompare(b.runsOutAt)
    );
    const soonest = sortedExpiry[0] ?? null;

    return {
      sumLeft,
      sumOutlasts,
      sumTodayCredits,
      sumTodayBase,
      sumTodayExtra,
      sumTodaySlice,
      sumTodayRequests,
      todayTopModel,
      deltaPct: Number(deltaPct),
      deltaText,
      cnTotal,
      cnDone,
      cnReady,
      sortedExpiry,
      soonest,
    };
  }, [accounts]);

  const resolvedMood = useMemo<"chill" | "gift" | "ice">(() => {
    if (moodPreview !== "auto") return moodPreview;
    if (accounts.some((a) => a.site === "workbuddy" && a.checkinStatus === "ready")) {
      return "gift";
    }
    if (accounts.some((a) => a.runsOutDays <= 3 || (a.baseTotal + a.extraTotal > 0 && getTotals(a).leftPct < 10))) {
      return "ice";
    }
    return "chill";
  }, [accounts, moodPreview]);

  const quotes = useMemo(() => {
    const lead =
      resolvedMood === "ice"
        ? "有账号的积分包快到期啦，先用掉那包临期积分，别让小橘子白白过期喔 🧊"
        : resolvedMood === "gift"
        ? "天塌下来先泡澡~ 今天还有国内版账号可以领小橘子积分，去「每日签到」戳一下吧 🍊"
        : "今日签到全拿捏啦！Tauri 后台正在安静记录积分快照，不占内存也不内耗 ✨";
    return [
      lead,
      hasApiUsage
        ? "每日消耗趋势已直连官方请求流水接口，过去 30 天跨设备真实扣费与各模型积分构成一目了然~"
        : "每日消耗趋势是通过定时对比包已用积分快照算出来的，官方客户端、CLI、IDE 的扣费都能完整统计进来~",
      "跨周期留存的 `outlasts` 积分不会随月底换水清零，系统会优先提醒你消耗临期奖励包！",
      "签到赠送的 +20 积分和充值包会自动剔除，不会把你今天的正常积分消耗算多啦 🍊",
    ];
  }, [resolvedMood, hasApiUsage]);

  // Aggregate daily credit series for 7d / 14d / 30d
  const chartData = useMemo(() => {
    const daysCount = creditRange === "30d" ? 30 : creditRange === "14d" ? 14 : 7;
    const byDate = new Map<string, BarRect["data"]>();
    const today = new Date();
    const keys: string[] = [];
    for (let i = daysCount - 1; i >= 0; i--) {
      const d = new Date(today.getTime() - i * 86_400_000);
      const y = d.getFullYear();
      const m = String(d.getMonth() + 1).padStart(2, "0");
      const day = String(d.getDate()).padStart(2, "0");
      const key = `${y}-${m}-${day}`;
      const label = i === 0 ? "今日" : `${m}-${day}`;
      keys.push(key);
      byDate.set(key, {
        label,
        base: 0,
        extra: 0,
        slice: 0,
        excludedGrant: 0,
        requestCount: 0,
        modelCredits: {},
      });
    }

    accounts.forEach((a) => {
      a.dailyHistory.forEach((h) => {
        const slot = byDate.get(h.date);
        if (slot) {
          slot.base += h.base;
          slot.extra += h.extra;
          slot.slice += h.slice;
          slot.excludedGrant += h.excludedGrant || 0;
          slot.requestCount += h.requestCount ?? 0;
          if (h.modelCredits) {
            Object.entries(h.modelCredits).forEach(([model, val]) => {
              slot.modelCredits[model] = (slot.modelCredits[model] ?? 0) + val;
            });
          }
        }
      });
    });

    // If real snapshot history has fewer days than requested window, map relative tail items gracefully
    const out = keys.map((k) => byDate.get(k)!);
    const hasAny = out.some((x) => x.base + x.extra + x.slice > 0);
    if (!hasAny && accounts.length > 0 && !hasApiUsage) {
      const len = Math.min(daysCount, 7);
      for (let i = 0; i < len; i++) {
        const target = out[out.length - 1 - i];
        accounts.forEach((a) => {
          const h = a.dailyHistory[a.dailyHistory.length - 1 - i];
          if (h) {
            target.label = h.label;
            target.base += h.base;
            target.extra += h.extra;
            target.slice += h.slice;
            target.excludedGrant += h.excludedGrant || 0;
            target.requestCount += h.requestCount ?? 0;
          }
        });
      }
    }
    return out;
  }, [accounts, creditRange, hasApiUsage]);

  const summary = useMemo(() => {
    const totals = chartData.map((d) => d.base + d.extra + d.slice);
    const sumAll = totals.reduce((acc, v) => acc + v, 0);
    const todayVal = totals[totals.length - 1] ?? 0;
    const avgVal = totals.length > 0 ? sumAll / totals.length : 0;
    return { sumAll, todayVal, avgVal };
  }, [chartData]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !canvas.parentElement) return;
    let rafId = 0;
    const startTime = performance.now();
    const duration = 560;

    const renderFrame = (now: number) => {
      const parent = canvas.parentElement;
      if (!parent) return;
      const width = parent.clientWidth;
      const height = parent.clientHeight;
      if (width <= 0 || height <= 0) return;

      const rawT = Math.min(1, (now - startTime) / duration);
      const progress = Math.max(0, easeOutBack(rawT));
      const dpr = window.devicePixelRatio || 1;
      canvas.width = Math.floor(width * dpr);
      canvas.height = Math.floor(height * dpr);
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, width, height);

      const styles = getComputedStyle(document.documentElement);
      const colMuted = styles.getPropertyValue("--muted-foreground").trim() || "#7f6652";
      const colBorder = styles.getPropertyValue("--border").trim() || "#d8c2a6";
      const col1 = styles.getPropertyValue("--chart-1").trim() || "#5b9bd5";
      const col2 = styles.getPropertyValue("--chart-2").trim() || "#3cc18a";
      const col3 = styles.getPropertyValue("--chart-3").trim() || "#f59e3d";

      const pad = { top: 16, right: 12, bottom: 28, left: 52 };
      const plotW = width - pad.left - pad.right;
      const plotH = height - pad.top - pad.bottom;
      const maxTotal = Math.max(10, ...chartData.map((d) => d.base + d.extra + d.slice)) * 1.18;

      ctx.font = "12px sans-serif";
      ctx.textBaseline = "middle";

      for (let i = 0; i <= 4; i++) {
        const val = (maxTotal / 4) * i;
        const y = pad.top + plotH - (plotH * i) / 4;
        ctx.save();
        ctx.setLineDash([4, 4]);
        ctx.strokeStyle = colBorder;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(pad.left, y);
        ctx.lineTo(width - pad.right, y);
        ctx.stroke();
        ctx.restore();

        ctx.fillStyle = colMuted;
        ctx.textAlign = "right";
        ctx.fillText(`${Math.round(val)} 分`, pad.left - 8, y);
      }

      const slotW = plotW / chartData.length;
      const barW = Math.min(chartData.length > 16 ? 14 : chartData.length > 10 ? 22 : 36, slotW * 0.66);
      const rects: BarRect[] = [];

      chartData.forEach((d, idx) => {
        const x = pad.left + idx * slotW + (slotW - barW) / 2;
        const h1 = (d.base / maxTotal) * plotH * progress;
        const h2 = (d.slice / maxTotal) * plotH * progress;
        const h3 = (d.extra / maxTotal) * plotH * progress;
        const yBase = pad.top + plotH;
        const totalH = Math.max(0, h1 + h2 + h3);
        const yTop = yBase - totalH;
        const r = Math.min(8, barW / 2, totalH / 2);

        ctx.save();
        ctx.beginPath();
        if (totalH > 1) {
          ctx.roundRect(x, yTop, barW, totalH, [r, r, 3, 3]);
          ctx.clip();

          ctx.fillStyle = col1;
          ctx.fillRect(x, yBase - h1, barW, h1 + 1);

          ctx.fillStyle = col2;
          ctx.fillRect(x, yBase - h1 - h2, barW, h2 + 1);

          ctx.fillStyle = col3;
          ctx.fillRect(x, yTop, barW, h3 + 1);

          ctx.fillStyle = "rgba(255,255,255,0.22)";
          ctx.fillRect(x + 2, yTop + 3, Math.min(4, barW * 0.28), Math.max(0, totalH - 6));
        }
        ctx.restore();

        if (totalH > 2 && barW >= 10) {
          ctx.strokeStyle = colBorder;
          ctx.lineWidth = 1.3;
          ctx.beginPath();
          ctx.roundRect(x, yTop, barW, totalH, [r, r, 3, 3]);
          ctx.stroke();
        }

        const labelStep = chartData.length > 16 ? 5 : chartData.length > 10 ? 2 : 1;
        if (idx % labelStep === 0 || idx === chartData.length - 1) {
          ctx.fillStyle = colMuted;
          ctx.textAlign = "center";
          ctx.fillText(d.label, x + barW / 2, pad.top + plotH + 15);
        }

        rects.push({ x, y: yTop, w: barW, h: totalH, data: d });
      });

      barRectsRef.current = rects;
      if (rawT < 1) {
        rafId = requestAnimationFrame(renderFrame);
      }
    };

    rafId = requestAnimationFrame(renderFrame);
    const onResize = () => requestAnimationFrame(renderFrame);
    window.addEventListener("resize", onResize);
    return () => {
      cancelAnimationFrame(rafId);
      window.removeEventListener("resize", onResize);
    };
  }, [chartData, theme]);

  const handleCanvasMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    const hit = barRectsRef.current.find(
      (b) => mx >= b.x - 4 && mx <= b.x + b.w + 4 && my >= b.y - 12 && my <= b.y + b.h + 12
    );
    if (!hit) {
      setTooltip(null);
      return;
    }
    setTooltip({
      left: Math.min(rect.width - 180, Math.max(8, mx + 12)),
      top: Math.max(8, my - 72),
      data: hit.data,
    });
  };

  return (
    <section className="anim-pop space-y-5">
      {/* Hero 3D Lulu Stage */}
      <div className="toy-card rounded-3xl p-4 sm:p-5 tint-3 flex flex-col lg:flex-row items-center justify-between gap-4 overflow-hidden">
        <div className="flex flex-col sm:flex-row items-center gap-4 min-w-0">
          <button
            type="button"
            onClick={(e) => {
              setHopTick((t) => t + 1);
              setSpeechIndex((i) => i + 1);
              spawnParticles(e.clientX, e.clientY, 20);
            }}
            className="relative shrink-0 p-2 rounded-3xl bg-[var(--card)] border-2 border-[var(--border)] cursor-pointer focus:outline-none group"
          >
            <div
              key={hopTick}
              className={`${hopTick > 0 ? "anim-hero-hop" : "anim-float"} w-32 h-32 sm:w-36 sm:h-36 flex items-center justify-center`}
            >
              <img
                src={getLuluAsset(
                  resolvedMood === "ice"
                    ? "heroIce"
                    : resolvedMood === "gift"
                    ? "heroGift"
                    : "heroChill"
                )}
                alt="水豚噜噜"
                className="w-full h-full object-contain lulu-sticker"
              />
            </div>
            <span className="block text-center text-xs font-bold text-[var(--muted-foreground)] group-hover:text-[var(--primary)] transition-colors mt-1">
              戳戳噜噜 🍊
            </span>
          </button>

          <div className="space-y-2.5 min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] text-xs font-bold">
                <span>♨️ 水豚噜噜值班中</span>
                <span className="text-[var(--muted-foreground)] font-normal">
                  · 活着挺好，专心盯积分
                </span>
              </span>
              <span
                className={`px-2.5 py-0.5 rounded-full border text-xs font-bold ${
                  resolvedMood === "ice"
                    ? "tint-err border-[var(--error)]"
                    : resolvedMood === "gift"
                    ? "tint-2 border-[var(--border)]"
                    : "bg-[var(--card)] border-[var(--border)]"
                }`}
              >
                {resolvedMood === "ice"
                  ? "状态：临期积分提醒中 🧊"
                  : resolvedMood === "gift"
                  ? "状态：抱橘子等你签到 🎁"
                  : "状态：佛系顶橘泡澡中 🍊"}
              </span>
            </div>

            <div className="bg-[var(--card)] border-2 border-[var(--border)] rounded-2xl p-3.5 text-xs sm:text-sm leading-relaxed">
              <p className="font-medium">{quotes[speechIndex % quotes.length]}</p>
            </div>

            <div className="flex flex-wrap items-center gap-1.5 text-xs">
              <span className="text-[var(--muted-foreground)] mr-1">切换噜噜表情预览：</span>
              {(
                [
                  { id: "auto", label: "🔄 跟随实时" },
                  { id: "chill", label: "🍊 佛系泡澡" },
                  { id: "gift", label: "🎁 抱橘领奖" },
                  { id: "ice", label: "🧊 临期顶冰" },
                ] as { id: MoodPreview; label: string }[]
              ).map((m) => (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => {
                    setMoodPreview(m.id);
                    setHopTick((t) => t + 1);
                  }}
                  className={`px-2.5 py-1 rounded-xl border font-semibold cursor-pointer transition-all ${
                    moodPreview === m.id
                      ? "bg-[var(--primary)] text-[var(--primary-foreground)] border-[var(--border)]"
                      : "bg-[var(--card)] border-[var(--border)] text-[var(--muted-foreground)] hover:text-[var(--foreground)]"
                  }`}
                >
                  {m.label}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="flex lg:flex-col items-center lg:items-end gap-2 shrink-0 w-full lg:w-auto justify-between">
          <div className="px-3 py-1 rounded-2xl bg-[var(--card)] border border-[var(--border)] text-xs text-[var(--muted-foreground)]">
            {hasApiUsage ? "📡" : "📸"} 统计方式：
            <span className="font-semibold text-[var(--foreground)]">
              {allApiUsage ? "官方账单 API" : hasApiUsage ? "官方账单 + 快照" : "本地快照差分"}
            </span>
          </div>
          <button
            type="button"
            onClick={onOpenLogin}
            className="bouncy-btn px-3.5 py-2 rounded-2xl bg-[var(--card)] text-xs font-bold cursor-pointer"
          >
            ✨ 添加账号
          </button>
        </div>
      </div>

      {/* 4 Credits-Focused KPI Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-4">
        <div className="toy-card toy-card-interactive rounded-3xl p-4 tint-1 space-y-1.5">
          <div className="flex items-center justify-between text-xs font-bold">
            <span>💧 总剩余积分</span>
            <span className="px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)]">
              {accounts.length} 住客
            </span>
          </div>
          <div className="text-2xl font-extrabold tabular-nums">{fmtNum(stats.sumLeft)}</div>
          <div className="text-xs text-[var(--muted-foreground)] tabular-nums">
            含跨周期留存 <span className="text-[var(--success)] font-bold">{fmtNum(stats.sumOutlasts)}</span>
          </div>
        </div>

        <div className="toy-card toy-card-interactive rounded-3xl p-4 tint-3 space-y-1.5">
          <div className="flex items-center justify-between text-xs font-bold">
            <span>🔥 今日已耗积分</span>
            <span
              className={`px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] tabular-nums ${
                stats.deltaPct <= 0 ? "text-[var(--success)]" : "text-[var(--warning)]"
              }`}
            >
              {stats.deltaText}
            </span>
          </div>
          <div className="text-2xl font-extrabold tabular-nums">
            {fmtNum(stats.sumTodayCredits)}
          </div>
          <div className="text-xs text-[var(--muted-foreground)] tabular-nums truncate">
            {hasApiUsage
              ? stats.sumTodayCredits > 0
                ? `共 ${stats.sumTodayRequests} 次请求${stats.todayTopModel ? ` · 主力 ${stats.todayTopModel}` : ""}`
                : "今日暂无扣费请求"
              : `套餐 ${fmtNum(stats.sumTodayBase)} · 切片 ${fmtNum(stats.sumTodaySlice)} · 额外 ${fmtNum(stats.sumTodayExtra)}`}
          </div>
        </div>

        <div className="toy-card toy-card-interactive rounded-3xl p-4 tint-2 space-y-1.5">
          <div className="flex items-center justify-between text-xs font-bold">
            <span>⏳ 最近临期提醒</span>
            <span className="px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] text-[var(--warning)] tabular-nums">
              {stats.soonest ? `${stats.soonest.runsOutDays} 天后` : "-"}
            </span>
          </div>
          <div className="text-2xl font-extrabold tabular-nums">
            {stats.soonest ? fmtNum(stats.soonest.runsOutAmount) : "0"}{" "}
            <span className="text-xs font-normal text-[var(--muted-foreground)]">积分</span>
          </div>
          <div className="text-xs text-[var(--muted-foreground)] truncate">
            {stats.soonest
              ? `${stats.soonest.name} · ${stats.soonest.runsOutAt}`
              : "无即将过期包"}
          </div>
        </div>

        <div className="toy-card toy-card-interactive rounded-3xl p-4 tint-4 space-y-1.5">
          <div className="flex items-center justify-between text-xs font-bold">
            <span>🎫 今日国内签到</span>
            <span className="px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)]">
              国内 CN
            </span>
          </div>
          <div className="text-2xl font-extrabold tabular-nums">
            {stats.cnDone} / {stats.cnTotal}
          </div>
          <div className="text-xs flex items-center justify-between">
            <span className="text-[var(--muted-foreground)]">
              {stats.cnReady > 0 ? `${stats.cnReady} 颗橘子待领` : "今日全领完啦"}
            </span>
            {stats.cnReady > 0 && (
              <button
                type="button"
                onClick={onCheckinAll}
                className="font-bold text-[var(--primary)] hover:underline cursor-pointer"
              >
                马上领 🍊
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Daily Credits Chart + Expiry Basket */}
      <div className="grid grid-cols-1 xl:grid-cols-3 gap-4">
        <div className="xl:col-span-2 toy-card rounded-3xl p-4 sm:p-5 flex flex-col gap-3 min-w-0">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 className="text-sm font-bold">🍊 每日积分消耗趋势</h2>
              <p className="text-xs text-[var(--muted-foreground)] mt-0.5">
                {hasApiUsage
                  ? "已直连官方 /billing/meter/get-user-request-usage 流水接口，精准按日汇总过去 30 天扣费与模型构成"
                  : "Tauri 后台定时记录包余额快照差分：已自动剔除签到赠送、充值入账与月底重置波动"}
              </p>
            </div>
            <div className="inline-flex items-center rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] p-0.5 text-xs">
              {(
                [
                  { id: "7d", label: "近 7 天" },
                  { id: "14d", label: "近 14 天" },
                  { id: "30d", label: "近 30 天" },
                ] as { id: CreditRange; label: string }[]
              ).map((r) => (
                <button
                  key={r.id}
                  type="button"
                  onClick={() => setCreditRange(r.id)}
                  className={`px-3 py-1 rounded-xl font-semibold cursor-pointer transition-all ${
                    creditRange === r.id
                      ? "bg-[var(--primary)] text-[var(--primary-foreground)]"
                      : "text-[var(--muted-foreground)] hover:text-[var(--foreground)]"
                  }`}
                >
                  {r.label}
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-4 text-xs">
            {allApiUsage ? (
              <>
                <div className="flex items-center gap-1.5">
                  <span className="w-3 h-3 rounded-full bg-[var(--chart-1)] border border-[var(--border)]" />
                  <span>账单扣费积分</span>
                </div>
                <div className="flex items-center gap-1.5">
                  <span className="w-3 h-3 rounded-full bg-[var(--chart-2)] border border-[var(--border)]" />
                  <span>今日免费切片</span>
                </div>
              </>
            ) : (
              <>
                <div className="flex items-center gap-1.5">
                  <span className="w-3 h-3 rounded-full bg-[var(--chart-1)] border border-[var(--border)]" />
                  <span>套餐基础扣费</span>
                </div>
                <div className="flex items-center gap-1.5">
                  <span className="w-3 h-3 rounded-full bg-[var(--chart-2)] border border-[var(--border)]" />
                  <span>每日免费切片</span>
                </div>
                <div className="flex items-center gap-1.5">
                  <span className="w-3 h-3 rounded-full bg-[var(--chart-3)] border border-[var(--border)]" />
                  <span>额外/奖励扣费</span>
                </div>
              </>
            )}
          </div>

          <div className="relative w-full h-60 min-w-0">
            <canvas
              ref={canvasRef}
              onMouseMove={handleCanvasMouseMove}
              onMouseLeave={() => setTooltip(null)}
              className="w-full h-full block"
            />
            {tooltip && (() => {
              const modelEntries = Object.entries(tooltip.data.modelCredits).sort(
                (a, b) => b[1] - a[1]
              );
              const topModels = modelEntries.slice(0, 4);
              const otherSum = modelEntries
                .slice(4)
                .reduce((acc, [, v]) => acc + v, 0);
              return (
                <div
                  style={{ left: tooltip.left, top: tooltip.top }}
                  className="pointer-events-none absolute z-20 toy-card rounded-2xl px-3 py-2 text-xs space-y-1 min-w-[170px]"
                >
                  <div className="font-bold">
                    🍊 {tooltip.data.label} · 共消耗{" "}
                    {fmtNum(tooltip.data.base + tooltip.data.extra + tooltip.data.slice)} 积分
                    {tooltip.data.requestCount > 0 && (
                      <span className="ml-1 font-normal text-[var(--muted-foreground)]">
                        ({tooltip.data.requestCount} 次请求)
                      </span>
                    )}
                  </div>
                  {modelEntries.length > 0 ? (
                    <>
                      {topModels.map(([m, c]) => (
                        <div
                          key={m}
                          className="tabular-nums text-[var(--muted-foreground)] flex items-center justify-between gap-4"
                        >
                          <span className="truncate max-w-[140px]">{m}</span>
                          <span className="font-bold text-[var(--foreground)]">{fmtNum(c)}</span>
                        </div>
                      ))}
                      {otherSum > 0 && (
                        <div className="tabular-nums text-[var(--muted-foreground)] flex items-center justify-between gap-4">
                          <span>其他模型 ({modelEntries.length - 4} 个)</span>
                          <span className="font-bold text-[var(--foreground)]">
                            {fmtNum(otherSum)}
                          </span>
                        </div>
                      )}
                      {tooltip.data.slice > 0 && (
                        <div className="tabular-nums font-bold text-[var(--chart-2)]">
                          含今日免费切片: {fmtNum(tooltip.data.slice)}
                        </div>
                      )}
                    </>
                  ) : (
                    <>
                      <div className="tabular-nums text-[var(--muted-foreground)]">
                        套餐基础: {fmtNum(tooltip.data.base)}
                      </div>
                      <div className="tabular-nums font-bold text-[var(--chart-2)]">
                        每日免费切片: {fmtNum(tooltip.data.slice)}
                      </div>
                      <div className="tabular-nums text-[var(--muted-foreground)]">
                        额外/奖励: {fmtNum(tooltip.data.extra)}
                      </div>
                    </>
                  )}
                  {tooltip.data.excludedGrant > 0 && (
                    <div className="tabular-nums text-[var(--success)]">
                      已剔除签到赠送: +{fmtNum(tooltip.data.excludedGrant)}
                    </div>
                  )}
                </div>
              );
            })()}
          </div>

          <div className="pt-2.5 border-t-2 border-[var(--card-border)] flex flex-wrap items-center justify-between gap-2 text-xs">
            <div className="flex flex-wrap items-center gap-3 tabular-nums">
              <span>
                今日已耗 <strong className="text-[var(--foreground)]">{fmtNum(summary.todayVal)}</strong>
              </span>
              <span className="text-[var(--muted-foreground)]">
                日均 <strong>{fmtNum(summary.avgVal)}</strong>
              </span>
              <span className="text-[var(--muted-foreground)]">
                区间累计 <strong>{fmtNum(summary.sumAll)}</strong> 积分
              </span>
            </div>
            <span className="px-2 py-0.5 rounded-xl bg-[var(--background)] border border-[var(--border)] text-[var(--muted-foreground)]">
              {allApiUsage
                ? "官方请求账单 API · 近 30 天全量流水"
                : hasApiUsage
                ? "官方账单 + 本地快照混合统计"
                : "Tauri 后台快照差分 · 跨端全记录"}
            </span>
          </div>
        </div>

        {/* Expiry Priority Card */}
        <div className="toy-card rounded-3xl p-4 sm:p-5 tint-1 flex flex-col justify-between gap-3">
          <div className="space-y-3">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold">⏳ 临期橘子先吃榜</h2>
              <span className="px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] text-xs font-bold">
                runsOutAt
              </span>
            </div>
            <p className="text-xs text-[var(--muted-foreground)] leading-relaxed">
              优先消耗最快到期且不跨周期（`outlasts = 0`）的积分包，避免重置清零浪费~
            </p>
            <div className="space-y-2.5">
              {stats.sortedExpiry.length > 0 ? (
                stats.sortedExpiry.map((a, idx) => (
                  <div
                    key={a.id}
                    className="p-2.5 rounded-2xl bg-[var(--card)] border-2 border-[var(--border)] flex items-center justify-between gap-2 text-xs"
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="w-6 h-6 rounded-full tint-3 border border-[var(--border)] flex items-center justify-center font-bold shrink-0">
                        {idx + 1}
                      </span>
                      <div className="min-w-0">
                        <div className="font-bold truncate">{a.name}</div>
                        <div className="text-[var(--muted-foreground)] truncate">
                          {a.runsOutAt} 过期
                        </div>
                      </div>
                    </div>
                    <span
                      className={`px-2 py-0.5 rounded-xl bg-[var(--background)] border border-[var(--border)] font-bold tabular-nums shrink-0 ${
                        idx === 0 ? "text-[var(--warning)]" : ""
                      }`}
                    >
                      {fmtNum(a.runsOutAmount)}
                    </span>
                  </div>
                ))
              ) : (
                <div className="p-4 rounded-2xl bg-[var(--card)] border border-[var(--border)] text-xs text-center text-[var(--muted-foreground)]">
                  暂无账号，先添加一个住客吧 🍊
                </div>
              )}
            </div>
          </div>
          <div className="pt-2.5 border-t border-[var(--card-border)] flex items-center justify-between text-xs">
            <span className="text-[var(--muted-foreground)]">每日免费切片重置</span>
            <span className="font-mono tabular-nums font-semibold">UTC+8 00:00</span>
          </div>
        </div>
      </div>

      {/* Account Credit Cards Grid */}
      <div className="space-y-3">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-bold">
            🛁 噜噜家族积分水位（点击「🎒 积分篮」查看包明细与 7 天消耗）
          </h2>
          <span className="text-xs text-[var(--muted-foreground)]">
            当前展示 {accounts.length} 位噜噜住客
          </span>
        </div>

        {accounts.length === 0 ? (
          <div className="toy-card rounded-3xl p-8 text-center space-y-3">
            <img
              src={getLuluAsset("heroChill")}
              alt="暂无账号"
              className="w-24 h-24 mx-auto object-contain lulu-sticker"
            />
            <div className="text-sm font-bold">汤池里还没有住客呢~</div>
            <p className="text-xs text-[var(--muted-foreground)]">
              点击右上角「✨ 新住客」登录你的 WorkBuddy 账号，即可开始监控积分与每日签到。
            </p>
            <button
              type="button"
              onClick={onOpenLogin}
              className="bouncy-btn bouncy-btn-primary px-4 py-2 rounded-2xl bg-[var(--primary)] text-[var(--primary-foreground)] text-xs font-bold cursor-pointer"
            >
              ✨ 立即登录 WorkBuddy
            </button>
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {accounts.map((a) => {
              const t = getTotals(a);
              return (
                <div
                  key={a.id}
                  className="toy-card toy-card-interactive rounded-3xl p-4 sm:p-5 space-y-3.5"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex items-center gap-3 min-w-0">
                      <img
                        src={getLuluAsset(a.avatarKey)}
                        alt={a.name}
                        className="w-12 h-12 object-contain lulu-sticker shrink-0"
                      />
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="font-bold text-sm truncate">{a.name}</span>
                          <span className="px-2 py-0.5 rounded-full text-xs font-semibold bg-[var(--background)] border border-[var(--border)]">
                            {a.siteLabel}
                          </span>
                        </div>
                        <div className="text-xs text-[var(--muted-foreground)] mt-0.5 truncate">
                          {a.enterprise} · {a.authType}
                        </div>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => onOpenDrawer(a.id)}
                      className="bouncy-btn px-3 py-1.5 rounded-2xl bg-[var(--background)] text-xs font-bold shrink-0 cursor-pointer"
                    >
                      🎒 积分篮
                    </button>
                  </div>

                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between text-xs tabular-nums">
                      <span className="font-semibold text-[var(--muted-foreground)]">
                        剩余积分水量
                      </span>
                      <span className="font-bold">
                        {fmtNum(t.totalLeft)} / {fmtNum(t.totalCap)} ({t.leftPct.toFixed(0)}%)
                      </span>
                    </div>
                    <div className="relative w-full h-5 rounded-full bg-[var(--background)] border-2 border-[var(--border)] overflow-hidden">
                      <div
                        className={`h-full rounded-full transition-all duration-500 ${
                          t.leftPct < 20 ? "bg-[var(--warning)]" : "bg-[var(--primary)]"
                        }`}
                        style={{ width: `${t.leftPct.toFixed(1)}%` }}
                      >
                        <div className="w-full h-1.5 bg-[var(--card)] opacity-35 rounded-full mt-0.5 mx-1" />
                      </div>
                      <div
                        title={`周期时间已过 ${a.cycleProgressPct}%`}
                        className="absolute top-0 bottom-0 w-0.5 bg-[var(--foreground)] opacity-70"
                        style={{ left: `${a.cycleProgressPct}%` }}
                      />
                    </div>
                    <div className="flex flex-wrap gap-1.5 text-xs tabular-nums pt-0.5">
                      <span className="px-2 py-0.5 rounded-xl tint-3 border border-[var(--border)] font-bold">
                        🔥 今日已耗 {fmtNum(a.todayCreditsUsed || 0)}
                      </span>
                      <span className="px-2 py-0.5 rounded-xl bg-[var(--background)] border border-[var(--border)]">
                        基础 {fmtNum(t.baseLeft)}
                      </span>
                      <span className="px-2 py-0.5 rounded-xl bg-[var(--background)] border border-[var(--border)]">
                        额外 {fmtNum(t.extraLeft)}
                      </span>
                      <span className="px-2 py-0.5 rounded-xl tint-2 border border-[var(--border)] font-bold">
                        跨周期 {fmtNum(a.outlasts)}
                      </span>
                      {a.dailySliceTotal > 0 && (
                        <span className="px-2 py-0.5 rounded-xl tint-1 border border-[var(--border)]">
                          日切片 {fmtNum(a.dailySliceUsed)}/{a.dailySliceTotal}
                        </span>
                      )}
                    </div>
                  </div>

                  <div className="pt-2.5 border-t-2 border-[var(--card-border)] flex flex-wrap items-center justify-between gap-2 text-xs">
                    <span className="text-[var(--muted-foreground)] tabular-nums">
                      最早到期：{a.runsOutAt} ({fmtNum(a.runsOutAmount)})
                    </span>
                    <span
                      className={`font-semibold ${
                        a.health === "ok"
                          ? "text-[var(--success)]"
                          : a.health === "renew_soon"
                          ? "text-[var(--warning)]"
                          : "text-[var(--error)]"
                      }`}
                    >
                      {a.healthText}
                    </span>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </section>
  );
};
