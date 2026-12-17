use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum SiteId {
    #[serde(rename = "workbuddy")]
    Workbuddy,
    #[serde(rename = "workbuddy-ai")]
    WorkbuddyAi,
}

impl SiteId {
    pub fn as_str(&self) -> &'static str {
        match self {
            SiteId::Workbuddy => "workbuddy",
            SiteId::WorkbuddyAi => "workbuddy-ai",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            SiteId::Workbuddy => "WorkBuddy",
            SiteId::WorkbuddyAi => "WorkBuddy AI",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            SiteId::Workbuddy => "国内 CN",
            SiteId::WorkbuddyAi => "国际 AI",
        }
    }

    pub fn endpoint(&self) -> &'static str {
        match self {
            SiteId::Workbuddy => "https://copilot.tencent.com",
            SiteId::WorkbuddyAi => "https://www.workbuddy.ai",
        }
    }

    pub fn platform(&self) -> &'static str {
        match self {
            SiteId::Workbuddy => "workbuddy",
            SiteId::WorkbuddyAi => "workbuddy-ai",
        }
    }

    pub fn app_name(&self) -> &'static str {
        match self {
            SiteId::Workbuddy => "WorkBuddy",
            SiteId::WorkbuddyAi => "workbuddy-ai",
        }
    }

    pub fn auth_file_id(&self) -> &'static str {
        match self {
            SiteId::Workbuddy => "workbuddy-desktop",
            SiteId::WorkbuddyAi => "workbuddy-desktop-ai",
        }
    }

    pub fn is_ai(&self) -> bool {
        matches!(self, SiteId::WorkbuddyAi)
    }
}

pub const APP_VERSION: &str = "5.9.3";
pub const CLI_VERSION: &str = "2.165.0";

pub const PAID_CODES: &[&str] = &[
    "TCACA_code_002_AkiJS3ZHF5",
    "TCACA_code_005_maRGyrHhw1",
    "TCACA_code_003_FAnt7lcmRT",
    "TCACA_code_023_4xbGhMrE6q",
    "TCACA_code_026_BaESVICNoi",
    "TCACA_code_027_0FCGVA6vSa",
    "TCACA_code_043_6oIkxT7Z0S",
    "TCACA_code_009_0XmEQc2xOf",
    "TCACA_code_038_OhvqZtiPKr",
    "TCACA_code_036_lupO5WgNdG",
];

pub const DAILY_CODE: &str = "TCACA_code_001_PqouKr6QWV";

pub const FREE_CODES: &[&str] = &[
    "TCACA_code_001_PqouKr6QWV",
    "TCACA_code_008_cfWoLwvjU4",
    "TCACA_code_035_ArVxJcGDsm",
    "TCACA_code_006_DbXS0lrypC",
    "TCACA_code_039_KRcQj7wUat",
    "TCACA_code_040_mi9rCYg46x",
    "TCACA_code_007_nzdH5h4Nl0",
    "TCACA_code_028_NtpWi0jzXs",
    "TCACA_code_037_WxOD3MpI2o",
    "TCACA_code_029_6wCGEWquYy",
    "TCACA_code_030_BjSt89qTvr",
];

pub const PLAN_CODES: &[&str] = &[
    "TCACA_code_002_AkiJS3ZHF5",
    "TCACA_code_005_maRGyrHhw1",
    "TCACA_code_003_FAnt7lcmRT",
    "TCACA_code_023_4xbGhMrE6q",
    "TCACA_code_026_BaESVICNoi",
    "TCACA_code_027_0FCGVA6vSa",
    "TCACA_code_043_6oIkxT7Z0S",
    "TCACA_code_035_ArVxJcGDsm",
    "TCACA_code_039_KRcQj7wUat",
    "TCACA_code_040_mi9rCYg46x",
];

pub const FREE_MON_CODE: &str = "TCACA_code_008_cfWoLwvjU4";

pub const EXTRA_CODES: &[&str] = &[
    "TCACA_code_028_NtpWi0jzXs",
    "TCACA_code_037_WxOD3MpI2o",
    "TCACA_code_009_0XmEQc2xOf",
    "TCACA_code_038_OhvqZtiPKr",
    "TCACA_code_036_lupO5WgNdG",
    "TCACA_code_007_nzdH5h4Nl0",
    "TCACA_code_029_6wCGEWquYy",
    "TCACA_code_030_BjSt89qTvr",
];

