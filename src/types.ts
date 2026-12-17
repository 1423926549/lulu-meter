export type SiteId = "workbuddy" | "workbuddy-ai";
export type SiteFilter = "all" | SiteId;
export type TabId = "overview" | "accounts" | "checkin" | "models" | "dsh";
export type CreditRange = "7d" | "14d" | "30d";
export type DshRange = 7 | 14 | 30 | 0;
export type MoodPreview = "auto" | "chill" | "gift" | "ice";

export interface PackageItem {
  code: string;
  label: string;
  kind: string;
  used: number;
  left: number;
  total: number;
  endAt: string;
  endMs: number;
  isDailySlice: boolean;
}

export interface DailyCreditPoint {
  date: string;
  label: string;
  base: number;
  extra: number;
  slice: number;
  excludedGrant: number;
  requestCount?: number;
  modelCredits?: Record<string, number>;
}

export interface AccountView {
  id: string;
  site: SiteId;
  siteLabel: string;
  name: string;
  enterprise: string;
  avatarKey: string;
  authType: string;
  health: "ok" | "renew_soon" | "expired" | "restricted" | "key_only";
  healthText: string;
  isEnterprise: boolean;
  accessDaysLeft: number;
  refreshDaysLeft: number;
  baseUsed: number;
  baseTotal: number;
  extraUsed: number;
  extraTotal: number;
  outlasts: number;
  runsOutAt: string;
  runsOutDays: number;
  runsOutAmount: number;
  cycleResetAt: string;
  cycleProgressPct: number;
  todayCreditsUsed: number;
  yesterdayCreditsUsed: number;
  dailySliceUsed: number;
  dailySliceTotal: number;
  checkinStatus: string;
  checkinReward: string;
  packages: PackageItem[];
  dailyHistory: DailyCreditPoint[];
  usageSource: "api" | "snapshot" | string;
  lastSyncedMs: number;
}

export interface CheckinLogEntry {
  id: string;
  time: string;
  account: string;
  status: string;
  detail: string;
}

export interface ModelItem {
  id: string;
  name: string;
  site: SiteId;
  protocol: string;
  rate: string;
  rateWas: string | null;
  free: boolean;
  nightFree: boolean;
  context: string;
  efforts: number;
}

export interface AppSettings {
  autoCheckin: boolean;
  checkinTime: string;
  minimizeToTray: boolean;
  refreshIntervalMins: number;
  theme: "light" | "dark";
}

export interface DashboardPayload {
  accounts: AccountView[];
  checkinLogs: CheckinLogEntry[];
  settings: AppSettings;
  lastSyncedAt: string;
}

export interface OAuthSessionStart {
  site: SiteId;
  stateToken: string;
  authUrl: string;
}

export interface OAuthPollResult {
  status: "pending" | "completed" | "failed";
  accountName?: string | null;
  error?: string | null;
}

export interface DesktopProbeResult {
  site: SiteId;
  path: string;
  exists: boolean;
  encrypted: boolean;
  canImport: boolean;
  message: string;
}

export interface DshDailyTokenPoint {
  date: string;
  label: string;
  inputTokens: number;
  cacheReadTokens: number;
  cacheWriteTokens: number;
  outputTokens: number;
  totalTokens: number;
  requests: number;
  sessions: number;
  cacheHitPct: number;
  peakTokens: number;
  offpeakTokens: number;
  costCny: number;
  peakCostCny: number;
  offpeakCostCny: number;
}

export interface DshModelTokenStat {
  model: string;
  provider: string;
  inputTokens: number;
  cacheReadTokens: number;
  outputTokens: number;
  totalTokens: number;
  requests: number;
  cacheHitPct: number;
  costCny: number;
  peakCostCny: number;
  offpeakCostCny: number;
  priced: boolean;
}

export interface DshProjectTokenStat {
  name: string;
  cwd: string;
  inputTokens: number;
  cacheReadTokens: number;
  outputTokens: number;
  totalTokens: number;
  requests: number;
  sessions: number;
  cacheHitPct: number;
  costCny: number;
  lastActive: string;
}

export interface DshRecentSession {
  id: string;
  title: string;
  project: string;
  cwd: string;
  model: string;
  totalTokens: number;
  inputTokens: number;
  cacheReadTokens: number;
  outputTokens: number;
  requests: number;
  cacheHitPct: number;
  costCny: number;
  lastActive: string;
  lastActiveMs: number;
}

export interface DshTokenSummary {
  available: boolean;
  dshDir: string;
  scannedFiles: number;
  parsedMs: number;
  rangeDays: number;
  todayTokens: number;
  yesterdayTokens: number;
  todayCostCny: number;
  yesterdayCostCny: number;
  totalTokens: number;
  totalInputTokens: number;
  totalCacheReadTokens: number;
  totalOutputTokens: number;
  totalRequests: number;
  totalSessions: number;
  cacheHitPct: number;
  totalCostCny: number;
  peakCostCny: number;
  offpeakCostCny: number;
  offpeakSavedCny: number;
  peakTokens: number;
  offpeakTokens: number;
  daily: DshDailyTokenPoint[];
  byModel: DshModelTokenStat[];
  byProject: DshProjectTokenStat[];
  recentSessions: DshRecentSession[];
}
