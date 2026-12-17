mod dsh;
mod models;
mod storage;
mod workbuddy;

use crate::models::{
    AccountHealth, AccountSecret, AppSettings, AuthSource, CheckinLogEntry, DashboardPayload,
    DesktopProbeResult, ModelItem, OAuthPollResult, OAuthSessionStart, PersistedStore, SiteId,
};
use crate::storage::{
    beijing_now, beijing_time_str, beijing_today_str, load_store, save_store, to_account_view,
};
use crate::workbuddy::{
    build_http_client, fetch_live_models, parse_and_import_json, perform_daily_checkin,
    poll_browser_oauth, probe_desktop_file, refresh_account_token, start_browser_oauth,
    sync_account_usage,
};
use chrono::Utc;
use reqwest::Client;
use std::fs;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tokio::sync::Mutex;
use uuid::Uuid;

pub struct AppState {
    pub store: Arc<Mutex<PersistedStore>>,
    pub http: Client,
    pub last_synced_at: Arc<Mutex<String>>,
}

fn build_dashboard_payload(store: &PersistedStore, last_synced_at: String) -> DashboardPayload {
    let now_ms = Utc::now().timestamp_millis();
    let today = beijing_today_str();
    let accounts = store
        .accounts
        .iter()
        .map(|a| to_account_view(a, now_ms, &today))
        .collect();

    DashboardPayload {
        accounts,
        checkin_logs: store.checkin_logs.clone(),
        settings: store.settings.clone(),
        last_synced_at,
    }
}

fn upsert_real_account(store: &mut PersistedStore, incoming: AccountSecret) {
    if let Some(pos) = store.accounts.iter().position(|existing| {
        existing.site == incoming.site
            && existing.uid == incoming.uid
            && existing.enterprise_id == incoming.enterprise_id
            && !incoming.uid.is_empty()
    }) {
        let mut updated = incoming;
        updated.daily_history = store.accounts[pos].daily_history.clone();
        updated.last_snapshot = store.accounts[pos].last_snapshot.clone();
        store.accounts[pos] = updated;
    } else {
        store.accounts.insert(0, incoming);
    }
}

#[tauri::command]
async fn get_dashboard(state: State<'_, AppState>) -> Result<DashboardPayload, String> {
    let store = state.store.lock().await;
    let synced = state.last_synced_at.lock().await.clone();
    Ok(build_dashboard_payload(&store, synced))
}