pub const EXTRA_AI_CODES: &[&str] = &[
    "TCACA_code_008_cfWoLwvjU4",
    "TCACA_code_006_DbXS0lrypC",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AuthSource {
    Oauth,
    Apikey,
    Desktop,
    Import,
}

impl AuthSource {
    pub fn label(&self) -> &'static str {
        match self {
            AuthSource::Oauth => "浏览器 OAuth",
            AuthSource::Apikey => "API Key",
            AuthSource::Desktop => "桌面端同步",
            AuthSource::Import => "文件导入",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AccountHealth {
    Ok,
    RenewSoon,
    Expired,
    Restricted,
    KeyOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageItem {
    pub code: String,
    pub label: String,
    pub kind: String,
    pub used: f64,
    pub left: f64,
    pub total: f64,
    pub end_at: String,
    pub end_ms: i64,
    pub is_daily_slice: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DailyCreditPoint {
    pub date: String,  // YYYY-MM-DD (UTC+8)
    pub label: String, // MM-DD or 今日
    pub base: f64,
    pub extra: f64,
    pub slice: f64,
    pub excluded_grant: f64,
    #[serde(default)]
    pub request_count: u32,
    #[serde(default)]
    pub model_credits: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UsageSnapshot {
    pub date: String, // YYYY-MM-DD (UTC+8)
    pub base_used: f64,
    pub extra_used: f64,
    pub slice_used: f64,
    pub package_used: HashMap<String, f64>,
    pub captured_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSecret {
    pub id: String,
    pub site: SiteId,
    pub name: String,
    pub enterprise: String,
    pub avatar_key: String,
    pub source: AuthSource,
    pub uid: String,
    pub access: String,
    pub refresh: String,
    pub expires_ms: i64,
    pub refresh_expires_ms: i64,
    pub domain: String,
    pub token_type: String,
    pub enterprise_id: String,
    pub is_enterprise: bool,
    pub health: AccountHealth,
    pub health_text: String,
    pub base_used: f64,
    pub base_total: f64,
    pub extra_used: f64,
    pub extra_total: f64,
    pub outlasts: f64,
    pub runs_out_at: String,
    pub runs_out_ms: i64,
    pub runs_out_amount: f64,
    pub cycle_reset_at: String,
    pub cycle_start_ms: i64,
    pub cycle_end_ms: i64,
    pub daily_slice_used: f64,
    pub daily_slice_total: f64,
    pub checkin_status: String, // done | ready | ineligible | inactive | unsupported | failed
    pub checkin_reward: String,
    pub last_checkin_date: String,
    pub packages: Vec<PackageItem>,
    pub last_snapshot: Option<UsageSnapshot>,
    pub daily_history: Vec<DailyCreditPoint>,
    #[serde(default)]
    pub usage_source: String,
    pub last_synced_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub site: SiteId,
    pub site_label: String,
    pub name: String,
    pub enterprise: String,
    pub avatar_key: String,
    pub auth_type: String,
    pub health: AccountHealth,
    pub health_text: String,
    pub is_enterprise: bool,
    pub access_days_left: i64,
    pub refresh_days_left: i64,
    pub base_used: f64,
    pub base_total: f64,
    pub extra_used: f64,
    pub extra_total: f64,
    pub outlasts: f64,
    pub runs_out_at: String,
    pub runs_out_days: i64,
    pub runs_out_amount: f64,
    pub cycle_reset_at: String,
    pub cycle_progress_pct: f64,
    pub today_credits_used: f64,
    pub yesterday_credits_used: f64,
    pub daily_slice_used: f64,
    pub daily_slice_total: f64,
    pub checkin_status: String,
    pub checkin_reward: String,
    pub packages: Vec<PackageItem>,
    pub daily_history: Vec<DailyCreditPoint>,
    pub usage_source: String,
    pub last_synced_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckinLogEntry {
    pub id: String,
    pub time: String,
    pub account: String,
    pub status: String, // success | warn | error
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelItem {
    pub id: String,
    pub name: String,
    pub site: SiteId,
    pub protocol: String,
    pub rate: String,
    pub rate_was: Option<String>,
    pub free: bool,
    pub night_free: bool,
    pub context: String,
    pub efforts: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub auto_checkin: bool,
    pub checkin_time: String, // HH:MM UTC+8
    pub minimize_to_tray: bool,
    pub refresh_interval_mins: u64,
    pub theme: String, // light | dark
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_checkin: true,
            checkin_time: "08:30".to_string(),
            minimize_to_tray: true,
            refresh_interval_mins: 10,
            theme: "light".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedStore {
    pub accounts: Vec<AccountSecret>,
    pub checkin_logs: Vec<CheckinLogEntry>,
    pub settings: AppSettings,
    pub last_auto_checkin_date: String,
}

impl Default for PersistedStore {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            checkin_logs: Vec::new(),
            settings: AppSettings::default(),
            last_auto_checkin_date: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardPayload {
    pub accounts: Vec<AccountView>,
    pub checkin_logs: Vec<CheckinLogEntry>,
    pub settings: AppSettings,
    pub last_synced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthSessionStart {
    pub site: SiteId,
    pub state_token: String,
    pub auth_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthPollResult {
    pub status: String, // pending | completed | failed
    pub account_name: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopProbeResult {
    pub site: SiteId,
    pub path: String,
    pub exists: bool,
    pub encrypted: bool,
    pub can_import: bool,
    pub message: String,
}
