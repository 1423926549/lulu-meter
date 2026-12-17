use crate::models::{
    AccountSecret, AccountView, AuthSource, DailyCreditPoint, PersistedStore, UsageSnapshot,
};
use chrono::{Duration as ChronoDuration, FixedOffset, Utc};
use directories::ProjectDirs;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub fn beijing_offset() -> FixedOffset {
    FixedOffset::east_opt(8 * 3600).expect("valid +08:00 offset")
}

pub fn beijing_now() -> chrono::DateTime<FixedOffset> {
    Utc::now().with_timezone(&beijing_offset())
}

pub fn beijing_today_str() -> String {
    beijing_now().format("%Y-%m-%d").to_string()
}

pub fn beijing_time_str() -> String {
    beijing_now().format("%H:%M:%S").to_string()
}

pub fn format_beijing_ms(ms: i64) -> String {
    if ms <= 0 {
        return "-".to_string();
    }
    match chrono::DateTime::from_timestamp_millis(ms) {
        Some(dt) => dt
            .with_timezone(&beijing_offset())
            .format("%Y-%m-%d %H:%M")
            .to_string(),
        None => "-".to_string(),
    }
}

pub fn store_file_path() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("com", "lulumeter", "LuluMeter") {
        proj.data_local_dir().join("store.json")
    } else {
        PathBuf::from("lulumeter-store.json")
    }
}

pub fn load_store() -> PersistedStore {
    let path = store_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(store) = serde_json::from_str::<PersistedStore>(&raw) {
            return store;
        }
    }
    PersistedStore::default()
}

