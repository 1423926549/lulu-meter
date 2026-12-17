# 噜噜能量屋 · LuluMeter

水豚噜噜主题的 **WorkBuddy** 多账号积分监控与本地 **DSH Token** 消耗分析桌面应用（基于 Tauri v2 + React + TypeScript + Rust）。

## 主要功能

- **WorkBuddy 多账号监控（国内 CN / 国际 AI）**：支持浏览器 OAuth 登录、桌面端凭证导入与 Token 自动续期，实时展示套餐包与额外奖励包余量、临期积分优先消耗榜（`runsOutAt` / `outlasts`）及每日免费切片消耗。
- **官方请求流水与每日积分趋势**：直连官方 `/billing/meter/get-user-request-usage` 流水接口按天统计近 30 天真实积分消耗及各模型占比（无流水接口时自动降级本地快照差分）。
- **每日签到与后台调度**：支持一键检测并领取 WorkBuddy 国内版每日签到积分、定时自动签到与托盘驻留。
- **本地 DSH Token 与峰谷计费分析**：纯本地只读流式解析 `~/.dsh/sessions/**/*.jsonl.zstd` 会话日志（带增量缓存，不读取对话正文），展示每日 Input / Cache 命中 / Output 趋势（支持横向滚动查看全量历史）、KV 缓存命中率、按模型/项目排行及 DeepSeek 官方峰谷计费折算金额。

## 本地开发与打包

```powershell
# 启动桌面端开发环境
npm.cmd run tauri dev

# 构建 Release 安装包（NSIS .exe / MSI .msi）
npm.cmd run tauri build
```