#[tauri::command]
async fn refresh_all_accounts(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DashboardPayload, String> {
    let payload = refresh_all_inner(&state.store, &state.http, &state.last_synced_at).await?;
    let _ = app.emit("dashboard-updated", &payload);
    Ok(payload)
}

async fn refresh_all_inner(
    store_arc: &Arc<Mutex<PersistedStore>>,
    http: &Client,
    synced_arc: &Arc<Mutex<String>>,
) -> Result<DashboardPayload, String> {
    let mut accounts_clone = {
        let guard = store_arc.lock().await;
        guard.accounts.clone()
    };

    for acc in &mut accounts_clone {
        if let Err(err) = sync_account_usage(http, acc).await {
            if acc.health == AccountHealth::Ok {
                acc.health_text = format!("同步提示: {}", err.chars().take(28).collect::<String>());
            }
        }
    }

    let now_time = beijing_time_str();
    {
        let mut s = synced_arc.lock().await;
        *s = now_time.clone();
    }

    let mut guard = store_arc.lock().await;
    guard.accounts = accounts_clone;
    save_store(&guard)?;
    Ok(build_dashboard_payload(&guard, now_time))
}

#[tauri::command]
async fn refresh_account(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<DashboardPayload, String> {
    let mut target = {
        let guard = state.store.lock().await;
        guard
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
            .ok_or_else(|| "未找到指定账号".to_string())?
    };

    sync_account_usage(&state.http, &mut target).await?;

    let now_time = beijing_time_str();
    *state.last_synced_at.lock().await = now_time.clone();

    let mut guard = state.store.lock().await;
    if let Some(slot) = guard.accounts.iter_mut().find(|a| a.id == account_id) {
        *slot = target;
    }
    save_store(&guard)?;
    Ok(build_dashboard_payload(&guard, now_time))
}

#[tauri::command]
async fn renew_account_token(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<DashboardPayload, String> {
    let mut target = {
        let guard = state.store.lock().await;
        guard
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
            .ok_or_else(|| "未找到该账号".to_string())?
    };

    refresh_account_token(&state.http, &mut target).await?;

    let mut guard = state.store.lock().await;
    if let Some(slot) = guard.accounts.iter_mut().find(|a| a.id == account_id) {
        *slot = target;
    }
    save_store(&guard)?;
    Ok(build_dashboard_payload(
        &guard,
        state.last_synced_at.lock().await.clone(),
    ))
}

#[tauri::command]
async fn start_oauth_login(
    state: State<'_, AppState>,
    site: SiteId,
) -> Result<OAuthSessionStart, String> {
    start_browser_oauth(&state.http, site).await
}

#[tauri::command]
async fn poll_oauth_login(
    state: State<'_, AppState>,
    site: SiteId,
    state_token: String,
) -> Result<OAuthPollResult, String> {
    let (res, maybe_acct) = poll_browser_oauth(&state.http, site, &state_token).await?;
    if let Some(mut acct) = maybe_acct {
        let _ = sync_account_usage(&state.http, &mut acct).await;
        let mut guard = state.store.lock().await;
        upsert_real_account(&mut guard, acct);
        save_store(&guard)?;
    }
    Ok(res)
}

#[tauri::command]
async fn add_api_key_account(
    state: State<'_, AppState>,
    site: SiteId,
    api_key: String,
) -> Result<DashboardPayload, String> {
    let key = api_key.trim().to_string();
    if key.len() < 8 {
        return Err("API Key 长度过短，请检查后重试".to_string());
    }
    let suffix: String = key
        .chars()
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let uid = format!("anonymous_{suffix}");
    let now_ms = Utc::now().timestamp_millis();

    let acct = AccountSecret {
        id: format!("{}-key-{}", site.as_str(), Uuid::new_v4().simple()),
        site,
        name: uid.clone(),
        enterprise: "API Key 模式 (无余额接口)".to_string(),
        avatar_key: if site.is_ai() {
            "avatarSpace".to_string()
        } else {
            "heroChill".to_string()
        },
        source: AuthSource::Apikey,
        uid,
        access: key,
        refresh: String::new(),
        expires_ms: 0,
        refresh_expires_ms: 0,
        domain: String::new(),
        token_type: "Bearer".to_string(),
        enterprise_id: String::new(),
        is_enterprise: false,
        health: AccountHealth::KeyOnly,
        health_text: "API Key 模式".to_string(),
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
        checkin_status: "unsupported".to_string(),
        checkin_reward: "Key 模式无签到".to_string(),
        last_checkin_date: String::new(),
        packages: Vec::new(),
        last_snapshot: None,
        daily_history: Vec::new(),
        usage_source: "snapshot".to_string(),
        last_synced_ms: now_ms,
    };

    let mut guard = state.store.lock().await;
    upsert_real_account(&mut guard, acct);
    save_store(&guard)?;
    Ok(build_dashboard_payload(
        &guard,
        state.last_synced_at.lock().await.clone(),
    ))
}

#[tauri::command]
async fn probe_desktop_login(site: SiteId) -> Result<DesktopProbeResult, String> {
    Ok(probe_desktop_file(site))
}

#[tauri::command]
async fn import_desktop_login(
    state: State<'_, AppState>,
    site: SiteId,
) -> Result<DashboardPayload, String> {
    let probe = probe_desktop_file(site);
    if !probe.can_import {
        return Err(probe.message);
    }
    let raw = fs::read_to_string(&probe.path).map_err(|e| format!("读取桌面文件失败: {e}"))?;
    let mut acct = parse_and_import_json(&state.http, site, &raw, AuthSource::Desktop).await?;
    let _ = sync_account_usage(&state.http, &mut acct).await;

    let mut guard = state.store.lock().await;
    upsert_real_account(&mut guard, acct);
    save_store(&guard)?;
    Ok(build_dashboard_payload(
        &guard,
        state.last_synced_at.lock().await.clone(),
    ))
}

#[tauri::command]
async fn import_auth_file(
    state: State<'_, AppState>,
    site: SiteId,
    raw_json: String,
) -> Result<DashboardPayload, String> {
    let mut acct = parse_and_import_json(&state.http, site, &raw_json, AuthSource::Import).await?;
    let _ = sync_account_usage(&state.http, &mut acct).await;

    let mut guard = state.store.lock().await;
    upsert_real_account(&mut guard, acct);
    save_store(&guard)?;
    Ok(build_dashboard_payload(
        &guard,
        state.last_synced_at.lock().await.clone(),
    ))
}

#[tauri::command]
async fn remove_account(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<DashboardPayload, String> {
    let mut guard = state.store.lock().await;
    guard.accounts.retain(|a| a.id != account_id);
    save_store(&guard)?;
    Ok(build_dashboard_payload(
        &guard,
        state.last_synced_at.lock().await.clone(),
    ))
}

#[tauri::command]
async fn checkin_account(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<DashboardPayload, String> {
    let mut target = {
        let guard = state.store.lock().await;
        guard
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
            .ok_or_else(|| "未找到该账号".to_string())?
    };

    let (status, detail, _) = perform_daily_checkin(&state.http, &mut target).await;
    let now_hm = beijing_now().format("%H:%M").to_string();

    let mut guard = state.store.lock().await;
    let acct_name = target.name.clone();
    if let Some(slot) = guard.accounts.iter_mut().find(|a| a.id == account_id) {
        *slot = target;
    }
    guard.checkin_logs.insert(
        0,
        CheckinLogEntry {
            id: Uuid::new_v4().to_string(),
            time: format!("今天 {now_hm}"),
            account: acct_name,
            status,
            detail,
        },
    );
    if guard.checkin_logs.len() > 40 {
        guard.checkin_logs.truncate(40);
    }
    save_store(&guard)?;
    Ok(build_dashboard_payload(
        &guard,
        state.last_synced_at.lock().await.clone(),
    ))
}

#[tauri::command]
async fn checkin_all_cn(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DashboardPayload, String> {
    let payload = checkin_all_inner(&state.store, &state.http, &state.last_synced_at).await?;
    let _ = app.emit("dashboard-updated", &payload);
    Ok(payload)
}

async fn checkin_all_inner(
    store_arc: &Arc<Mutex<PersistedStore>>,
    http: &Client,
    synced_arc: &Arc<Mutex<String>>,
) -> Result<DashboardPayload, String> {
    let mut accounts_clone = {
        let guard = store_arc.lock().await;
        guard.accounts.clone()
    };

    let today = beijing_today_str();
    let now_hm = beijing_now().format("%H:%M").to_string();
    let mut new_logs = Vec::new();

    for acc in &mut accounts_clone {
        if acc.site == SiteId::Workbuddy
            && (acc.checkin_status == "ready" || acc.last_checkin_date != today)
        {
            let (status, detail, _) = perform_daily_checkin(http, acc).await;
            new_logs.push(CheckinLogEntry {
                id: Uuid::new_v4().to_string(),
                time: format!("今天 {now_hm}"),
                account: acc.name.clone(),
                status,
                detail,
            });
        }
    }

    let mut guard = store_arc.lock().await;
    guard.accounts = accounts_clone;
    for l in new_logs.into_iter().rev() {
        guard.checkin_logs.insert(0, l);
    }
    if guard.checkin_logs.len() > 40 {
        guard.checkin_logs.truncate(40);
    }
    save_store(&guard)?;
    Ok(build_dashboard_payload(&guard, synced_arc.lock().await.clone()))
}

#[tauri::command]
async fn fetch_models(state: State<'_, AppState>) -> Result<Vec<ModelItem>, String> {
    let (cn_acct, ai_acct) = {
        let guard = state.store.lock().await;
        (
            guard
                .accounts
                .iter()
                .find(|a| a.site == SiteId::Workbuddy)
                .cloned(),
            guard
                .accounts
                .iter()
                .find(|a| a.site == SiteId::WorkbuddyAi)
                .cloned(),
        )
    };

    let mut out = Vec::new();
    if let Some(cn) = cn_acct {
        out.extend(fetch_live_models(&state.http, Some(&cn), SiteId::Workbuddy).await);
    }
    if let Some(ai) = ai_acct {
        out.extend(fetch_live_models(&state.http, Some(&ai), SiteId::WorkbuddyAi).await);
    }
    Ok(out)
}

#[tauri::command]
async fn get_dsh_token_stats(
    range_days: Option<u32>,
    force_refresh: Option<bool>,
) -> Result<dsh::DshTokenSummary, String> {
    let days = range_days.unwrap_or(30);
    let force = force_refresh.unwrap_or(false);
    tokio::task::spawn_blocking(move || dsh::scan_dsh_tokens(days, force))
        .await
        .map_err(|e| format!("扫描本地 DSH 会话失败: {e}"))
}

#[tauri::command]
async fn update_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<DashboardPayload, String> {
    let mut guard = state.store.lock().await;
    guard.settings = settings;
    save_store(&guard)?;
    Ok(build_dashboard_payload(
        &guard,
        state.last_synced_at.lock().await.clone(),
    ))
}

fn spawn_background_scheduler(
    app: AppHandle,
    store_arc: Arc<Mutex<PersistedStore>>,
    http: Client,
    synced_arc: Arc<Mutex<String>>,
) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        let has_initial_accounts = !store_arc.lock().await.accounts.is_empty();
        if has_initial_accounts {
            if let Ok(payload) = refresh_all_inner(&store_arc, &http, &synced_arc).await {
                let _ = app.emit("dashboard-updated", &payload);
            }
        }

        let mut tick_count: u64 = 0;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            tick_count += 1;

            let (interval_mins, auto_checkin, checkin_time, last_checkin_date, has_accounts) = {
                let g = store_arc.lock().await;
                (
                    g.settings.refresh_interval_mins.max(1),
                    g.settings.auto_checkin,
                    g.settings.checkin_time.clone(),
                    g.last_auto_checkin_date.clone(),
                    !g.accounts.is_empty(),
                )
            };

            if has_accounts && tick_count % interval_mins == 0 {
                if let Ok(payload) = refresh_all_inner(&store_arc, &http, &synced_arc).await {
                    let _ = app.emit("dashboard-updated", &payload);
                }
            }

            if has_accounts && auto_checkin {
                let now_bj = beijing_now();
                let today = now_bj.format("%Y-%m-%d").to_string();
                let cur_hm = now_bj.format("%H:%M").to_string();
                if last_checkin_date != today && cur_hm >= checkin_time {
                    {
                        let mut g = store_arc.lock().await;
                        g.last_auto_checkin_date = today;
                    }
                    if let Ok(payload) = checkin_all_inner(&store_arc, &http, &synced_arc).await {
                        let _ = app.emit("dashboard-updated", &payload);
                    }
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_store = load_store();
    let store_arc = Arc::new(Mutex::new(initial_store));
    let http = build_http_client();
    let synced_arc = Arc::new(Mutex::new(beijing_time_str()));

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            store: store_arc.clone(),
            http: http.clone(),
            last_synced_at: synced_arc.clone(),
        })
        .setup(move |app| {
            let open_item = MenuItem::with_id(app, "open", "打开 噜噜能量屋", true, None::<&str>)?;
            let refresh_item = MenuItem::with_id(app, "refresh", "立即刷新积分", true, None::<&str>)?;
            let checkin_item = MenuItem::with_id(app, "checkin", "一键国内签到", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &refresh_item, &checkin_item, &quit_item])?;

            let tray_icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))?;

            let store_for_menu = store_arc.clone();
            let http_for_menu = http.clone();
            let synced_for_menu = synced_arc.clone();

            TrayIconBuilder::new()
                .icon(tray_icon)
                .tooltip("噜噜能量屋 · LuluMeter")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.unminimize();
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "refresh" => {
                        let app_h = app.clone();
                        let s = store_for_menu.clone();
                        let h = http_for_menu.clone();
                        let sy = synced_for_menu.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Ok(payload) = refresh_all_inner(&s, &h, &sy).await {
                                let _ = app_h.emit("dashboard-updated", &payload);
                            }
                        });
                    }
                    "checkin" => {
                        let app_h = app.clone();
                        let s = store_for_menu.clone();
                        let h = http_for_menu.clone();
                        let sy = synced_for_menu.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Ok(payload) = checkin_all_inner(&s, &h, &sy).await {
                                let _ = app_h.emit("dashboard-updated", &payload);
                            }
                        });
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.unminimize();
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                })
                .build(app)?;

            spawn_background_scheduler(
                app.handle().clone(),
                store_arc.clone(),
                http.clone(),
                synced_arc.clone(),
            );
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let hide_to_tray = tauri::async_runtime::block_on(async {
                    state.store.lock().await.settings.minimize_to_tray
                });
                if hide_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_dashboard,
            refresh_all_accounts,
            refresh_account,
            renew_account_token,
            start_oauth_login,
            poll_oauth_login,
            add_api_key_account,
            probe_desktop_login,
            import_desktop_login,
            import_auth_file,
            remove_account,
            checkin_account,
            checkin_all_cn,
            fetch_models,
            get_dsh_token_stats,
            update_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running LuluMeter Tauri application");
}
