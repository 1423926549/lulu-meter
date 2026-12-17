import React, { useEffect, useMemo, useRef, useState } from "react";
import { fmtCny, fmtTokens, spawnParticles, tauriApi } from "../api/tauri";
import { getLuluAsset } from "../assets/luluAssets";
import type { DshDailyTokenPoint, DshRange, DshTokenSummary } from "../types";

interface DshTabProps {
  theme: "light" | "dark";
  refreshNonce: number;
  onToast: (text: string, emoji?: string) => void;
}

interface BarRect {
  x: number;
  y: number;
  w: number;
  h: number;
  data: DshDailyTokenPoint;
}

function easeOutBack(t: number): number {
  const c1 = 1.35;
  const c3 = c1 + 1;
  return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
}

export const DshTab: React.FC<DshTabProps> = ({ theme, refreshNonce, onToast }) => {
  const [rangeDays, setRangeDays] = useState<DshRange>(30);
  const [data, setData] = useState<DshTokenSummary | null>(null);
  const [loading, setLoading] = useState(true);
  const [rescanning, setRescanning] = useState(false);
  const [isScrollable, setIsScrollable] = useState(false);
  const [tooltip, setTooltip] = useState<{
    left: number;
    top: number;
    data: DshDailyTokenPoint;
  } | null>(null);

  const chartOuterRef = useRef<HTMLDivElement | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const barRectsRef = useRef<BarRect[]>([]);

  const loadStats = async (days: DshRange, force = false, e?: React.MouseEvent<HTMLButtonElement>) => {
    if (force) setRescanning(true);
    else if (!data) setLoading(true);
    try {
      const res = await tauriApi.getDshTokenStats(days, force);
      setData(res);
      if (force && e) {
        spawnParticles(e.clientX, e.clientY, 16);
        onToast(
          `已重新扫描 ${res.scannedFiles} 个 DSH 会话文件（耗时 ${res.parsedMs} ms）`,
          "⚡"
        );
      }
    } catch (err) {
      onToast(`扫描本地 DSH 失败: ${String(err)}`, "⚠️");
    } finally {
      setLoading(false);
      setRescanning(false);
    }
  };

  useEffect(() => {
    loadStats(rangeDays, false);
  }, [rangeDays, refreshNonce]);

  const dailySeries = data?.daily ?? [];

  const maxTotal = useMemo(
    () =>
      Math.max(
        1000,
        ...dailySeries.map((d) => d.inputTokens + d.cacheReadTokens + d.outputTokens)
      ) * 1.15,
    [dailySeries]
  );

  const summary = useMemo(() => {
    if (!data) return { avgTokens: 0, deltaText: "较昨日 0.0%", deltaUp: false };
    const activeDays = dailySeries.filter((d) => d.totalTokens > 0).length;
    const avgTokens = activeDays > 0 ? Math.round(data.totalTokens / activeDays) : 0;
    const deltaPct =
      data.yesterdayTokens > 0
        ? (((data.todayTokens - data.yesterdayTokens) / data.yesterdayTokens) * 100).toFixed(1)
        : "0.0";
    const numPct = Number(deltaPct);
    const deltaText = numPct > 0 ? `较昨日 +${deltaPct}%` : `较昨日 ${deltaPct}%`;
    return { avgTokens, deltaText, deltaUp: numPct > 0 };
  }, [data, dailySeries]);

  useEffect(() => {
    const canvas = canvasRef.current;
    const scrollEl = scrollRef.current;
    if (!canvas || !scrollEl || dailySeries.length === 0) {
      barRectsRef.current = [];
      setIsScrollable(false);
      return;
    }

    const CHART_H = 256;
    const PAD = { top: 16, right: 14, bottom: 28, left: 8 };
    const MIN_SLOT_W = 34;

    let rafId = 0;
    const startTime = performance.now();
    const duration = 560;
    let didAutoScroll = false;

    const renderFrame = (now: number) => {
      const viewportW = scrollEl.clientWidth;
      if (viewportW <= 0) return;

      const canvasW = Math.max(
        viewportW,
        PAD.left + dailySeries.length * MIN_SLOT_W + PAD.right
      );
      const scrollable = canvasW > viewportW + 2;
      setIsScrollable(scrollable);

      const rawT = Math.min(1, (now - startTime) / duration);
      const progress = Math.max(0, easeOutBack(rawT));
      const dpr = Math.min(
        window.devicePixelRatio || 1,
        Math.max(1, 16000 / Math.max(1, canvasW))
      );
      canvas.style.width = `${canvasW}px`;
      canvas.style.height = `${CHART_H}px`;
      canvas.width = Math.floor(canvasW * dpr);
      canvas.height = Math.floor(CHART_H * dpr);

      if (!didAutoScroll) {
        didAutoScroll = true;
        scrollEl.scrollLeft = Math.max(0, canvasW - viewportW);
      }

      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, canvasW, CHART_H);

      const styles = getComputedStyle(document.documentElement);
      const colMuted = styles.getPropertyValue("--muted-foreground").trim() || "#7f6652";
      const colBorder = styles.getPropertyValue("--border").trim() || "#d8c2a6";
      const col1 = styles.getPropertyValue("--chart-1").trim() || "#5b9bd5";
      const col2 = styles.getPropertyValue("--chart-2").trim() || "#3cc18a";
      const col3 = styles.getPropertyValue("--chart-3").trim() || "#f59e3d";

      const plotW = canvasW - PAD.left - PAD.right;
      const plotH = CHART_H - PAD.top - PAD.bottom;

      ctx.font = "11px sans-serif";
      ctx.textBaseline = "middle";

      for (let i = 0; i <= 4; i++) {
        const y = PAD.top + plotH - (plotH * i) / 4;
        ctx.save();
        ctx.setLineDash([4, 4]);
        ctx.strokeStyle = colBorder;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(canvasW - PAD.right, y);
        ctx.stroke();
        ctx.restore();
      }

      const slotW = plotW / dailySeries.length;
      const barW = Math.min(34, Math.max(16, slotW * 0.64));
      const rects: BarRect[] = [];
      const labelStep = slotW >= 44 ? 1 : 2;

      dailySeries.forEach((d, idx) => {
        const x = PAD.left + idx * slotW + (slotW - barW) / 2;
        const hCache = (d.cacheReadTokens / maxTotal) * plotH * progress;
        const hIn = (d.inputTokens / maxTotal) * plotH * progress;
        const hOut = (d.outputTokens / maxTotal) * plotH * progress;
        const yBase = PAD.top + plotH;
        const totalH = Math.max(0, hCache + hIn + hOut);
        const yTop = yBase - totalH;
        const r = Math.min(8, barW / 2, totalH / 2);

        ctx.save();
        ctx.beginPath();
        if (totalH > 1) {
          ctx.roundRect(x, yTop, barW, totalH, [r, r, 3, 3]);
          ctx.clip();

          // Bottom: Cache Read, Middle: Uncached Input, Top: Output
          ctx.fillStyle = col2;
          ctx.fillRect(x, yBase - hCache, barW, hCache + 1);

          ctx.fillStyle = col1;
          ctx.fillRect(x, yBase - hCache - hIn, barW, hIn + 1);

          ctx.fillStyle = col3;
          ctx.fillRect(x, yTop, barW, hOut + 1);

          ctx.fillStyle = "rgba(255,255,255,0.22)";
          ctx.fillRect(x + 2, yTop + 3, Math.min(4, barW * 0.28), Math.max(0, totalH - 6));
        }
        ctx.restore();

        if (totalH > 2 && barW >= 10) {
          ctx.strokeStyle = colBorder;
          ctx.lineWidth = 1.2;
          ctx.beginPath();
          ctx.roundRect(x, yTop, barW, totalH, [r, r, 3, 3]);
          ctx.stroke();
        }

        const isLast = idx === dailySeries.length - 1;
        if (isLast || (idx % labelStep === 0 && dailySeries.length - 1 - idx >= labelStep)) {
          ctx.fillStyle = colMuted;
          ctx.textAlign = "center";
          ctx.fillText(d.label, x + barW / 2, PAD.top + plotH + 15);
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
  }, [dailySeries, maxTotal, rangeDays, theme]);

  const handleCanvasMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    const outer = chartOuterRef.current;
    if (!canvas || !outer) return;
    const canvasRect = canvas.getBoundingClientRect();
    const outerRect = outer.getBoundingClientRect();
    const mx = e.clientX - canvasRect.left;
    const my = e.clientY - canvasRect.top;
    const hit = barRectsRef.current.find(
      (b) => mx >= b.x - 4 && mx <= b.x + b.w + 4 && my >= b.y - 12 && my <= b.y + b.h + 12
    );
    if (!hit) {
      setTooltip(null);
      return;
    }
    const ox = e.clientX - outerRect.left;
    const oy = e.clientY - outerRect.top;
    setTooltip({
      left: Math.min(Math.max(60, outerRect.width - 230), Math.max(60, ox + 12)),
      top: Math.max(8, oy - 96),
      data: hit.data,
    });
  };

  if (loading && !data) {
    return (
      <section className="anim-pop toy-card rounded-3xl p-8 text-center space-y-2">
        <div className="text-sm font-bold">⚡ 噜噜正在解压统计本地 ~/.dsh/sessions 日志...</div>
        <div className="text-xs text-[var(--muted-foreground)]">
          首次全量扫描会自动建立 mtime 增量缓存，之后切换范围几乎秒开
        </div>
      </section>
    );
  }

  if (data && !data.available) {
    return (
      <section className="anim-pop toy-card rounded-3xl p-8 text-center space-y-3">
        <img
          src={getLuluAsset("avatarScholar")}
          alt="噜噜"
          className="w-20 h-20 object-contain mx-auto lulu-sticker"
        />
        <div className="text-base font-bold">未检测到本地 DSH 会话目录</div>
        <p className="text-xs text-[var(--muted-foreground)] max-w-md mx-auto">
          未找到 <code className="font-mono">{data.dshDir || "~/.dsh"}\sessions</code>
          。当您在本机运行过 DeepSeek Harness (DSH) 后，点击右上角重新扫描即可展示 Token 统计。
        </p>
        <button
          type="button"
          onClick={(e) => loadStats(rangeDays, true, e)}
          className="bouncy-btn px-4 py-2 rounded-2xl bg-[var(--card)] text-xs font-bold cursor-pointer"
        >
          🔄 重新检测
        </button>
      </section>
    );
  }

  const maxModelTok = Math.max(1, ...(data?.byModel.map((m) => m.totalTokens) ?? [1]));
  const maxProjTok = Math.max(1, ...(data?.byProject.map((p) => p.totalTokens) ?? [1]));

  return (
    <section className="anim-pop space-y-5">
      {/* Header Banner */}
      <div className="toy-card rounded-3xl p-4 sm:p-5 tint-4 flex flex-col lg:flex-row items-start lg:items-center justify-between gap-4">
        <div className="flex items-center gap-4 min-w-0">
          <div className="w-16 h-16 rounded-2xl bg-[var(--card)] border-2 border-[var(--border)] p-1 shrink-0 flex items-center justify-center">
            <img
              src={getLuluAsset("avatarScholar")}
              alt="学霸噜噜"
              className="w-full h-full object-contain lulu-sticker"
            />
          </div>
          <div className="space-y-1 min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-sm font-bold">⚡ 本地 DSH Token 消耗分析</h2>
              <span className="px-2.5 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] text-xs font-semibold text-[var(--success)]">
                纯本地只读 · 不读取对话正文
              </span>
            </div>
            <p className="text-xs text-[var(--muted-foreground)] truncate">
              数据源：<code className="font-mono">{data?.dshDir}\sessions</code> · 已扫描{" "}
              <strong className="text-[var(--foreground)]">{data?.scannedFiles ?? 0}</strong> 个
              zstd 会话日志 · 耗时{" "}
              <strong className="text-[var(--foreground)]">{data?.parsedMs ?? 0} ms</strong>
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2.5 shrink-0">
          <div className="inline-flex items-center rounded-2xl bg-[var(--background)] border-2 border-[var(--border)] p-0.5 text-xs">
            {(
              [
                { id: 7, label: "近 7 天" },
                { id: 14, label: "近 14 天" },
                { id: 30, label: "近 30 天" },
                { id: 0, label: "全部" },
              ] as { id: DshRange; label: string }[]
            ).map((r) => (
              <button
                key={r.id}
                type="button"
                onClick={() => setRangeDays(r.id)}
                className={`px-3 py-1 rounded-xl font-semibold cursor-pointer transition-all ${
                  rangeDays === r.id
                    ? "bg-[var(--primary)] text-[var(--primary-foreground)]"
                    : "text-[var(--muted-foreground)] hover:text-[var(--foreground)]"
                }`}
              >
                {r.label}
              </button>
            ))}
          </div>

          <button
            type="button"
            disabled={rescanning}
            onClick={(e) => loadStats(rangeDays, true, e)}
            className="bouncy-btn px-3.5 py-1.5 rounded-2xl bg-[var(--card)] text-xs font-bold cursor-pointer disabled:opacity-60"
          >
            {rescanning ? "扫描中..." : "🔄 强制全量重扫"}
          </button>
        </div>
      </div>

      {/* 4 KPI Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-4">
        <div className="toy-card toy-card-interactive rounded-3xl p-4 tint-1 space-y-1.5">
          <div className="flex items-center justify-between text-xs font-bold">
            <span>🪙 区间总 Token</span>
            <span
              className={`px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] tabular-nums ${
                summary.deltaUp ? "text-[var(--warning)]" : "text-[var(--success)]"
              }`}
            >
              {summary.deltaText}
            </span>
          </div>
          <div className="text-2xl font-extrabold tabular-nums">
            {fmtTokens(data?.totalTokens ?? 0)}
          </div>
          <div className="text-xs text-[var(--muted-foreground)] tabular-nums">
            今日 <strong className="text-[var(--foreground)]">{fmtTokens(data?.todayTokens ?? 0)}</strong>{" "}
            · 活跃日均 <strong>{fmtTokens(summary.avgTokens)}</strong>
          </div>
        </div>

        <div className="toy-card toy-card-interactive rounded-3xl p-4 tint-3 space-y-1.5">
          <div className="flex items-center justify-between text-xs font-bold">
            <span>💰 折合官方金额</span>
            <span className="px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] text-[var(--success)] tabular-nums">
              错峰省 {fmtCny(data?.offpeakSavedCny ?? 0)}
            </span>
          </div>
          <div className="text-2xl font-extrabold tabular-nums text-[var(--primary)]">
            {fmtCny(data?.totalCostCny ?? 0)}
          </div>
          <div className="text-xs text-[var(--muted-foreground)] tabular-nums truncate">
            高峰 {fmtCny(data?.peakCostCny ?? 0)} · 低谷 {fmtCny(data?.offpeakCostCny ?? 0)}
          </div>
        </div>

        <div className="toy-card toy-card-interactive rounded-3xl p-4 tint-2 space-y-1.5">
          <div className="flex items-center justify-between text-xs font-bold">
            <span>⚡ KV 缓存命中率</span>
            <span className="px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] text-[var(--success)]">
              Cache Read
            </span>
          </div>
          <div className="text-2xl font-extrabold tabular-nums">
            {(data?.cacheHitPct ?? 0).toFixed(1)}%
          </div>
          <div className="text-xs text-[var(--muted-foreground)] tabular-nums truncate">
            命中 {fmtTokens(data?.totalCacheReadTokens ?? 0)} / 未命中{" "}
            {fmtTokens(data?.totalInputTokens ?? 0)}
          </div>
        </div>

        <div className="toy-card toy-card-interactive rounded-3xl p-4 tint-3 space-y-1.5">
          <div className="flex items-center justify-between text-xs font-bold">
            <span>✍️ 未命中输入 vs 输出</span>
            <span className="px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)]">
              Tokens
            </span>
          </div>
          <div className="text-2xl font-extrabold tabular-nums">
            {fmtTokens(data?.totalInputTokens ?? 0)}
            <span className="text-sm font-bold text-[var(--muted-foreground)]">
              {" "}
              / {fmtTokens(data?.totalOutputTokens ?? 0)}
            </span>
          </div>
          <div className="text-xs text-[var(--muted-foreground)] tabular-nums">
            未命中输入 {fmtTokens(data?.totalInputTokens ?? 0)} · 模型输出{" "}
            {fmtTokens(data?.totalOutputTokens ?? 0)}
          </div>
        </div>
      </div>

      {/* Daily Token Stacked Bar Chart */}
      <div className="toy-card rounded-3xl p-4 sm:p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="text-sm font-bold">📊 每日 DSH Token 消耗趋势</h3>
              {isScrollable && (
                <span className="px-2 py-0.5 rounded-full bg-[var(--background)] border border-[var(--border)] text-[11px] font-semibold text-[var(--muted-foreground)]">
                  ← 横向滑动查看更早日期 →
                </span>
              )}
            </div>
            <p className="text-xs text-[var(--muted-foreground)] mt-0.5">
              按 DeepSeek 官方峰谷价逐条折算：工作日 9-12 / 14-18 为高峰价，其余及周末/节假日半价；第三方/套餐渠道实际走积分
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-4 text-xs">
            <div className="flex items-center gap-1.5">
              <span className="w-3 h-3 rounded-full bg-[var(--chart-2)] border border-[var(--border)]" />
              <span>Cache 命中读取</span>
            </div>
            <div className="flex items-center gap-1.5">
              <span className="w-3 h-3 rounded-full bg-[var(--chart-1)] border border-[var(--border)]" />
              <span>常规未命中输入</span>
            </div>
            <div className="flex items-center gap-1.5">
              <span className="w-3 h-3 rounded-full bg-[var(--chart-3)] border border-[var(--border)]" />
              <span>模型输出</span>
            </div>
          </div>
        </div>

        <div ref={chartOuterRef} className="relative w-full min-w-0 flex">
          {dailySeries.length === 0 ? (
            <div className="w-full h-64 flex items-center justify-center text-xs text-[var(--muted-foreground)]">
              当前时间范围内暂无 Token 消耗记录
            </div>
          ) : (
            <>
              {/* Pinned Left Y-Axis matching padTop=16, padBottom=28 inside 256px height */}
              <div className="w-14 h-[256px] shrink-0 relative pointer-events-none select-none">
                {[0, 1, 2, 3, 4].map((i) => {
                  const val = (maxTotal / 4) * i;
                  const y = 16 + 212 - (212 * i) / 4;
                  return (
                    <span
                      key={i}
                      style={{ top: y }}
                      className="absolute right-2 -translate-y-1/2 text-[11px] leading-none tabular-nums text-[var(--muted-foreground)]"
                    >
                      {fmtTokens(val)}
                    </span>
                  );
                })}
              </div>

              {/* Scrollable Canvas Viewport */}
              <div
                ref={scrollRef}
                onScroll={() => setTooltip(null)}
                className="flex-1 min-w-0 overflow-x-auto lulu-scrollbar pb-1"
              >
                <canvas
                  ref={canvasRef}
                  onMouseMove={handleCanvasMouseMove}
                  onMouseLeave={() => setTooltip(null)}
                  className="block"
                />
              </div>
            </>
          )}

          {tooltip && (
            <div
              style={{ left: tooltip.left, top: tooltip.top }}
              className="pointer-events-none absolute z-20 toy-card rounded-2xl px-3 py-2 text-xs space-y-1 min-w-[215px]"
            >
              <div className="font-bold">
                ⚡ {tooltip.data.date} · {fmtTokens(tooltip.data.totalTokens)} Tokens
              </div>
              <div className="tabular-nums text-[var(--chart-2)] font-bold flex justify-between gap-4">
                <span>Cache 命中 ({tooltip.data.cacheHitPct.toFixed(1)}%):</span>
                <span>{fmtTokens(tooltip.data.cacheReadTokens)}</span>
              </div>
              <div className="tabular-nums text-[var(--muted-foreground)] flex justify-between gap-4">
                <span>未命中输入:</span>
                <span>{fmtTokens(tooltip.data.inputTokens)}</span>
              </div>
              <div className="tabular-nums text-[var(--muted-foreground)] flex justify-between gap-4">
                <span>模型输出:</span>
                <span>{fmtTokens(tooltip.data.outputTokens)}</span>
              </div>
              <div className="tabular-nums pt-0.5 border-t border-[var(--card-border)] flex justify-between gap-4">
                <span className="text-[var(--muted-foreground)]">折合官方价:</span>
                <span className="font-bold text-[var(--primary)]">
                  {fmtCny(tooltip.data.costCny)}
                </span>
              </div>
              <div className="tabular-nums text-[11px] text-[var(--muted-foreground)] flex justify-between gap-4">
                <span>
                  高峰 {fmtCny(tooltip.data.peakCostCny)} · 低谷{" "}
                  {fmtCny(tooltip.data.offpeakCostCny)}
                </span>
                <span>{tooltip.data.requests}次</span>
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Model & Project Breakdown */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <div className="toy-card rounded-3xl p-4 sm:p-5 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-bold">🍡 按模型消耗排行</h3>
            <span className="text-xs text-[var(--muted-foreground)]">
              共 {data?.byModel.length ?? 0} 个模型
            </span>
          </div>
          {!data || data.byModel.length === 0 ? (
            <div className="text-xs text-[var(--muted-foreground)] py-6 text-center">
              当前时间范围内暂无模型记录
            </div>
          ) : (
            <div className="space-y-2.5">
              {data.byModel.map((m) => {
                const pct = Math.max(4, (m.totalTokens / maxModelTok) * 100);
                return (
                  <div
                    key={`${m.provider}-${m.model}`}
                    className="p-3 rounded-2xl bg-[var(--background)] border border-[var(--border)] space-y-1.5"
                  >
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <div className="flex items-center gap-2 min-w-0">
                        <span className="font-bold truncate">{m.model}</span>
                        <span className="px-1.5 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] text-[11px] text-[var(--muted-foreground)] shrink-0">
                          {m.provider}
                        </span>
                      </div>
                      <span className="font-extrabold tabular-nums shrink-0">
                        {m.priced ? (
                          <span className="text-[var(--primary)] mr-1.5">{fmtCny(m.costCny)}</span>
                        ) : (
                          <span className="text-[var(--muted-foreground)] font-normal mr-1.5">
                            未计价
                          </span>
                        )}
                        {fmtTokens(m.totalTokens)}
                      </span>
                    </div>
                    <div className="h-2 rounded-full bg-[var(--card)] border border-[var(--border)] overflow-hidden">
                      <div
                        className="h-full rounded-full bg-[var(--primary)]"
                        style={{ width: `${pct.toFixed(1)}%` }}
                      />
                    </div>
                    <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--muted-foreground)] tabular-nums">
                      <span>
                        {m.requests} 次响应 · 命中率{" "}
                        <strong className="text-[var(--success)]">
                          {m.cacheHitPct.toFixed(1)}%
                        </strong>
                      </span>
                      <span>
                        输入 {fmtTokens(m.inputTokens)} · 缓存 {fmtTokens(m.cacheReadTokens)} · 输出{" "}
                        {fmtTokens(m.outputTokens)}
                      </span>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="toy-card rounded-3xl p-4 sm:p-5 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-bold">📁 按工作区项目排行</h3>
            <span className="text-xs text-[var(--muted-foreground)]">
              共 {data?.byProject.length ?? 0} 个项目
            </span>
          </div>
          {!data || data.byProject.length === 0 ? (
            <div className="text-xs text-[var(--muted-foreground)] py-6 text-center">
              当前时间范围内暂无项目记录
            </div>
          ) : (
            <div className="space-y-2.5 max-h-[380px] overflow-y-auto pr-1">
              {data.byProject.map((p) => {
                const pct = Math.max(4, (p.totalTokens / maxProjTok) * 100);
                return (
                  <div
                    key={p.cwd || p.name}
                    className="p-3 rounded-2xl bg-[var(--background)] border border-[var(--border)] space-y-1.5"
                  >
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <div className="min-w-0">
                        <div className="font-bold truncate">{p.name}</div>
                        {p.cwd && (
                          <div className="text-[11px] font-mono text-[var(--muted-foreground)] truncate">
                            {p.cwd}
                          </div>
                        )}
                      </div>
                      <span className="font-extrabold tabular-nums shrink-0">
                        {p.costCny > 0 && (
                          <span className="text-[var(--primary)] mr-1.5">{fmtCny(p.costCny)}</span>
                        )}
                        {fmtTokens(p.totalTokens)}
                      </span>
                    </div>
                    <div className="h-2 rounded-full bg-[var(--card)] border border-[var(--border)] overflow-hidden">
                      <div
                        className="h-full rounded-full bg-[var(--chart-2)]"
                        style={{ width: `${pct.toFixed(1)}%` }}
                      />
                    </div>
                    <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--muted-foreground)] tabular-nums">
                      <span>
                        {p.sessions} 会话 · {p.requests} 响应 · 缓存{" "}
                        <strong className="text-[var(--success)]">
                          {p.cacheHitPct.toFixed(1)}%
                        </strong>
                      </span>
                      <span>最近 {p.lastActive}</span>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>

      {/* Recent Sessions */}
      <div className="toy-card rounded-3xl p-4 sm:p-5 space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-bold">🧾 最近活跃会话 Token 明细</h3>
          <span className="text-xs text-[var(--muted-foreground)]">
            展示最近 {data?.recentSessions.length ?? 0} 个会话
          </span>
        </div>
        {!data || data.recentSessions.length === 0 ? (
          <div className="text-xs text-[var(--muted-foreground)] py-6 text-center">
            当前时间范围内暂无会话记录
          </div>
        ) : (
          <div className="space-y-2">
            {data.recentSessions.map((s) => (
              <div
                key={s.id}
                className="p-3 rounded-2xl bg-[var(--background)] border border-[var(--border)] flex flex-col sm:flex-row sm:items-center justify-between gap-2"
              >
                <div className="min-w-0 space-y-0.5">
                  <div className="flex flex-wrap items-center gap-2 text-xs">
                    <span className="font-bold truncate max-w-[360px]">{s.title}</span>
                    <span className="px-2 py-0.5 rounded-full bg-[var(--card)] border border-[var(--border)] text-[11px] text-[var(--muted-foreground)]">
                      {s.project}
                    </span>
                    <span className="px-2 py-0.5 rounded-full tint-1 border border-[var(--border)] text-[11px] font-mono">
                      {s.model}
                    </span>
                  </div>
                  <div className="text-[11px] text-[var(--muted-foreground)] tabular-nums">
                    {s.lastActive} · {s.requests} 次响应 · 缓存命中率 {s.cacheHitPct.toFixed(1)}%
                  </div>
                </div>
                <div className="text-right shrink-0 tabular-nums">
                  <div className="text-sm font-extrabold text-[var(--primary)]">
                    {s.costCny > 0 && <span className="mr-1.5">{fmtCny(s.costCny)}</span>}
                    <span className="text-[var(--foreground)]">{fmtTokens(s.totalTokens)}</span>
                  </div>
                  <div className="text-[11px] text-[var(--muted-foreground)]">
                    入 {fmtTokens(s.inputTokens)} · 缓 {fmtTokens(s.cacheReadTokens)} · 出{" "}
                    {fmtTokens(s.outputTokens)}
                  </div>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </section>
  );
};
