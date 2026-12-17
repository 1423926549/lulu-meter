use crate::models::{
    AccountHealth, AccountSecret, AuthSource, DailyCreditPoint, DesktopProbeResult, ModelItem,
    OAuthPollResult, OAuthSessionStart, PackageItem, SiteId, UsageSnapshot, APP_VERSION,
    CLI_VERSION, DAILY_CODE, EXTRA_AI_CODES, EXTRA_CODES, FREE_CODES, FREE_MON_CODE, PAID_CODES,
    PLAN_CODES,
};
use crate::storage::{
    beijing_now, beijing_offset, beijing_today_str, format_beijing_ms, record_excluded_grant,
    record_usage_snapshot, round2,
};
use chrono::{Duration as ChronoDuration, NaiveDate, Utc};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use uuid::Uuid;

const EARLY_MS: i64 = 60_000;
const AHEAD_MS: i64 = 10 * 86_400_000;
const LONG_MS: i64 = 2 * AHEAD_MS;
const AGED_MS: i64 = 86_400_000;

pub fn build_http_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .unwrap_or_else(|_| Client::new())
}

fn default_domain(site: SiteId) -> &'static str {
    match site {
        SiteId::Workbuddy => "copilot.tencent.com",
        SiteId::WorkbuddyAi => "www.workbuddy.ai",
    }
}

fn domain_of(site: SiteId, domain: &str) -> String {
    let trimmed = domain.trim();
    if trimmed.is_empty() {
        default_domain(site).to_string()
    } else {
        trimmed.to_string()
    }
}

fn is_cloud_hosted(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    if h == "tencent.sso.copilot.tencent.com" || h == "tencent.sso.codebuddy.cn" {
        return false;
    }
    h.ends_with(".sso.copilot.tencent.com")
        || h.ends_with(".copilot.qq.com")
        || h.ends_with(".sso.codebuddy.cn")
}

pub fn endpoint_of(site: SiteId, domain: &str, source: &AuthSource) -> String {
    if *source == AuthSource::Apikey {
        return site.endpoint().to_string();
    }
    let d = domain.trim().to_ascii_lowercase();
    if !d.is_empty() && is_cloud_hosted(&d) {
        format!("https://{d}")
    } else {
        site.endpoint().to_string()
    }
}

fn cli_agent(site: SiteId) -> String {
    format!(
        "WorkBuddy/{APP_VERSION} {}/{APP_VERSION} CLI/{CLI_VERSION}",
        site.app_name()
    )
}

fn add_header(headers: &mut HeaderMap, name: &'static str, val: &str) {
    if let (Ok(k), Ok(v)) = (
        reqwest::header::HeaderName::from_bytes(name.as_bytes()),
        HeaderValue::from_str(val),
    ) {
        headers.insert(k, v);
    }
}

fn sign_headers(account: &AccountSecret) -> HeaderMap {
    let mut headers = HeaderMap::new();
    add_header(&mut headers, "Content-Type", "application/json");
    add_header(&mut headers, "Accept", "application/json");
    add_header(&mut headers, "User-Agent", &cli_agent(account.site));
    if !account.access.is_empty() {
        if let Ok(v) = HeaderValue::from_str(&format!("Bearer {}", account.access)) {
            headers.insert(AUTHORIZATION, v);
        }
    }
    add_header(&mut headers, "X-User-Id", &account.uid);
    if account.source == AuthSource::Apikey {
        add_header(&mut headers, "X-API-Key", &account.access);
    } else {
        add_header(
            &mut headers,
            "X-Domain",
            &domain_of(account.site, &account.domain),
        );
    }
    add_header(&mut headers, "X-Product", "SaaS");
    add_header(&mut headers, "X-IDE-Type", "WorkBuddy");
    add_header(&mut headers, "X-Requested-With", "XMLHttpRequest");
    add_header(&mut headers, "X-Agent-Intent", "craft");
    add_header(&mut headers, "X-Agent-Purpose", "conversation");
    add_header(&mut headers, "X-IDE-Name", "WorkBuddy");
    add_header(&mut headers, "X-IDE-Version", APP_VERSION);
    if !account.enterprise_id.trim().is_empty() {
        add_header(&mut headers, "X-Enterprise-Id", account.enterprise_id.trim());
        add_header(&mut headers, "X-Tenant-Id", account.enterprise_id.trim());
    }
    headers
}

fn parse_env(status: u16, text: &str) -> Result<Value, (u16, i64, String)> {
    let env: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let code = env
        .get("code")
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
        })
        .unwrap_or(0);
    let msg = env
        .get("msg")
        .or_else(|| env.get("message"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if status >= 400 {
        let why = if !msg.is_empty() {
            msg
        } else {
            text.chars().take(160).collect()
        };
        return Err((status, code, why));
    }
    if code != 0 {
        let why = if !msg.is_empty() {
            msg
        } else {
            format!("error {code}")
        };
        return Err((status, code, why));
    }
    Ok(env.get("data").cloned().unwrap_or(Value::Null))
}

async fn api_call(
    client: &Client,
    base_url: &str,
    method: reqwest::Method,
    path: &str,
    headers: HeaderMap,
    body: Option<Value>,
) -> Result<Value, (u16, i64, String)> {
    let url = format!("{base_url}{path}");
    let mut req = client.request(method, &url).headers(headers);
    if let Some(b) = body {
        req = req.json(&b);
    }
    let res = req
        .send()
        .await
        .map_err(|e| (0u16, 0i64, format!("network error: {e}")))?;
    let status = res.status().as_u16();
    let text = res
        .text()
        .await
        .map_err(|e| (status, 0i64, format!("read response error: {e}")))?;
    parse_env(status, &text)
}

fn num_at(v: &Value, keys: &[&str]) -> f64 {
    for k in keys {
        if let Some(val) = v.get(*k) {
            if let Some(n) = val.as_f64() {
                if n.is_finite() {
                    return n;
                }
            }
            if let Some(s) = val.as_str() {
                if let Ok(n) = s.trim().parse::<f64>() {
                    if n.is_finite() {
                        return n;
                    }
                }
            }
        }
    }
    0.0
}

fn has_non_empty(v: &Value, key: &str) -> bool {
    match v.get(key) {
        Some(Value::Null) | None => false,
        Some(Value::String(s)) => !s.trim().is_empty(),
        Some(_) => true,
    }
}

fn parse_time_ms(v: &Value, at_keys: &[&str], in_keys: &[&str], now_ms: i64) -> i64 {
    for k in at_keys {
        if let Some(val) = v.get(*k) {
            if let Some(n) = val.as_i64() {
                if n > 0 {
                    return if n < 10_000_000_000 { n * 1000 } else { n };
                }
            }
            if let Some(s) = val.as_str() {
                let s = s.trim();
                if let Ok(n) = s.parse::<i64>() {
                    if n > 0 {
                        return if n < 10_000_000_000 { n * 1000 } else { n };
                    }
                }
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
                    return dt.timestamp_millis();
                }
                if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
                    if let Some(dt) = naive
                        .and_local_timezone(crate::storage::beijing_offset())
                        .single()
                    {
                        return dt.timestamp_millis();
                    }
                }
            }
        }
    }
    for k in in_keys {
        let sec = num_at(v, &[*k]);
        if sec > 0.0 {
            return now_ms + (sec * 1000.0) as i64;
        }
    }
    0
}

pub fn should_refresh_proactively(a: &AccountSecret, now_ms: i64) -> bool {
    if a.source == AuthSource::Apikey || a.source == AuthSource::Desktop || a.refresh.is_empty() {
        return false;
    }
    if a.expires_ms <= 0 {
        return false;
    }
    let remaining = a.expires_ms - now_ms;
    if remaining <= EARLY_MS {
        return true;
    }
    // Long-lived 28-day tokens: renew when <= 10 days remain or > 1 day old
    let approx_life = a.expires_ms - a.last_synced_ms + AGED_MS;
    if remaining > LONG_MS || approx_life >= LONG_MS {
        if remaining <= AHEAD_MS {
            return true;
        }
    }
    false
}