pub fn save_store(store: &PersistedStore) -> Result<(), String> {
    let path = store_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create store dir failed: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(store).map_err(|e| format!("serialize store failed: {e}"))?;
    fs::write(&tmp, json).map_err(|e| format!("write temp store failed: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("rename store failed: {e}"))?;
    Ok(())
}

/// Computes non-negative credit deltas from snapshots so check-in grants (+20),
/// top-ups, and cycle resets never falsely inflate daily credit consumption.
pub fn record_usage_snapshot(
    account: &mut AccountSecret,
    today: &str,
    now_ms: i64,
    new_base_used: f64,
    new_extra_used: f64,
    new_slice_used: f64,
    new_pkg_used: HashMap<String, f64>,
) {
    let (base_delta, extra_delta, slice_delta) = match &account.last_snapshot {
        Some(prev) => {
            if prev.date == today {
                let bd = if new_base_used >= prev.base_used {
                    new_base_used - prev.base_used
                } else {
                    // Monthly cycle reset occurred mid-day
                    new_base_used
                };
                let ed = if new_extra_used >= prev.extra_used {
                    new_extra_used - prev.extra_used
                } else {
                    // Package rolled over or expired
                    0.0
                };
                let sd = if new_slice_used >= prev.slice_used {
                    new_slice_used - prev.slice_used
                } else {
                    new_slice_used
                };
                (bd, ed, sd)
            } else {
                // First snapshot of a new Beijing day: use any slice already spent today,
                // plus positive increment since yesterday's last snapshot.
                let bd = if new_base_used >= prev.base_used {
                    new_base_used - prev.base_used
                } else {
                    new_base_used
                };
                let ed = if new_extra_used >= prev.extra_used {
                    new_extra_used - prev.extra_used
                } else {
                    0.0
                };
                (bd, ed, new_slice_used.max(0.0))
            }
        }
        None => {
            // Very first snapshot ever: don't dump whole monthly cycle into today!
            // Only daily slice (which is strictly 00:00..23:59 today) can be attributed to today.
            (0.0, 0.0, new_slice_used.max(0.0))
        }
    };

    ensure_today_history_slot(&mut account.daily_history, today);
    if let Some(last) = account.daily_history.last_mut() {
        last.base = round2(last.base + base_delta.max(0.0));
        last.extra = round2(last.extra + extra_delta.max(0.0));
        last.slice = round2(last.slice + slice_delta.max(0.0));
    }
    trim_history(&mut account.daily_history, 30);

    account.last_snapshot = Some(UsageSnapshot {
        date: today.to_string(),
        base_used: new_base_used,
        extra_used: new_extra_used,
        slice_used: new_slice_used,
        package_used: new_pkg_used,
        captured_at_ms: now_ms,
    });
}

pub fn record_excluded_grant(account: &mut AccountSecret, today: &str, grant: f64) {
    if grant <= 0.0 {
        return;
    }
    ensure_today_history_slot(&mut account.daily_history, today);
    if let Some(last) = account.daily_history.last_mut() {
        last.excluded_grant = round2(last.excluded_grant + grant);
    }
}

pub fn ensure_today_history_slot(history: &mut Vec<DailyCreditPoint>, today: &str) {
    for pt in history.iter_mut() {
        if pt.date != today && pt.label == "今日" {
            pt.label = pt.date.get(5..10).unwrap_or(&pt.date).to_string();
        }
    }
    if let Some(last) = history.last_mut() {
        if last.date == today {
            last.label = "今日".to_string();
            return;
        }
    }
    history.push(DailyCreditPoint {
        date: today.to_string(),
        label: "今日".to_string(),
        base: 0.0,
        extra: 0.0,
        slice: 0.0,
        excluded_grant: 0.0,
        request_count: 0,
        model_credits: HashMap::new(),
    });
}

fn trim_history(history: &mut Vec<DailyCreditPoint>, max_days: usize) {
    if history.len() > max_days {
        let excess = history.len() - max_days;
        history.drain(0..excess);
    }
}

pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn to_account_view(a: &AccountSecret, now_ms: i64, today: &str) -> AccountView {
    let day_ms: i64 = 86_400_000;
    let access_days_left = if a.source == AuthSource::Apikey {
        999
    } else if a.expires_ms > 0 {
        ((a.expires_ms - now_ms) / day_ms).max(0)
    } else {
        0
    };
    let refresh_days_left = if a.source == AuthSource::Apikey {
        999
    } else if a.refresh_expires_ms > 0 {
        ((a.refresh_expires_ms - now_ms) / day_ms).max(0)
    } else {
        30
    };
    let runs_out_days = if a.runs_out_ms > now_ms {
        ((a.runs_out_ms - now_ms + day_ms - 1) / day_ms).max(1)
    } else {
        99
    };
    let cycle_progress_pct = if a.cycle_end_ms > a.cycle_start_ms && a.cycle_start_ms > 0 {
        let span = (a.cycle_end_ms - a.cycle_start_ms) as f64;
        let elapsed = (now_ms - a.cycle_start_ms).max(0) as f64;
        ((elapsed / span) * 100.0).clamp(0.0, 100.0)
    } else {
        50.0
    };

    let today_credits_used = a
        .daily_history
        .iter()
        .find(|p| p.date == today)
        .map(|p| round2(p.base + p.extra + p.slice))
        .unwrap_or(0.0);

    let yesterday_str = (beijing_now() - ChronoDuration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    let yesterday_credits_used = a
        .daily_history
        .iter()
        .find(|p| p.date == yesterday_str)
        .map(|p| round2(p.base + p.extra + p.slice))
        .unwrap_or(0.0);

    let mut history = a.daily_history.clone();
    for pt in history.iter_mut() {
        if pt.date == today {
            pt.label = "今日".to_string();
        }
    }

    AccountView {
        id: a.id.clone(),
        site: a.site,
        site_label: a.site.short_label().to_string(),
        name: a.name.clone(),
        enterprise: a.enterprise.clone(),
        avatar_key: a.avatar_key.clone(),
        auth_type: a.source.label().to_string(),
        health: a.health.clone(),
        health_text: a.health_text.clone(),
        is_enterprise: a.is_enterprise,
        access_days_left,
        refresh_days_left,
        base_used: round2(a.base_used),
        base_total: round2(a.base_total),
        extra_used: round2(a.extra_used),
        extra_total: round2(a.extra_total),
        outlasts: round2(a.outlasts),
        runs_out_at: a.runs_out_at.clone(),
        runs_out_days,
        runs_out_amount: round2(a.runs_out_amount),
        cycle_reset_at: a.cycle_reset_at.clone(),
        cycle_progress_pct: round2(cycle_progress_pct),
        today_credits_used,
        yesterday_credits_used,
        daily_slice_used: round2(a.daily_slice_used),
        daily_slice_total: round2(a.daily_slice_total),
        checkin_status: a.checkin_status.clone(),
        checkin_reward: a.checkin_reward.clone(),
        packages: a.packages.clone(),
        daily_history: history,
        usage_source: if a.usage_source.is_empty() {
            "snapshot".to_string()
        } else {
            a.usage_source.clone()
        },
        last_synced_ms: a.last_synced_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AccountHealth, SiteId};

    fn blank_account() -> AccountSecret {
        AccountSecret {
            id: "test-1".to_string(),
            site: SiteId::Workbuddy,
            name: "测试账号".to_string(),
            enterprise: "个人账户".to_string(),
            avatar_key: "heroChill".to_string(),
            source: AuthSource::Oauth,
            uid: "uid-1".to_string(),
            access: String::new(),
            refresh: String::new(),
            expires_ms: 0,
            refresh_expires_ms: 0,
            domain: String::new(),
            token_type: "Bearer".to_string(),
            enterprise_id: String::new(),
            is_enterprise: false,
            health: AccountHealth::Ok,
            health_text: "正常".to_string(),
            base_used: 0.0,
            base_total: 2000.0,
            extra_used: 0.0,
            extra_total: 500.0,
            outlasts: 0.0,
            runs_out_at: "-".to_string(),
            runs_out_ms: 0,
            runs_out_amount: 0.0,
            cycle_reset_at: "-".to_string(),
            cycle_start_ms: 0,
            cycle_end_ms: 0,
            daily_slice_used: 0.0,
            daily_slice_total: 0.0,
            checkin_status: "ready".to_string(),
            checkin_reward: String::new(),
            last_checkin_date: String::new(),
            packages: Vec::new(),
            last_snapshot: None,
            daily_history: Vec::new(),
            usage_source: "snapshot".to_string(),
            last_synced_ms: 0,
        }
    }

    #[test]
    fn first_snapshot_only_counts_daily_slice() {
        let mut acc = blank_account();
        record_usage_snapshot(&mut acc, "2026-12-04", 1_000, 680.0, 120.0, 5.5, HashMap::new());
        assert_eq!(acc.daily_history.len(), 1);
        assert_eq!(acc.daily_history[0].base, 0.0);
        assert_eq!(acc.daily_history[0].extra, 0.0);
        assert_eq!(acc.daily_history[0].slice, 5.5);
    }

    #[test]
    fn subsequent_snapshot_accumulates_deltas_and_ignores_checkin_grants() {
        let mut acc = blank_account();
        record_usage_snapshot(&mut acc, "2026-12-04", 1_000, 100.0, 50.0, 0.0, HashMap::new());
        // Simulate check-in adding +20 to extra_total, while user actually spent +12.5 base and +3.2 extra
        record_excluded_grant(&mut acc, "2026-12-04", 20.0);
        record_usage_snapshot(&mut acc, "2026-12-04", 2_000, 112.5, 53.2, 2.0, HashMap::new());

        let today = &acc.daily_history[0];
        assert_eq!(today.base, 12.5);
        assert_eq!(today.extra, 3.2);
        assert_eq!(today.slice, 2.0);
        assert_eq!(today.excluded_grant, 20.0);
    }

    #[test]
    fn monthly_cycle_reset_handles_drop_in_used_cleanly() {
        let mut acc = blank_account();
        record_usage_snapshot(&mut acc, "2026-12-04", 1_000, 1980.0, 50.0, 0.0, HashMap::new());
        // Monthly reset zeroes base_used and user spends 15.0 in the new cycle
        record_usage_snapshot(&mut acc, "2026-12-04", 2_000, 15.0, 50.0, 0.0, HashMap::new());
        assert_eq!(acc.daily_history[0].base, 15.0);
    }

    #[test]
    fn multi_day_rollover_creates_new_bucket() {
        let mut acc = blank_account();
        record_usage_snapshot(&mut acc, "2026-12-03", 1_000, 100.0, 10.0, 4.0, HashMap::new());
        record_usage_snapshot(&mut acc, "2026-12-04", 2_000, 120.0, 14.0, 6.0, HashMap::new());
        assert_eq!(acc.daily_history.len(), 2);
        assert_eq!(acc.daily_history[0].date, "2026-12-03");
        assert_eq!(acc.daily_history[1].date, "2026-12-04");
        assert_eq!(acc.daily_history[1].base, 20.0);
        assert_eq!(acc.daily_history[1].extra, 4.0);
        assert_eq!(acc.daily_history[1].slice, 6.0);
    }
}