pub async fn refresh_account_token(
    client: &Client,
    account: &mut AccountSecret,
) -> Result<bool, String> {
    if account.refresh.trim().is_empty() || account.source == AuthSource::Apikey {
        return Ok(false);
    }
    let base = endpoint_of(account.site, &account.domain, &account.source);
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    add_header(
        &mut headers,
        "User-Agent",
        &format!("WorkBuddy/{APP_VERSION}"),
    );
    add_header(&mut headers, "X-Refresh-Token", &account.refresh);
    add_header(&mut headers, "X-Auth-Refresh-Source", "plugin");
    add_header(
        &mut headers,
        "X-Domain",
        &domain_of(account.site, &account.domain),
    );
    if !account.enterprise_id.trim().is_empty() {
        add_header(&mut headers, "X-Enterprise-Id", account.enterprise_id.trim());
        add_header(&mut headers, "X-Tenant-Id", account.enterprise_id.trim());
    }

    let got = api_call(
        client,
        &base,
        reqwest::Method::POST,
        "/v2/plugin/auth/token/refresh",
        headers,
        Some(json!({})),
    )
    .await
    .map_err(|(status, code, msg)| {
        if status == 401 || msg.contains("invalid_grant") {
            account.health = AccountHealth::Expired;
            account.health_text = "登录已过期，请重新登录".to_string();
        }
        format!("Token 续期失败 ({status}, code {code}): {msg}")
    })?;

    let new_access = got
        .get("accessToken")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if new_access.is_empty() {
        return Err("服务端未返回新的 accessToken".to_string());
    }

    let now_ms = Utc::now().timestamp_millis();
    account.access = new_access;
    if let Some(rt) = got.get("refreshToken").and_then(|v| v.as_str()) {
        if !rt.is_empty() {
            account.refresh = rt.to_string();
        }
    }
    if let Some(d) = got.get("domain").and_then(|v| v.as_str()) {
        if !d.is_empty() {
            account.domain = d.to_string();
        }
    }
    if let Some(tt) = got.get("tokenType").and_then(|v| v.as_str()) {
        if !tt.is_empty() {
            account.token_type = tt.to_string();
        }
    }
    let exp = parse_time_ms(&got, &["expiresAt", "expireAt"], &["expiresIn", "expireIn"], now_ms);
    if exp > 0 {
        account.expires_ms = exp;
    }
    let rexp = parse_time_ms(
        &got,
        &["refreshExpiresAt", "refreshTokenExpiresAt"],
        &["refreshExpiresIn", "refreshTokenExpiresIn"],
        now_ms,
    );
    if rexp > 0 {
        account.refresh_expires_ms = rexp;
    }
    account.health = AccountHealth::Ok;
    account.health_text = "泡汤舒适".to_string();
    Ok(true)
}

pub async fn start_browser_oauth(
    client: &Client,
    site: SiteId,
) -> Result<OAuthSessionStart, String> {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    add_header(
        &mut headers,
        "User-Agent",
        &format!("WorkBuddy/{APP_VERSION}"),
    );
    add_header(&mut headers, "X-No-Authorization", "true");
    add_header(&mut headers, "X-No-User-Id", "true");
    add_header(&mut headers, "X-No-Enterprise-Id", "true");
    add_header(&mut headers, "X-No-Department-Info", "true");

    let path = format!("/v2/plugin/auth/state?platform={}", site.platform());
    let data = api_call(
        client,
        site.endpoint(),
        reqwest::Method::POST,
        &path,
        headers,
        Some(json!({})),
    )
    .await
    .map_err(|(_, _, m)| format!("{} 获取登录页失败: {m}", site.display_name()))?;

    let state_token = data
        .get("state")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let auth_url_raw = data
        .get("authUrl")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if state_token.is_empty() || auth_url_raw.is_empty() {
        return Err(format!("{} 返回的登录链接为空", site.display_name()));
    }

    let mut parsed = reqwest::Url::parse(&auth_url_raw)
        .map_err(|e| format!("无效的登录链接: {e}"))?;
    if parsed.scheme() != "https" {
        return Err("登录链接不是 https".to_string());
    }
    let session_hex = Uuid::new_v4().simple().to_string();
    parsed
        .query_pairs_mut()
        .append_pair("version", APP_VERSION)
        .append_pair("loginSessionId", &session_hex);

    Ok(OAuthSessionStart {
        site,
        state_token,
        auth_url: parsed.to_string(),
    })
}

pub async fn poll_browser_oauth(
    client: &Client,
    site: SiteId,
    state_token: &str,
) -> Result<(OAuthPollResult, Option<AccountSecret>), String> {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    add_header(
        &mut headers,
        "User-Agent",
        &format!("WorkBuddy/{APP_VERSION}"),
    );

    let token_path = format!("/v2/plugin/auth/token?state={state_token}");
    let token_res = api_call(
        client,
        site.endpoint(),
        reqwest::Method::GET,
        &token_path,
        headers.clone(),
        None,
    )
    .await;

    let token = match token_res {
        Ok(d) => {
            if d.is_null() || d.as_object().map(|m| m.is_empty()).unwrap_or(true) {
                return Ok((
                    OAuthPollResult {
                        status: "pending".to_string(),
                        account_name: None,
                        error: None,
                    },
                    None,
                ));
            }
            d
        }
        Err((status, code, msg)) => {
            if code == 11217 || status == 408 || status == 429 {
                return Ok((
                    OAuthPollResult {
                        status: "pending".to_string(),
                        account_name: None,
                        error: None,
                    },
                    None,
                ));
            }
            return Ok((
                OAuthPollResult {
                    status: "failed".to_string(),
                    account_name: None,
                    error: Some(msg),
                },
                None,
            ));
        }
    };

    let access = token
        .get("accessToken")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if access.is_empty() {
        return Ok((
            OAuthPollResult {
                status: "failed".to_string(),
                account_name: None,
                error: Some("服务端未返回 accessToken".to_string()),
            },
            None,
        ));
    }

    let now_ms = Utc::now().timestamp_millis();
    let refresh = token
        .get("refreshToken")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let domain = token
        .get("domain")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let token_type = token
        .get("tokenType")
        .and_then(|v| v.as_str())
        .unwrap_or("Bearer")
        .to_string();
    let expires_ms = parse_time_ms(&token, &["expiresAt", "expireAt"], &["expiresIn", "expireIn"], now_ms);
    let refresh_expires_ms = parse_time_ms(
        &token,
        &["refreshExpiresAt", "refreshTokenExpiresAt"],
        &["refreshExpiresIn", "refreshTokenExpiresIn"],
        now_ms,
    );

    // Fetch /v2/plugin/login/account (retry brief 12151)
    let mut who = Value::Null;
    for _ in 0..8 {
        let mut h = HeaderMap::new();
        h.insert(ACCEPT, HeaderValue::from_static("application/json"));
        add_header(&mut h, "User-Agent", &format!("WorkBuddy/{APP_VERSION}"));
        if let Ok(v) = HeaderValue::from_str(&format!("Bearer {access}")) {
            h.insert(AUTHORIZATION, v);
        }
        add_header(&mut h, "X-Domain", &domain_of(site, &domain));
        add_header(&mut h, "X-No-User-Id", "true");
        add_header(&mut h, "X-No-Enterprise-Id", "true");

        match api_call(
            client,
            site.endpoint(),
            reqwest::Method::GET,
            &format!("/v2/plugin/login/account?state={state_token}"),
            h,
            None,
        )
        .await
        {
            Ok(d) if !d.is_null() => {
                who = d;
                break;
            }
            Err((_, 12151, _)) | Ok(_) => {
                tokio::time::sleep(Duration::from_millis(600)).await;
            }
            Err((_, _, m)) => {
                return Ok((
                    OAuthPollResult {
                        status: "failed".to_string(),
                        account_name: None,
                        error: Some(m),
                    },
                    None,
                ));
            }
        }
    }

    let uid = who
        .get("uid")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let nickname = who
        .get("nickname")
        .or_else(|| who.get("name"))
        .or_else(|| who.get("phoneNumber"))
        .and_then(|v| v.as_str())
        .unwrap_or("WorkBuddy 用户")
        .trim()
        .to_string();

    let (ent_id, ent_name) = resolve_enterprise(client, site, &access, &domain, &who).await;
    let is_enterprise = !ent_id.is_empty();
    let avatar_key = if site.is_ai() {
        "avatarSpace"
    } else if ent_name.contains("教育") {
        "avatarScholar"
    } else if is_enterprise {
        "avatarWorker"
    } else {
        "heroChill"
    }
    .to_string();

    let enterprise_label = if !ent_name.is_empty() {
        ent_name.clone()
    } else if is_enterprise {
        format!("企业团队 ({})", ent_id.chars().take(8).collect::<String>())
    } else if site.is_ai() {
        "WorkBuddy AI 个人".to_string()
    } else {
        "个人账户".to_string()
    };

    let display_name = if !ent_name.is_empty() && !nickname.contains(&ent_name) {
        format!("{nickname} · {ent_name}")
    } else {
        nickname
    };

    let acct = AccountSecret {
        id: format!("{}-{}-{}", site.as_str(), uid, Uuid::new_v4().simple()),
        site,
        name: display_name.clone(),
        enterprise: enterprise_label,
        avatar_key,
        source: AuthSource::Oauth,
        uid,
        access,
        refresh,
        expires_ms,
        refresh_expires_ms,
        domain,
        token_type,
        enterprise_id: ent_id,
        is_enterprise,
        health: AccountHealth::Ok,
        health_text: "泡汤舒适".to_string(),
        base_used: 0.0,
        base_total: 0.0,
        extra_used: 0.0,
        extra_total: 0.0,
        outlasts: 0.0,
        runs_out_at: "-".to_string(),
        runs_out_ms: 0,
        runs_out_amount: 0.0,
        cycle_reset_at: "-".to_string(),
        cycle_start_ms: 0,
        cycle_end_ms: 0,
        daily_slice_used: 0.0,
        daily_slice_total: 0.0,
        checkin_status: if site.is_ai() {
            "unsupported".to_string()
        } else {
            "ready".to_string()
        },
        checkin_reward: if site.is_ai() {
            "国际版无签到".to_string()
        } else {
            "待检测".to_string()
        },
        last_checkin_date: String::new(),
        packages: Vec::new(),
        last_snapshot: None,
        daily_history: Vec::new(),
        usage_source: "snapshot".to_string(),
        last_synced_ms: now_ms,
    };

    Ok((
        OAuthPollResult {
            status: "completed".to_string(),
            account_name: Some(display_name),
            error: None,
        },
        Some(acct),
    ))
}

async fn resolve_enterprise(
    client: &Client,
    site: SiteId,
    access: &str,
    domain: &str,
    who: &Value,
) -> (String, String) {
    let own_id = who
        .get("enterpriseId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let own_name = who
        .get("enterpriseName")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let acc_type = who
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if own_id.is_empty() && (acc_type.is_empty() || acc_type == "personal") {
        return (String::new(), String::new());
    }
    if !own_id.is_empty() && !own_name.is_empty() {
        return (own_id, own_name);
    }

    let mut h = HeaderMap::new();
    h.insert(ACCEPT, HeaderValue::from_static("application/json"));
    add_header(&mut h, "User-Agent", &format!("WorkBuddy/{APP_VERSION}"));
    if let Ok(v) = HeaderValue::from_str(&format!("Bearer {access}")) {
        h.insert(AUTHORIZATION, v);
    }
    add_header(&mut h, "X-Domain", &domain_of(site, domain));

    let base = if is_cloud_hosted(domain) {
        format!("https://{}", domain.trim().to_ascii_lowercase())
    } else {
        site.endpoint().to_string()
    };

    if let Ok(list) = api_call(
        client,
        &base,
        reqwest::Method::GET,
        "/v2/plugin/accounts",
        h,
        None,
    )
    .await
    {
        let uid = who.get("uid").and_then(|v| v.as_str()).unwrap_or("");
        if let Some(arr) = list.get("accounts").and_then(|v| v.as_array()) {
            let mine: Vec<&Value> = arr
                .iter()
                .filter(|x| {
                    x.get("uid").and_then(|v| v.as_str()) == Some(uid)
                        && !x
                            .get("enterpriseId")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .is_empty()
                })
                .collect();

            if !own_id.is_empty() {
                let found_name = mine
                    .iter()
                    .find(|x| {
                        x.get("enterpriseId").and_then(|v| v.as_str()).unwrap_or("").trim() == own_id
                    })
                    .and_then(|x| x.get("enterpriseName").and_then(|v| v.as_str()))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                return (own_id, found_name);
            }

            let pick = mine
                .iter()
                .find(|x| {
                    x.get("type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_ascii_lowercase()
                        == acc_type
                })
                .or_else(|| {
                    mine.iter()
                        .find(|x| x.get("lastLogin").and_then(|v| v.as_bool()).unwrap_or(false))
                })
                .or_else(|| mine.first());

            if let Some(p) = pick {
                let id = p
                    .get("enterpriseId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let nm = p
                    .get("enterpriseName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                return (id, nm);
            }
        }
    }
    (own_id, own_name)
}

async fn meter_post(
    client: &Client,
    account: &AccountSecret,
    path: &str,
    body: Value,
) -> Result<Value, (u16, i64, String)> {
    let base = endpoint_of(account.site, &account.domain, &account.source);
    let headers = sign_headers(account);
    api_call(client, &base, reqwest::Method::POST, path, headers, Some(body)).await
}

fn is_plan_code(code: &str, sub_code: &str, site: SiteId) -> bool {
    if code.is_empty() {
        return false;
    }
    if !sub_code.is_empty() && code == sub_code {
        return true;
    }
    if PLAN_CODES.contains(&code) {
        return true;
    }
    !site.is_ai() && code == FREE_MON_CODE
}

fn friendly_pkg_label(code: &str, raw_name: &str) -> String {
    if !raw_name.trim().is_empty() {
        return raw_name.trim().to_string();
    }
    match code {
        c if c == DAILY_CODE => "每日免费体验包".to_string(),
        c if c == FREE_MON_CODE => "免费版月基础包".to_string(),
        "TCACA_code_002_AkiJS3ZHF5" => "Pro 月度基础包".to_string(),
        "TCACA_code_003_FAnt7lcmRT" => "WorkBuddy 月度套餐".to_string(),
        "TCACA_code_009_0XmEQc2xOf" => "加量充值包".to_string(),
        "TCACA_code_028_NtpWi0jzXs" => "套餐赠送奖励包".to_string(),
        "TCACA_code_038_OhvqZtiPKr" => "长期奖励 / 公益赠额".to_string(),
        other => other.to_string(),
    }
}

pub async fn sync_account_usage(
    client: &Client,
    account: &mut AccountSecret,
) -> Result<(), String> {
    let now_ms = Utc::now().timestamp_millis();
    let today = beijing_today_str();

    if account.source == AuthSource::Apikey {
        account.health = AccountHealth::KeyOnly;
        account.health_text = "API Key 模式 (无余额接口)".to_string();
        account.last_synced_ms = now_ms;
        return Ok(());
    }

    if should_refresh_proactively(account, now_ms) {
        let _ = refresh_account_token(client, account).await;
    }

    let mut sum_res = meter_post(
        client,
        account,
        "/billing/meter/get-user-resource-summary",
        json!({}),
    )
    .await;

    if let Err((401, _, _)) = sum_res {
        if refresh_account_token(client, account).await.is_ok() {
            sum_res = meter_post(
                client,
                account,
                "/billing/meter/get-user-resource-summary",
                json!({}),
            )
            .await;
        }
    }

    let sum = match sum_res {
        Ok(v) => v,
        Err((status, code, msg)) => {
            if status == 401 {
                account.health = AccountHealth::Expired;
                account.health_text = "登录失效，需重新登录".to_string();
            } else if code == 11140 {
                account.health = AccountHealth::Restricted;
                account.health_text = "账号风控受限 (11140)".to_string();
            }
            return Err(format!("读取资源汇总失败 ({status}, code {code}): {msg}"));
        }
    };

    // Fetch paid + free package details
    let mut raw_packages: Vec<Value> = Vec::new();
    let day_prefix = today.clone();
    let endpoints = [
        (
            "/billing/meter/get-user-resource-paid-packages",
            json!({
                "PackageCodes": PAID_CODES,
                "NeedRenewInfo": true,
                "PageNumber": 1,
                "PageSize": 200,
                "Status": [0, 3]
            }),
        ),
        (
            "/billing/meter/get-user-resource-free-packages",
            json!({
                "PackageCodes": FREE_CODES,
                "SlicePeriodStartTime": format!("{day_prefix} 00:00:00"),
                "SlicePeriodEndTime": format!("{day_prefix} 23:59:59"),
                "PageNumber": 1,
                "PageSize": 200,
                "Status": [0, 3]
            }),
        ),
    ];

    for (path, body) in endpoints {
        if let Ok(d) = meter_post(client, account, path, body).await {
            if let Some(arr) = d.get("Accounts").and_then(|v| v.as_array()) {
                raw_packages.extend(arr.iter().cloned());
            }
        }
    }

    let sub_code = sum
        .get("SubscriptionPackageCode")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let sum_pkgs = sum
        .get("Packages")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let credit_groups: Vec<Value> = sum
        .get("CreditGroups")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|g| has_non_empty(g, "CycleTotalCapacity"))
        .collect();

    // Enterprise fallback when summary has no packages at all
    if sum_pkgs.is_empty() && raw_packages.is_empty() && credit_groups.is_empty() {
        if let Ok(ent) = meter_post(
            client,
            account,
            "/billing/meter/get-enterprise-user-usage",
            json!({}),
        )
        .await
        {
            let limit = num_at(&ent, &["limitNum"]);
            let used = num_at(&ent, &["credit"]);
            if limit > 0.0 {
                let reset_ms = parse_time_ms(&ent, &["cycleResetTime"], &[], now_ms);
                let start_ms = parse_time_ms(&ent, &["cycleStartTime"], &[], now_ms);
                account.is_enterprise = true;
                account.base_total = limit;
                account.base_used = used.min(limit);
                account.extra_total = 0.0;
                account.extra_used = 0.0;
                account.outlasts = 0.0;
                account.daily_slice_used = 0.0;
                account.daily_slice_total = 0.0;
                account.cycle_start_ms = start_ms;
                account.cycle_end_ms = reset_ms;
                account.cycle_reset_at = format_beijing_ms(reset_ms);
                account.runs_out_ms = reset_ms;
                account.runs_out_at = format_beijing_ms(reset_ms);
                account.runs_out_amount = (limit - used).max(0.0);
                account.packages = vec![PackageItem {
                    code: "enterprise-meter".to_string(),
                    label: "企业成员周期配额 (/billing/meter)".to_string(),
                    kind: "plan_base".to_string(),
                    used,
                    left: (limit - used).max(0.0),
                    total: limit,
                    end_at: format_beijing_ms(reset_ms),
                    end_ms: reset_ms,
                    is_daily_slice: false,
                }];

                let mut pkg_map = HashMap::new();
                pkg_map.insert("enterprise-meter".to_string(), used);
                update_daily_history_with_fallback(
                    client,
                    account,
                    &today,
                    now_ms,
                    used,
                    0.0,
                    0.0,
                    pkg_map,
                )
                .await;
                account.last_synced_ms = now_ms;
                update_health_label(account, now_ms);
                return Ok(());
            }
        }
    }

    let mut base_total = 0.0;
    let mut base_used = 0.0;
    let mut extra_total = 0.0;
    let mut extra_used = 0.0;

    if !credit_groups.is_empty() {
        for g in &credit_groups {
            let kind = g.get("Kind").and_then(|v| v.as_str()).unwrap_or("");
            let t = num_at(g, &["CycleTotalCapacity"]);
            let u = num_at(g, &["CycleUsedCapacity"]);
            if kind == "plan_base" {
                base_total += t;
                base_used += u;
            } else {
                extra_total += t;
                extra_used += u;
            }
        }
    } else {
        for p in &sum_pkgs {
            if has_non_empty(p, "CycleTotalCapacity") {
                let code = p.get("PackageCode").and_then(|v| v.as_str()).unwrap_or("");
                let t = num_at(p, &["CycleTotalCapacity"]);
                let u = num_at(p, &["CycleUsedCapacity"]);
                if is_plan_code(code, sub_code, account.site) {
                    base_total += t;
                    base_used += u;
                } else {
                    extra_total += t;
                    extra_used += u;
                }
            } else if has_non_empty(p, "CycleRemainCapacity") {
                let rem = num_at(p, &["CycleRemainCapacity"]);
                extra_total += rem;
            }
        }
    }

    // Parse detailed packages (also catches extra packages summary omits, plus daily slice & expiry)
    let summed_codes: HashSet<String> = sum_pkgs
        .iter()
        .filter_map(|p| p.get("PackageCode").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .collect();
    let allowed_extra: Vec<&str> = if account.site.is_ai() {
        [EXTRA_CODES, EXTRA_AI_CODES].concat()
    } else {
        EXTRA_CODES.to_vec()
    };

    let mut parsed_packages: Vec<PackageItem> = Vec::new();
    let mut pkg_used_map: HashMap<String, f64> = HashMap::new();
    let mut slice_used_sum = 0.0;
    let mut slice_total_sum = 0.0;
    let mut plan_reset_ms: i64 = 0;
    let mut plan_start_ms: i64 = 0;

    for p in &raw_packages {
        let code = p.get("PackageCode").and_then(|v| v.as_str()).unwrap_or("");
        if code.is_empty() {
            continue;
        }
        let cap_type = p
            .get("CapacityType")
            .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_i64().map(|n| n.to_string())))
            .unwrap_or_default();
        let is_slice = cap_type == "4";
        let end_ms = parse_time_ms(p, &["DeductionEndTime", "ExpiredTime"], &[], now_ms);
        let start_ms = parse_time_ms(p, &["DeductionStartTime", "CycleStartTime"], &[], now_ms);
        if end_ms > 0 && end_ms <= now_ms && !is_slice {
            continue;
        }

        let (t, l) = if is_slice {
            let slice_obj = p
                .get("SlicePeriodUsageDetails")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .unwrap_or(&Value::Null);
            let st = num_at(slice_obj, &["SlicePeriodCapacitySizePrecise", "SlicePeriodCapacitySize"]);
            let sr = num_at(slice_obj, &["SlicePeriodCapacityRemainPrecise", "SlicePeriodCapacityRemain"]);
            (st, sr.min(st))
        } else {
            let ct = num_at(p, &["CycleCapacitySizePrecise", "CycleCapacitySize", "CycleTotalCapacity"]);
            let cr = num_at(p, &["CycleCapacityRemainPrecise", "CycleCapacityRemain", "CycleRemainCapacity"]);
            (ct, if ct > 0.0 { cr.min(ct) } else { cr })
        };

        let u = (t - l).max(0.0);
        if is_slice && t > 0.0 {
            slice_total_sum += t;
            slice_used_sum += u;
        }

        let is_plan = is_plan_code(code, sub_code, account.site);
        if is_plan && end_ms > 0 && (plan_reset_ms == 0 || end_ms < plan_reset_ms) {
            plan_reset_ms = end_ms;
            plan_start_ms = start_ms;
        }

        // Add unlisted extra packages if summary didn't include them (e.g. China free account rewards)
        if !summed_codes.contains(code) && allowed_extra.contains(&code) && t > 0.0 && !is_slice {
            extra_total += t;
            extra_used += u;
        }

        let raw_name = p.get("PackageName").and_then(|v| v.as_str()).unwrap_or("");
        let kind = if is_slice {
            "daily_slice"
        } else if is_plan {
            "plan_base"
        } else if code.contains("009") || code.contains("036") || code.contains("038") {
            "addon"
        } else {
            "benefit"
        };

        pkg_used_map.insert(code.to_string(), u);
        parsed_packages.push(PackageItem {
            code: code.to_string(),
            label: friendly_pkg_label(code, raw_name),
            kind: kind.to_string(),
            used: round2(u),
            left: round2(l),
            total: round2(t),
            end_at: format_beijing_ms(end_ms),
            end_ms,
            is_daily_slice: is_slice,
        });
    }

    // Soonest non-slice package expiry & outlasts calculation
    let mut soonest_ms: i64 = 0;
    let mut soonest_amount = 0.0;
    let mut outlasts = 0.0;

    for pkg in &parsed_packages {
        if pkg.is_daily_slice || pkg.code == DAILY_CODE || pkg.left <= 0.0 {
            continue;
        }
        if pkg.end_ms > now_ms {
            if soonest_ms == 0 || pkg.end_ms < soonest_ms {
                soonest_ms = pkg.end_ms;
                soonest_amount = pkg.left;
            } else if pkg.end_ms == soonest_ms {
                soonest_amount += pkg.left;
            }
            if plan_reset_ms > 0 && pkg.end_ms > plan_reset_ms && pkg.kind != "plan_base" {
                outlasts += pkg.left;
            }
        }
    }

    account.base_total = base_total;
    account.base_used = base_used;
    account.extra_total = extra_total;
    account.extra_used = extra_used;
    account.outlasts = outlasts.min((extra_total - extra_used).max(0.0));
    account.daily_slice_used = slice_used_sum;
    account.daily_slice_total = slice_total_sum;
    account.cycle_start_ms = plan_start_ms;
    account.cycle_end_ms = plan_reset_ms;
    account.cycle_reset_at = format_beijing_ms(plan_reset_ms);
    account.runs_out_ms = soonest_ms;
    account.runs_out_at = format_beijing_ms(soonest_ms);
    account.runs_out_amount = soonest_amount;
    account.packages = parsed_packages;

    update_daily_history_with_fallback(
        client,
        account,
        &today,
        now_ms,
        base_used,
        extra_used,
        slice_used_sum,
        pkg_used_map,
    )
    .await;
    account.last_synced_ms = now_ms;
    update_health_label(account, now_ms);

    // Check CN daily check-in status silently
    if !account.site.is_ai() {
        if let Ok(st) = meter_post(
            client,
            account,
            "/v2/billing/meter/checkin-activity-status",
            json!({}),
        )
        .await
        {
            let active = st.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
            let done = st
                .get("today_checked_in")
                .or_else(|| st.get("todayCheckedIn"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let credit = num_at(&st, &["today_credit", "daily_credit"]);
            if !active {
                account.checkin_status = "inactive".to_string();
                account.checkin_reward = "活动未开启".to_string();
            } else if done {
                account.checkin_status = "done".to_string();
                account.last_checkin_date = today;
                account.checkin_reward = if credit > 0.0 {
                    format!("+{} 积分已领", round2(credit))
                } else {
                    "今日已签".to_string()
                };
            } else {
                account.checkin_status = "ready".to_string();
                account.checkin_reward = if credit > 0.0 {
                    format!("待领取 (+{})", round2(credit))
                } else {
                    "待领取".to_string()
                };
            }
        }
    }

    Ok(())
}

fn update_health_label(account: &mut AccountSecret, now_ms: i64) {
    if account.source == AuthSource::Apikey {
        account.health = AccountHealth::KeyOnly;
        account.health_text = "API Key 模式".to_string();
        return;
    }
    let day_ms: i64 = 86_400_000;
    if account.expires_ms > 0 && account.expires_ms - now_ms <= 10 * day_ms {
        let days = ((account.expires_ms - now_ms) / day_ms).max(0);
        account.health = AccountHealth::RenewSoon;
        account.health_text = format!("{days}天后自动续期");
    } else {
        account.health = AccountHealth::Ok;
        account.health_text = "泡汤舒适".to_string();
    }
}

pub async fn perform_daily_checkin(
    client: &Client,
    account: &mut AccountSecret,
) -> (String, String, f64) {
    if account.site.is_ai() {
        account.checkin_status = "unsupported".to_string();
        account.checkin_reward = "国际版无签到".to_string();
        return ("warn".to_string(), "国际版无签到接口".to_string(), 0.0);
    }

    let today = beijing_today_str();
    match meter_post(
        client,
        account,
        "/v2/billing/meter/checkin-activity-status",
        json!({}),
    )
    .await
    {
        Ok(st) => {
            let active = st.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
            if !active {
                account.checkin_status = "inactive".to_string();
                account.checkin_reward = "活动未开启".to_string();
                return ("warn".to_string(), "今日签到活动未开启 (inactive)".to_string(), 0.0);
            }
            let done = st
                .get("today_checked_in")
                .or_else(|| st.get("todayCheckedIn"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if done {
                let c = num_at(&st, &["today_credit", "daily_credit"]);
                account.checkin_status = "done".to_string();
                account.last_checkin_date = today;
                account.checkin_reward = if c > 0.0 {
                    format!("+{} 积分已领", round2(c))
                } else {
                    "今日已签".to_string()
                };
                return ("success".to_string(), "今日已完成签到".to_string(), 0.0);
            }
        }
        Err((_, 1001, _)) => {
            account.checkin_status = "done".to_string();
            account.last_checkin_date = today;
            return ("success".to_string(), "今日已完成签到 (1001)".to_string(), 0.0);
        }
        Err((_, _, msg)) => {
            return ("error".to_string(), format!("检查签到状态失败: {msg}"), 0.0);
        }
    }

    for attempt in 0..3 {
        match meter_post(client, account, "/v2/billing/meter/daily-checkin", json!({})).await {
            Ok(got) => {
                let credit = num_at(&got, &["credit"]);
                let streak = num_at(&got, &["streak_days"]);
                account.checkin_status = "done".to_string();
                account.last_checkin_date = today.clone();
                if credit > 0.0 {
                    account.extra_total += credit;
                    account.outlasts += credit;
                    record_excluded_grant(account, &today, credit);
                    account.checkin_reward = format!("+{} 积分刚刚到账", round2(credit));
                } else {
                    account.checkin_reward = "签到成功".to_string();
                }
                let detail = if credit > 0.0 && streak > 0.0 {
                    format!("签到成功！领取 +{} 积分（连签 {} 天，已从消耗剔除）🍊", round2(credit), streak as i64)
                } else if credit > 0.0 {
                    format!("签到成功！领取 +{} 积分（已从消耗剔除）🍊", round2(credit))
                } else {
                    "签到成功 🍊".to_string()
                };
                return ("success".to_string(), detail, credit);
            }
            Err((_, 1001, _)) => {
                account.checkin_status = "done".to_string();
                account.last_checkin_date = today;
                return ("success".to_string(), "今日已完成签到 (1001)".to_string(), 0.0);
            }
            Err((_, 1002, msg)) => {
                account.checkin_status = "ineligible".to_string();
                account.checkin_reward = "需官方 App 签到".to_string();
                return ("warn".to_string(), format!("无签到资格/需官方端签到 (1002): {msg}"), 0.0);
            }
            Err((_, 1003, msg)) => {
                account.checkin_status = "inactive".to_string();
                account.checkin_reward = "活动未开启".to_string();
                return ("warn".to_string(), format!("活动未开启 (1003): {msg}"), 0.0);
            }
            Err((401, _, _)) => {
                if meter_post(client, account, "/billing/meter/get-user-resource-summary", json!({}))
                    .await
                    .is_ok()
                {
                    account.checkin_status = "ineligible".to_string();
                    account.checkin_reward = "需官方 App 签到".to_string();
                    return (
                        "warn".to_string(),
                        "该账号需在 WorkBuddy 官方桌面客户端内手动签到".to_string(),
                        0.0,
                    );
                }
                return ("error".to_string(), "登录凭证已失效，请重新登录".to_string(), 0.0);
            }
            Err((status, code, msg)) => {
                if (status >= 500 || code == 10000) && attempt < 2 {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    continue;
                }
                return ("error".to_string(), format!("签到失败 ({status}, code {code}): {msg}"), 0.0);
            }
        }
    }
    ("error".to_string(), "签到重试次数已耗尽".to_string(), 0.0)
}

pub async fn fetch_live_models(
    client: &Client,
    account: Option<&AccountSecret>,
    site: SiteId,
) -> Vec<ModelItem> {
    if let Some(acc) = account {
        let should_fetch = acc.source != AuthSource::Apikey
            || acc.access.starts_with("ck_")
            || acc.access.starts_with("pt_");
        if should_fetch && !acc.access.is_empty() {
            let base = endpoint_of(acc.site, &acc.domain, &acc.source);
            let headers = sign_headers(acc);
            if let Ok(cfg) =
                api_call(client, &base, reqwest::Method::GET, "/v3/config", headers, None).await
            {
                let parsed = parse_config_models(acc.site, &cfg);
                if !parsed.is_empty() {
                    return parsed;
                }
            }
        }
    }
    fallback_models(site)
}

fn parse_config_models(site: SiteId, cfg: &Value) -> Vec<ModelItem> {
    let models_arr = cfg
        .get("models")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let promotions = cfg
        .get("modelPromotions")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut cli_ids: Vec<String> = Vec::new();
    if let Some(agents) = cfg.get("agents").and_then(|v| v.as_array()) {
        for ag in agents {
            if ag.get("name").and_then(|v| v.as_str()) == Some("cli") {
                if let Some(ms) = ag.get("models").and_then(|v| v.as_array()) {
                    for id in ms {
                        if let Some(s) = id.as_str() {
                            cli_ids.push(s.to_string());
                        }
                    }
                }
            }
        }
    }
    for d in &models_arr {
        if let Some(id) = d.get("id").and_then(|v| v.as_str()) {
            if id.starts_with("custom:") && !cli_ids.contains(&id.to_string()) {
                cli_ids.push(id.to_string());
            }
        }
    }

    let mut out = Vec::new();
    for id in cli_ids {
        let d = models_arr
            .iter()
            .find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id.as_str()));
        let name = d
            .and_then(|x| x.get("name").and_then(|v| v.as_str()))
            .unwrap_or(&id)
            .to_string();
        let ctx_num = d.map(|x| num_at(x, &["maxInputTokens"])).unwrap_or(128_000.0);
        let ctx_str = if ctx_num >= 1000.0 {
            format!("{}K", (ctx_num / 1000.0).round() as i64)
        } else {
            "128K".to_string()
        };

        let credits_raw = d
            .and_then(|x| x.get("credits").and_then(|v| v.as_str()))
            .unwrap_or("")
            .trim();
        let mut rate = if credits_raw.is_empty() {
            "未标价".to_string()
        } else {
            credits_raw.replace(" credits", "")
        };
        let mut free = credits_raw.contains("0.00") || credits_raw == "0";
        let mut rate_was = None;
        let mut night_free = false;

        for p in &promotions {
            let p_model = p.get("modelId").and_then(|v| v.as_str()).unwrap_or("");
            if p_model != id {
                continue;
            }
            if p.get("schedule")
                .and_then(|s| s.get("daily"))
                .and_then(|d| d.as_array())
                .map(|a| !a.is_empty())
                .unwrap_or(false)
            {
                night_free = true;
            } else if p.get("discount").and_then(|v| v.as_f64()) == Some(0.0) {
                rate_was = Some(rate.clone());
                rate = "x0.00".to_string();
                free = true;
            }
        }

        let protocol = if !site.is_ai() && id.starts_with("claude-") {
            "Anthropic /v1/messages".to_string()
        } else {
            "OpenAI Chat".to_string()
        };

        let efforts = d
            .and_then(|x| x.get("reasoning").and_then(|r| r.get("levels")).and_then(|l| l.as_array()))
            .map(|a| a.len().clamp(1, 5))
            .unwrap_or(3);

        out.push(ModelItem {
            id,
            name,
            site,
            protocol,
            rate,
            rate_was,
            free,
            night_free,
            context: ctx_str,
            efforts,
        });
    }
    out
}

pub fn fallback_models(site: SiteId) -> Vec<ModelItem> {
    match site {
        SiteId::Workbuddy => vec![
            ModelItem {
                id: "claude-opus-5.5".to_string(),
                name: "Claude Opus 5.5".to_string(),
                site: SiteId::Workbuddy,
                protocol: "Anthropic /v1/messages".to_string(),
                rate: "x1.00".to_string(),
                rate_was: None,
                free: false,
                night_free: false,
                context: "200K".to_string(),
                efforts: 5,
            },
            ModelItem {
                id: "claude-sonnet-5.5".to_string(),
                name: "Claude Sonnet 5.5".to_string(),
                site: SiteId::Workbuddy,
                protocol: "Anthropic /v1/messages".to_string(),
                rate: "x0.35".to_string(),
                rate_was: None,
                free: false,
                night_free: false,
                context: "200K".to_string(),
                efforts: 5,
            },
            ModelItem {
                id: "deepseek-v4.1-flash".to_string(),
                name: "DeepSeek-V4.1-Flash".to_string(),
                site: SiteId::Workbuddy,
                protocol: "OpenAI Chat".to_string(),
                rate: "x0.11".to_string(),
                rate_was: None,
                free: false,
                night_free: false,
                context: "128K".to_string(),
                efforts: 2,
            },
            ModelItem {
                id: "step-5-preview".to_string(),
                name: "Step-5-Preview".to_string(),
                site: SiteId::Workbuddy,
                protocol: "OpenAI Chat".to_string(),
                rate: "x0.00".to_string(),
                rate_was: Some("x0.29".to_string()),
                free: true,
                night_free: false,
                context: "256K".to_string(),
                efforts: 3,
            },
            ModelItem {
                id: "hy4-preview".to_string(),
                name: "Hy4-Preview".to_string(),
                site: SiteId::Workbuddy,
                protocol: "OpenAI Chat".to_string(),
                rate: "x0.25".to_string(),
                rate_was: None,
                free: false,
                night_free: true,
                context: "128K".to_string(),
                efforts: 2,
            },
            ModelItem {
                id: "glm-5.3-flash".to_string(),
                name: "GLM-5.3-Flash".to_string(),
                site: SiteId::Workbuddy,
                protocol: "OpenAI Chat".to_string(),
                rate: "x0.00".to_string(),
                rate_was: None,
                free: true,
                night_free: false,
                context: "128K".to_string(),
                efforts: 2,
            },
        ],
        SiteId::WorkbuddyAi => vec![
            ModelItem {
                id: "deepseek-v4.1-flash".to_string(),
                name: "DeepSeek-V4.1-Flash".to_string(),
                site: SiteId::WorkbuddyAi,
                protocol: "OpenAI Chat".to_string(),
                rate: "x0.00".to_string(),
                rate_was: None,
                free: true,
                night_free: false,
                context: "128K".to_string(),
                efforts: 2,
            },
            ModelItem {
                id: "claude-opus-5.5".to_string(),
                name: "Claude Opus 5.5".to_string(),
                site: SiteId::WorkbuddyAi,
                protocol: "OpenAI Chat".to_string(),
                rate: "x1.00".to_string(),
                rate_was: None,
                free: false,
                night_free: false,
                context: "200K".to_string(),
                efforts: 3,
            },
            ModelItem {
                id: "gpt-5.5".to_string(),
                name: "GPT-5.5".to_string(),
                site: SiteId::WorkbuddyAi,
                protocol: "OpenAI Chat".to_string(),
                rate: "x0.80".to_string(),
                rate_was: None,
                free: false,
                night_free: false,
                context: "256K".to_string(),
                efforts: 4,
            },
        ],
    }
}

pub fn desktop_auth_path(site: SiteId) -> PathBuf {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("CodeBuddyExtension")
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Library")
            .join("Application Support")
            .join("CodeBuddyExtension")
    } else {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".local")
            .join("share")
            .join("CodeBuddyExtension")
    };
    base.join("Data")
        .join("Public")
        .join("auth")
        .join(format!("{}.info", site.auth_file_id()))
}

pub fn probe_desktop_file(site: SiteId) -> DesktopProbeResult {
    let path = desktop_auth_path(site);
    let path_str = path.to_string_lossy().to_string();
    let Ok(raw) = fs::read_to_string(&path) else {
        return DesktopProbeResult {
            site,
            path: path_str,
            exists: false,
            encrypted: false,
            can_import: false,
            message: format!("未检测到 {} 桌面客户端本地登录文件", site.display_name()),
        };
    };

    let Ok(v) = serde_json::from_str::<Value>(&raw) else {
        return DesktopProbeResult {
            site,
            path: path_str,
            exists: true,
            encrypted: false,
            can_import: false,
            message: "检测到桌面登录文件，但格式无法解析".to_string(),
        };
    };

    let auth = v.get("auth").unwrap_or(&Value::Null);
    let encrypted = auth
        .get("accessToken")
        .and_then(|x| x.get("$wbEncrypted"))
        .is_some()
        || auth
            .get("refreshToken")
            .and_then(|x| x.get("$wbEncrypted"))
            .is_some();

    if encrypted {
        return DesktopProbeResult {
            site,
            path: path_str,
            exists: true,
            encrypted: true,
            can_import: false,
            message: "检测到 WorkBuddy 5.6+ 加密存储，外部无法解密，请改用「浏览器 OAuth」登录".to_string(),
        };
    }

    let has_token = auth
        .get("accessToken")
        .and_then(|x| x.as_str())
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    DesktopProbeResult {
        site,
        path: path_str,
        exists: true,
        encrypted: false,
        can_import: has_token,
        message: if has_token {
            "检测到可读的桌面端明文登录态，可直接挂载同步！".to_string()
        } else {
            "桌面登录文件中缺少有效 Token".to_string()
        },
    }
}

pub async fn parse_and_import_json(
    client: &Client,
    site: SiteId,
    raw_json: &str,
    source: AuthSource,
) -> Result<AccountSecret, String> {
    let v: Value =
        serde_json::from_str(raw_json).map_err(|e| format!("JSON 解析失败: {e}"))?;

    // Support .info ({ auth, account }), single object, array, or auth.json map
    let entry = if let Some(arr) = v.as_array() {
        arr.first().cloned().ok_or("导入数组为空")?
    } else if v.get("auth").is_some() {
        v.clone()
    } else if let Some(wb) = v.get(site.as_str()) {
        wb.clone()
    } else {
        v
    };

    let auth_obj = entry.get("auth").unwrap_or(&entry);
    if auth_obj
        .get("accessToken")
        .and_then(|x| x.get("$wbEncrypted"))
        .is_some()
    {
        return Err("该文件属于 WorkBuddy 5.6+ 加密格式，无法直接导入".to_string());
    }

    let access = auth_obj
        .get("accessToken")
        .or_else(|| auth_obj.get("access_token"))
        .or_else(|| auth_obj.get("access"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let refresh = auth_obj
        .get("refreshToken")
        .or_else(|| auth_obj.get("refresh_token"))
        .or_else(|| auth_obj.get("refresh"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    if access.is_empty() && refresh.is_empty() {
        return Err("未在文件中找到 accessToken 或 refreshToken".to_string());
    }

    let acct_obj = entry.get("account").unwrap_or(&entry);
    let uid = acct_obj
        .get("uid")
        .and_then(|x| x.as_str())
        .unwrap_or("imported_uid")
        .to_string();
    let name = acct_obj
        .get("nickname")
        .or_else(|| acct_obj.get("accountId"))
        .or_else(|| acct_obj.get("phoneNumber"))
        .and_then(|x| x.as_str())
        .unwrap_or("导入住客")
        .to_string();
    let domain = auth_obj
        .get("domain")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let ent_id = acct_obj
        .get("enterpriseId")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    let now_ms = Utc::now().timestamp_millis();
    let mut acct = AccountSecret {
        id: format!("{}-imp-{}", site.as_str(), Uuid::new_v4().simple()),
        site,
        name,
        enterprise: if ent_id.is_empty() {
            "导入凭证".to_string()
        } else {
            format!("企业 ({})", ent_id.chars().take(8).collect::<String>())
        },
        avatar_key: if site.is_ai() {
            "avatarSpace".to_string()
        } else {
            "heroChill".to_string()
        },
        source: source.clone(),
        uid,
        access,
        refresh,
        expires_ms: now_ms + 7 * 86_400_000,
        refresh_expires_ms: now_ms + 30 * 86_400_000,
        domain,
        token_type: "Bearer".to_string(),
        enterprise_id: ent_id.clone(),
        is_enterprise: !ent_id.is_empty(),
        health: AccountHealth::Ok,
        health_text: "刚刚导入 ✨".to_string(),
        base_used: 0.0,
        base_total: 0.0,
        extra_used: 0.0,
        extra_total: 0.0,
        outlasts: 0.0,
        runs_out_at: "-".to_string(),
        runs_out_ms: 0,
        runs_out_amount: 0.0,
        cycle_reset_at: "-".to_string(),
        cycle_start_ms: 0,
        cycle_end_ms: 0,
        daily_slice_used: 0.0,
        daily_slice_total: 0.0,
        checkin_status: if site.is_ai() {
            "unsupported".to_string()
        } else {
            "ready".to_string()
        },
        checkin_reward: if site.is_ai() {
            "国际版无签到".to_string()
        } else {
            "待检测".to_string()
        },
        last_checkin_date: String::new(),
        packages: Vec::new(),
        last_snapshot: None,
        daily_history: Vec::new(),
        usage_source: "snapshot".to_string(),
        last_synced_ms: now_ms,
    };

    if source == AuthSource::Import && !acct.refresh.is_empty() {
        refresh_account_token(client, &mut acct).await?;
    }
    Ok(acct)
}

fn parse_record_beijing_date(item: &Value, now_ms: i64) -> Option<String> {
    for key in ["requestTime", "createdAt", "createTime"] {
        if let Some(val) = item.get(key) {
            if let Some(s) = val.as_str() {
                let trimmed = s.trim();
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
                    return Some(
                        dt.with_timezone(&beijing_offset())
                            .format("%Y-%m-%d")
                            .to_string(),
                    );
                }
                if trimmed.len() >= 10 && NaiveDate::parse_from_str(&trimmed[..10], "%Y-%m-%d").is_ok()
                {
                    return Some(trimmed[..10].to_string());
                }
            }
        }
    }
    let ms = parse_time_ms(item, &["requestTime", "createdAt", "createTime"], &[], now_ms);
    if ms > 0 {
        if let Some(dt) = chrono::DateTime::from_timestamp_millis(ms) {
            return Some(
                dt.with_timezone(&beijing_offset())
                    .format("%Y-%m-%d")
                    .to_string(),
            );
        }
    }
    None
}

pub(crate) fn build_daily_history_from_usage_records(
    records: &[Value],
    today_bj: NaiveDate,
    existing_history: &[DailyCreditPoint],
    today_slice_used: f64,
) -> Vec<DailyCreditPoint> {
    let today_str = today_bj.format("%Y-%m-%d").to_string();
    let existing_grants: HashMap<&str, f64> = existing_history
        .iter()
        .map(|p| (p.date.as_str(), p.excluded_grant))
        .collect();

    let mut days: Vec<DailyCreditPoint> = Vec::with_capacity(30);
    let mut date_index: HashMap<String, usize> = HashMap::with_capacity(30);
    for offset in (0..30).rev() {
        let d = today_bj - ChronoDuration::days(offset);
        let date = d.format("%Y-%m-%d").to_string();
        let label = if d == today_bj {
            "今日".to_string()
        } else {
            d.format("%m-%d").to_string()
        };
        let excluded_grant = existing_grants.get(date.as_str()).copied().unwrap_or(0.0);
        let idx = days.len();
        date_index.insert(date.clone(), idx);
        days.push(DailyCreditPoint {
            date,
            label,
            base: 0.0,
            extra: 0.0,
            slice: 0.0,
            excluded_grant,
            request_count: 0,
            model_credits: HashMap::new(),
        });
    }

    let now_ms = Utc::now().timestamp_millis();
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut raw_totals = vec![0.0_f64; 30];
    let mut raw_models: Vec<HashMap<String, f64>> = vec![HashMap::new(); 30];

    for item in records {
        let rid = item
            .get("requestId")
            .or_else(|| item.get("id"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if !rid.is_empty() && !seen_ids.insert(rid) {
            continue;
        }
        let Some(date_str) = parse_record_beijing_date(item, now_ms) else {
            continue;
        };
        let Some(&idx) = date_index.get(&date_str) else {
            continue;
        };

        let credit = num_at(item, &["credit", "credits", "cost"]).max(0.0);
        days[idx].request_count = days[idx].request_count.saturating_add(1);
        raw_totals[idx] += credit;
        if credit > 0.0 {
            let model = item
                .get("model")
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("unknown")
                .to_string();
            *raw_models[idx].entry(model).or_insert(0.0) += credit;
        }
    }

    for (idx, pt) in days.iter_mut().enumerate() {
        let day_total = round2(raw_totals[idx]);
        if pt.date == today_str && today_slice_used > 0.0 && day_total > 0.0 {
            let slice = round2(today_slice_used.min(day_total));
            pt.slice = slice;
            pt.base = round2((day_total - slice).max(0.0));
            pt.extra = 0.0;
        } else {
            pt.base = day_total;
            pt.slice = 0.0;
            pt.extra = 0.0;
        }
        for (model, val) in &raw_models[idx] {
            let rounded = round2(*val);
            if rounded > 0.0 {
                pt.model_credits.insert(model.clone(), rounded);
            }
        }
    }

    days
}

async fn fetch_request_usage_history(
    client: &Client,
    account: &AccountSecret,
    today_bj: NaiveDate,
    today_slice_used: f64,
) -> Result<Vec<DailyCreditPoint>, String> {
    let start_date = (today_bj - ChronoDuration::days(29))
        .format("%Y-%m-%d")
        .to_string();
    let end_date = today_bj.format("%Y-%m-%d").to_string();
    const PAGE_SIZE: usize = 200;
    const MAX_PAGES: usize = 25;

    let mut all_records: Vec<Value> = Vec::new();
    for page_num in 1..=MAX_PAGES {
        let data = meter_post(
            client,
            account,
            "/billing/meter/get-user-request-usage",
            json!({
                "startTime": format!("{start_date} 00:00:00"),
                "endTime": format!("{end_date} 23:59:59"),
                "pageNum": page_num,
                "pageSize": PAGE_SIZE
            }),
        )
        .await
        .map_err(|(status, code, msg)| {
            format!("读取请求扣费流水失败 ({status}, code {code}): {msg}")
        })?;

        let Some(obj) = data.as_object() else {
            return Err("流水接口返回结构异常".to_string());
        };
        let total = obj.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
        if total == 0 {
            break;
        }
        let items = obj
            .get("data")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "流水接口缺少 data 数组".to_string())?;
        let count = items.len();
        all_records.extend(items.iter().cloned());
        if count == 0 || count < PAGE_SIZE || (page_num * PAGE_SIZE) as u64 >= total {
            break;
        }
    }

    Ok(build_daily_history_from_usage_records(
        &all_records,
        today_bj,
        &account.daily_history,
        today_slice_used,
    ))
}

async fn update_daily_history_with_fallback(
    client: &Client,
    account: &mut AccountSecret,
    today: &str,
    now_ms: i64,
    base_used: f64,
    extra_used: f64,
    slice_used: f64,
    pkg_used_map: HashMap<String, f64>,
) {
    let today_bj = beijing_now().date_naive();
    match fetch_request_usage_history(client, account, today_bj, slice_used).await {
        Ok(api_history) => {
            account.daily_history = api_history;
            account.usage_source = "api".to_string();
            account.last_snapshot = Some(UsageSnapshot {
                date: today.to_string(),
                base_used,
                extra_used,
                slice_used,
                package_used: pkg_used_map,
                captured_at_ms: now_ms,
            });
        }
        Err(_) => {
            record_usage_snapshot(
                account,
                today,
                now_ms,
                base_used,
                extra_used,
                slice_used,
                pkg_used_map,
            );
            account.usage_source = "snapshot".to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_30_day_history_dedupes_and_aggregates_models() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let existing = vec![DailyCreditPoint {
            date: "2026-12-06".to_string(),
            label: "今日".to_string(),
            excluded_grant: 20.0,
            ..Default::default()
        }];
        let records = vec![
            json!({
                "requestId": "r1",
                "credit": 6.91,
                "model": "hy-image3.5-preview",
                "requestTime": "2026-12-03 22:35:00"
            }),
            json!({
                "requestId": "r1",
                "credit": 6.91,
                "model": "hy-image3.5-preview",
                "requestTime": "2026-12-03 22:35:00"
            }),
            json!({
                "requestId": "r2",
                "credit": 40.72,
                "model": "deepseek-v4.1-flash",
                "requestTime": "2026-12-03 14:30:00"
            }),
            json!({
                "requestId": "r3",
                "credit": 10.50,
                "model": "deepseek-v4.1-flash",
                "requestTime": "2026-12-06 10:00:00"
            }),
            json!({
                "requestId": "r4",
                "credit": 2.25,
                "model": "",
                "requestTime": "2026-12-06 11:00:00"
            }),
            json!({
                "requestId": "old",
                "credit": 99.0,
                "model": "deepseek-v4.1-flash",
                "requestTime": "2026-10-01 08:00:00"
            }),
        ];

        let out = build_daily_history_from_usage_records(&records, today, &existing, 3.0);
        assert_eq!(out.len(), 30);
        assert_eq!(out[0].date, "2026-11-07");
        assert_eq!(out[29].date, "2026-12-06");
        assert_eq!(out[29].label, "今日");

        let dec3 = out.iter().find(|d| d.date == "2026-12-03").unwrap();
        assert_eq!(dec3.request_count, 2);
        assert_eq!(dec3.base, 47.63);
        assert_eq!(dec3.model_credits.get("hy-image3.5-preview"), Some(&6.91));
        assert_eq!(dec3.model_credits.get("deepseek-v4.1-flash"), Some(&40.72));

        let dec6 = &out[29];
        assert_eq!(dec6.request_count, 2);
        assert_eq!(dec6.slice, 3.0);
        assert_eq!(dec6.base, 9.75);
        assert_eq!(round2(dec6.base + dec6.extra + dec6.slice), 12.75);
        assert_eq!(dec6.excluded_grant, 20.0);
        assert_eq!(dec6.model_credits.get("unknown"), Some(&2.25));
    }
}
