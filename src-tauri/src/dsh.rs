use crate::storage::{beijing_now, beijing_offset, format_beijing_ms};
use chrono::{Datelike, Duration as ChronoDuration, FixedOffset, NaiveDate, Timelike, Weekday};
use directories::{BaseDirs, ProjectDirs};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

const CACHE_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DshDailyTokenPoint {
    pub date: String,
    pub label: String,
    pub input_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub requests: u64,
    pub sessions: u32,
    pub cache_hit_pct: f64,
    pub peak_tokens: u64,
    pub offpeak_tokens: u64,
    pub cost_cny: f64,
    pub peak_cost_cny: f64,
    pub offpeak_cost_cny: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DshModelTokenStat {
    pub model: String,
    pub provider: String,
    pub input_tokens: u64,
    pub cache_read_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub requests: u64,
    pub cache_hit_pct: f64,
    pub cost_cny: f64,
    pub peak_cost_cny: f64,
    pub offpeak_cost_cny: f64,
    pub priced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DshProjectTokenStat {
    pub name: String,
    pub cwd: String,
    pub input_tokens: u64,
    pub cache_read_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub requests: u64,
    pub sessions: u32,
    pub cache_hit_pct: f64,
    pub cost_cny: f64,
    pub last_active: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DshRecentSession {
    pub id: String,
    pub title: String,
    pub project: String,
    pub cwd: String,
    pub model: String,
    pub total_tokens: u64,
    pub input_tokens: u64,
    pub cache_read_tokens: u64,
    pub output_tokens: u64,
    pub requests: u64,
    pub cache_hit_pct: f64,
    pub cost_cny: f64,
    pub last_active: String,
    pub last_active_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DshTokenSummary {
    pub available: bool,
    pub dsh_dir: String,
    pub scanned_files: usize,
    pub parsed_ms: u64,
    pub range_days: u32,
    pub today_tokens: u64,
    pub yesterday_tokens: u64,
    pub today_cost_cny: f64,
    pub yesterday_cost_cny: f64,
    pub total_tokens: u64,
    pub total_input_tokens: u64,
    pub total_cache_read_tokens: u64,
    pub total_output_tokens: u64,
    pub total_requests: u64,
    pub total_sessions: u32,
    pub cache_hit_pct: f64,
    pub total_cost_cny: f64,
    pub peak_cost_cny: f64,
    pub offpeak_cost_cny: f64,
    pub offpeak_saved_cny: f64,
    pub peak_tokens: u64,
    pub offpeak_tokens: u64,
    pub daily: Vec<DshDailyTokenPoint>,
    pub by_model: Vec<DshModelTokenStat>,
    pub by_project: Vec<DshProjectTokenStat>,
    pub recent_sessions: Vec<DshRecentSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CachedDayModelBucket {
    date: String,
    provider: String,
    model: String,
    input_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
    output_tokens: u64,
    total_tokens: u64,
    requests: u64,
    #[serde(default)]
    peak_tokens: u64,
    #[serde(default)]
    offpeak_tokens: u64,
    #[serde(default)]
    cost_cny: f64,
    #[serde(default)]
    peak_cost_cny: f64,
    #[serde(default)]
    offpeak_cost_cny: f64,
    #[serde(default)]
    priced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CachedSessionFile {
    modified_ms: u64,
    size: u64,
    session_id: String,
    cwd: String,
    title: String,
    created_ms: i64,
    last_active_ms: i64,
    primary_model: String,
    buckets: Vec<CachedDayModelBucket>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DshCacheStore {
    version: u32,
    files: HashMap<String, CachedSessionFile>,
}

impl Default for DshCacheStore {
    fn default() -> Self {
        Self {
            version: CACHE_SCHEMA_VERSION,
            files: HashMap::new(),
        }
    }
}

fn cache_file_path() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("com", "lulumeter", "LuluMeter") {
        proj.data_local_dir().join("dsh-cache.json")
    } else {
        PathBuf::from("lulumeter-dsh-cache.json")
    }
}

fn load_cache() -> DshCacheStore {
    let path = cache_file_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<DshCacheStore>(&raw) {
            if parsed.version == CACHE_SCHEMA_VERSION {
                return parsed;
            }
        }
    }
    DshCacheStore::default()
}

fn save_cache(cache: &DshCacheStore) {
    let path = cache_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if let Ok(json) = serde_json::to_string(cache) {
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

fn is_cn_statutory_holiday_2026(date: NaiveDate) -> bool {
    if date.year() != 2026 {
        return false;
    }
    let m = date.month();
    let d = date.day();
    matches!(
        (m, d),
        (1, 1..=3)
            | (2, 15..=23)
            | (4, 4..=6)
            | (5, 1..=5)
            | (6, 19..=21)
            | (9, 25..=27)
            | (10, 1..=7)
    )
}

/// DeepSeek peak hours in Beijing time (UTC+8):
/// Mon-Fri 09:00-12:00 and 14:00-18:00, excluding China statutory holidays & weekends.
fn is_peak_beijing_time(dt_bj: chrono::DateTime<FixedOffset>) -> bool {
    match dt_bj.weekday() {
        Weekday::Sat | Weekday::Sun => return false,
        _ => {}
    }
    if is_cn_statutory_holiday_2026(dt_bj.date_naive()) {
        return false;
    }
    let h = dt_bj.hour();
    (9..12).contains(&h) || (14..18).contains(&h)
}

/// Estimates monetary cost in CNY for a single API step based on DeepSeek's peak/off-peak rates.
/// Off-peak pricing is 50% of peak pricing. Returns `None` for non-DeepSeek models.
fn estimate_step_cost_cny(
    model: &str,
    input: u64,
    cache_read: u64,
    cache_write: u64,
    output: u64,
    is_peak: bool,
) -> Option<f64> {
    let lower = model.trim().to_ascii_lowercase();
    if !lower.contains("deepseek") {
        return None;
    }
    let (in_miss_peak, cache_hit_peak, out_peak) =
        if lower.contains("pro") || lower.contains("reasoner") || lower.contains("r1") {
            (9.0_f64, 0.30_f64, 27.0_f64)
        } else {
            (2.0_f64, 0.04_f64, 8.0_f64)
        };
    let mult = if is_peak { 1.0 } else { 0.5 };
    let uncached_in = input.saturating_add(cache_write) as f64;
    let yuan = (uncached_in * in_miss_peak
        + cache_read as f64 * cache_hit_peak
        + output as f64 * out_peak)
        / 1_000_000.0
        * mult;
    Some(yuan)
}

fn calc_cache_hit_pct(input: u64, cache_read: u64, cache_write: u64) -> f64 {
    let denom = input.saturating_add(cache_read).saturating_add(cache_write);
    if denom == 0 {
        0.0
    } else {
        round1((cache_read as f64 / denom as f64) * 100.0)
    }
}

fn u64_at(v: &Value, keys: &[&str]) -> u64 {
    for k in keys {
        if let Some(val) = v.get(*k) {
            if let Some(n) = val.as_u64() {
                return n;
            }
            if let Some(n) = val.as_i64() {
                if n > 0 {
                    return n as u64;
                }
            }
            if let Some(n) = val.as_f64() {
                if n.is_finite() && n > 0.0 {
                    return n.round() as u64;
                }
            }
        }
    }
    0
}

fn i64_at(v: &Value, keys: &[&str]) -> i64 {
    for k in keys {
        if let Some(val) = v.get(*k) {
            if let Some(n) = val.as_i64() {
                if n > 0 {
                    return n;
                }
            }
            if let Some(s) = val.as_str() {
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s.trim()) {
                    return dt.timestamp_millis();
                }
            }
        }
    }
    0
}

fn project_name_from_cwd(cwd: &str) -> String {
    let trimmed = cwd.trim().trim_end_matches(&['\\', '/'][..]);
    if trimmed.is_empty() {
        return "未知工作区".to_string();
    }
    trimmed
        .rsplit(&['\\', '/'][..])
        .find(|s| !s.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

fn fallback_cwd_from_session_path(file_path: &Path) -> String {
    file_path
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string()
}

fn extract_model_from_stream(data: &Value) -> Option<(String, String)> {
    let stream = data.get("stream").and_then(|v| v.as_array())?;
    for entry in stream.iter().rev() {
        let chunk = entry.get("chunk").unwrap_or(entry);
        let is_finish = chunk.get("type").and_then(|v| v.as_str()) == Some("finish");
        if !is_finish {
            continue;
        }
        if let Some(resp) = chunk
            .get("replayState")
            .and_then(|r| r.get("response"))
        {
            let model = resp
                .get("model")
                .or_else(|| resp.get("responseModel"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("");
            let provider = resp
                .get("provider")
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("");
            if !model.is_empty() {
                return Some((model.to_string(), provider.to_string()));
            }
        }
    }
    None
}

fn should_inspect_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() || !trimmed.contains("\"type\"") {
        return false;
    }
    trimmed.contains("assistant/message")
        || trimmed.contains("\"session\"")
        || trimmed.contains("session/title")
        || trimmed.contains("request/header")
}

fn parse_zstd_session_reader<R: Read>(
    reader: R,
    fallback_id: &str,
    fallback_cwd: &str,
    fallback_ms: i64,
) -> Result<CachedSessionFile, String> {
    let decoder = zstd::stream::read::Decoder::new(BufReader::new(reader))
        .map_err(|e| format!("init zstd decoder failed: {e}"))?;
    let mut buf_reader = BufReader::new(decoder);

    let mut session_id = fallback_id.to_string();
    let mut cwd = fallback_cwd.to_string();
    let mut title = String::new();
    let mut created_ms: i64 = 0;
    let mut last_active_ms: i64 = fallback_ms;
    let mut current_model = String::new();
    let mut current_provider = String::new();

    let mut buckets_map: HashMap<(String, String, String), CachedDayModelBucket> = HashMap::new();
    let mut model_totals: HashMap<String, u64> = HashMap::new();

    let mut line = String::new();
    loop {
        line.clear();
        let bytes = match buf_reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        if bytes == 0 || !should_inspect_line(&line) {
            continue;
        }
        let Ok(obj) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let ev_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match ev_type {
            "session" => {
                if let Some(id) = obj.get("id").and_then(|v| v.as_str()) {
                    if !id.trim().is_empty() {
                        session_id = id.trim().to_string();
                    }
                }
                if let Some(c) = obj.get("cwd").and_then(|v| v.as_str()) {
                    if !c.trim().is_empty() {
                        cwd = c.trim().to_string();
                    }
                }
                let ts = i64_at(&obj, &["createdAt", "time"]);
                if ts > 0 {
                    created_ms = ts;
                    if ts > last_active_ms {
                        last_active_ms = ts;
                    }
                }
            }
            "session/title" => {
                if let Some(t) = obj
                    .get("data")
                    .and_then(|d| d.get("title"))
                    .and_then(|v| v.as_str())
                {
                    let trimmed: String = t.trim().chars().take(80).collect();
                    if !trimmed.is_empty() {
                        title = trimmed;
                    }
                }
            }
            "request/header" => {
                if let Some(header) = obj.get("data").and_then(|d| d.get("header")) {
                    let cfg = header.get("config").unwrap_or(header);
                    if let Some(m) = cfg
                        .get("model")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                    {
                        current_model = m.to_string();
                    }
                    if let Some(p) = cfg
                        .get("provider")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                    {
                        current_provider = p.to_string();
                    }
                }
            }
            "assistant/message" => {
                let data = obj.get("data").unwrap_or(&Value::Null);
                let usage = data
                    .get("usage")
                    .or_else(|| obj.get("usage"))
                    .unwrap_or(&Value::Null);
                if usage.is_null() {
                    continue;
                }

                let input = u64_at(usage, &["inputTokens", "promptTokens", "input_tokens"]);
                let cache_read = u64_at(
                    usage,
                    &["cacheReadTokens", "cache_read_input_tokens", "cachedTokens"],
                );
                let cache_write =
                    u64_at(usage, &["cacheWriteTokens", "cache_creation_input_tokens"]);
                let output = u64_at(
                    usage,
                    &["outputTokens", "completionTokens", "output_tokens"],
                );
                let mut total = u64_at(usage, &["totalTokens", "total_tokens"]);
                if total == 0 {
                    total = input + cache_read + cache_write + output;
                }
                if total == 0 && input == 0 && output == 0 && cache_read == 0 {
                    continue;
                }

                let (model, provider) = if let Some((m, p)) = extract_model_from_stream(data) {
                    (
                        m,
                        if p.is_empty() {
                            if current_provider.is_empty() {
                                "unknown".to_string()
                            } else {
                                current_provider.clone()
                            }
                        } else {
                            p
                        },
                    )
                } else {
                    let m = data
                        .get("model")
                        .or_else(|| obj.get("model"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .or_else(|| {
                            if current_model.is_empty() {
                                None
                            } else {
                                Some(current_model.clone())
                            }
                        })
                        .unwrap_or_else(|| "unknown".to_string());
                    let p = data
                        .get("provider")
                        .or_else(|| obj.get("provider"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .or_else(|| {
                            if current_provider.is_empty() {
                                None
                            } else {
                                Some(current_provider.clone())
                            }
                        })
                        .unwrap_or_else(|| "unknown".to_string());
                    (m, p)
                };

                let msg_ms = i64_at(&obj, &["time", "createdAt", "ts"]);
                let eff_ms = if msg_ms > 0 {
                    msg_ms
                } else if created_ms > 0 {
                    created_ms
                } else {
                    fallback_ms
                };
                if eff_ms > last_active_ms {
                    last_active_ms = eff_ms;
                }

                let dt_bj = chrono::DateTime::from_timestamp_millis(eff_ms)
                    .map(|dt| dt.with_timezone(&beijing_offset()))
                    .unwrap_or_else(beijing_now);
                let date_str = dt_bj.format("%Y-%m-%d").to_string();
                let is_peak = is_peak_beijing_time(dt_bj);
                let step_cost = estimate_step_cost_cny(&model, input, cache_read, cache_write, output, is_peak);

                let key = (date_str.clone(), provider.clone(), model.clone());
                let entry = buckets_map
                    .entry(key)
                    .or_insert_with(|| CachedDayModelBucket {
                        date: date_str,
                        provider,
                        model: model.clone(),
                        ..Default::default()
                    });
                entry.input_tokens = entry.input_tokens.saturating_add(input);
                entry.cache_read_tokens = entry.cache_read_tokens.saturating_add(cache_read);
                entry.cache_write_tokens = entry.cache_write_tokens.saturating_add(cache_write);
                entry.output_tokens = entry.output_tokens.saturating_add(output);
                entry.total_tokens = entry.total_tokens.saturating_add(total);
                entry.requests = entry.requests.saturating_add(1);
                if is_peak {
                    entry.peak_tokens = entry.peak_tokens.saturating_add(total);
                } else {
                    entry.offpeak_tokens = entry.offpeak_tokens.saturating_add(total);
                }
                if let Some(c) = step_cost {
                    entry.priced = true;
                    entry.cost_cny += c;
                    if is_peak {
                        entry.peak_cost_cny += c;
                    } else {
                        entry.offpeak_cost_cny += c;
                    }
                }

                *model_totals.entry(model).or_insert(0) += total;
            }
            _ => {}
        }
    }

    let primary_model = model_totals
        .into_iter()
        .max_by_key(|(_, tot)| *tot)
        .map(|(m, _)| m)
        .or_else(|| {
            if current_model.is_empty() {
                None
            } else {
                Some(current_model)
            }
        })
        .unwrap_or_else(|| "unknown".to_string());

    let mut buckets: Vec<CachedDayModelBucket> = buckets_map.into_values().collect();
    buckets.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.model.cmp(&b.model)));

    Ok(CachedSessionFile {
        modified_ms: 0,
        size: 0,
        session_id,
        cwd,
        title,
        created_ms,
        last_active_ms,
        primary_model,
        buckets,
    })
}

fn collect_zstd_session_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_zstd_session_files(&path, out);
        } else if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if name.ends_with(".jsonl.zstd") {
                out.push(path);
            }
        }
    }
}

pub fn scan_dsh_tokens(range_days: u32, force_refresh: bool) -> DshTokenSummary {
    let started = Instant::now();
    let Some(base_dirs) = BaseDirs::new() else {
        return DshTokenSummary {
            range_days,
            ..Default::default()
        };
    };

    let dsh_dir = base_dirs.home_dir().join(".dsh");
    let sessions_dir = dsh_dir.join("sessions");
    let dsh_dir_str = dsh_dir.to_string_lossy().to_string();

    if !sessions_dir.exists() {
        return DshTokenSummary {
            available: false,
            dsh_dir: dsh_dir_str,
            range_days,
            parsed_ms: started.elapsed().as_millis() as u64,
            ..Default::default()
        };
    }

    let mut files = Vec::new();
    collect_zstd_session_files(&sessions_dir, &mut files);
    let scanned_files = files.len();

    let mut cache = if force_refresh {
        DshCacheStore::default()
    } else {
        load_cache()
    };
    let mut cache_dirty = force_refresh;
    let mut active_paths: HashSet<String> = HashSet::with_capacity(files.len());
    let mut parsed_sessions: Vec<CachedSessionFile> = Vec::with_capacity(files.len());

    for path in &files {
        let key = path.to_string_lossy().to_string();
        active_paths.insert(key.clone());

        let Ok(meta) = fs::metadata(path) else {
            continue;
        };
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let size = meta.len();

        if let Some(cached) = cache.files.get(&key) {
            if cached.modified_ms == modified_ms && cached.size == size {
                parsed_sessions.push(cached.clone());
                continue;
            }
        }

        let fallback_id = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("session")
            .to_string();
        let fallback_cwd = fallback_cwd_from_session_path(path);
        let fallback_ms = modified_ms as i64;

        if let Ok(file) = File::open(path) {
            if let Ok(mut parsed) =
                parse_zstd_session_reader(file, &fallback_id, &fallback_cwd, fallback_ms)
            {
                parsed.modified_ms = modified_ms;
                parsed.size = size;
                cache.files.insert(key, parsed.clone());
                parsed_sessions.push(parsed);
                cache_dirty = true;
            }
        }
    }

    let before_len = cache.files.len();
    cache.files.retain(|k, _| active_paths.contains(k));
    if cache.files.len() != before_len {
        cache_dirty = true;
    }
    if cache_dirty {
        save_cache(&cache);
    }

    let today_bj = beijing_now().date_naive();
    let today_str = today_bj.format("%Y-%m-%d").to_string();
    let yesterday_str = (today_bj - ChronoDuration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    let cutoff_str = if range_days > 0 {
        Some(
            (today_bj - ChronoDuration::days((range_days as i64) - 1))
                .format("%Y-%m-%d")
                .to_string(),
        )
    } else {
        None
    };

    let mut today_tokens: u64 = 0;
    let mut yesterday_tokens: u64 = 0;
    let mut today_cost_cny: f64 = 0.0;
    let mut yesterday_cost_cny: f64 = 0.0;

    let mut total_tokens: u64 = 0;
    let mut total_input_tokens: u64 = 0;
    let mut total_cache_read_tokens: u64 = 0;
    let mut total_cache_write_tokens: u64 = 0;
    let mut total_output_tokens: u64 = 0;
    let mut total_requests: u64 = 0;
    let mut total_cost_cny: f64 = 0.0;
    let mut peak_cost_cny: f64 = 0.0;
    let mut offpeak_cost_cny: f64 = 0.0;
    let mut peak_tokens: u64 = 0;
    let mut offpeak_tokens: u64 = 0;
    let mut active_sessions_in_range: u32 = 0;

    #[derive(Default)]
    struct ModelAcc {
        inp: u64,
        cr: u64,
        cw: u64,
        out: u64,
        tot: u64,
        req: u64,
        cost: f64,
        peak_cost: f64,
        offpeak_cost: f64,
        priced: bool,
    }
    #[derive(Default)]
    struct ProjectAcc {
        inp: u64,
        cr: u64,
        cw: u64,
        out: u64,
        tot: u64,
        req: u64,
        cost: f64,
        sess_set: HashSet<String>,
        last_ms: i64,
    }

    let mut daily_acc: HashMap<String, DshDailyTokenPoint> = HashMap::new();
    let mut daily_sessions: HashMap<String, HashSet<String>> = HashMap::new();
    let mut model_acc: HashMap<(String, String), ModelAcc> = HashMap::new();
    let mut project_acc: HashMap<String, ProjectAcc> = HashMap::new();
    let mut recent_sessions: Vec<DshRecentSession> = Vec::new();
    let mut earliest_active_date: Option<NaiveDate> = None;

    for sess in &parsed_sessions {
        let mut sess_total: u64 = 0;
        let mut sess_input: u64 = 0;
        let mut sess_cache_read: u64 = 0;
        let mut sess_cache_write: u64 = 0;
        let mut sess_output: u64 = 0;
        let mut sess_requests: u64 = 0;
        let mut sess_cost: f64 = 0.0;
        let mut sess_models: HashMap<String, u64> = HashMap::new();

        for b in &sess.buckets {
            if b.date == today_str {
                today_tokens = today_tokens.saturating_add(b.total_tokens);
                today_cost_cny += b.cost_cny;
            } else if b.date == yesterday_str {
                yesterday_tokens = yesterday_tokens.saturating_add(b.total_tokens);
                yesterday_cost_cny += b.cost_cny;
            }

            if let Some(ref cutoff) = cutoff_str {
                if &b.date < cutoff || b.date > today_str {
                    continue;
                }
            }

            if let Ok(d) = NaiveDate::parse_from_str(&b.date, "%Y-%m-%d") {
                earliest_active_date = Some(match earliest_active_date {
                    Some(prev) => prev.min(d),
                    None => d,
                });
            }

            total_input_tokens = total_input_tokens.saturating_add(b.input_tokens);
            total_cache_read_tokens = total_cache_read_tokens.saturating_add(b.cache_read_tokens);
            total_cache_write_tokens =
                total_cache_write_tokens.saturating_add(b.cache_write_tokens);
            total_output_tokens = total_output_tokens.saturating_add(b.output_tokens);
            total_tokens = total_tokens.saturating_add(b.total_tokens);
            total_requests = total_requests.saturating_add(b.requests);
            peak_tokens = peak_tokens.saturating_add(b.peak_tokens);
            offpeak_tokens = offpeak_tokens.saturating_add(b.offpeak_tokens);
            total_cost_cny += b.cost_cny;
            peak_cost_cny += b.peak_cost_cny;
            offpeak_cost_cny += b.offpeak_cost_cny;

            sess_input = sess_input.saturating_add(b.input_tokens);
            sess_cache_read = sess_cache_read.saturating_add(b.cache_read_tokens);
            sess_cache_write = sess_cache_write.saturating_add(b.cache_write_tokens);
            sess_output = sess_output.saturating_add(b.output_tokens);
            sess_total = sess_total.saturating_add(b.total_tokens);
            sess_requests = sess_requests.saturating_add(b.requests);
            sess_cost += b.cost_cny;
            *sess_models.entry(b.model.clone()).or_insert(0) += b.total_tokens;

            let d_entry = daily_acc
                .entry(b.date.clone())
                .or_insert_with(|| DshDailyTokenPoint {
                    date: b.date.clone(),
                    label: if b.date == today_str {
                        "今日".to_string()
                    } else {
                        b.date.get(5..10).unwrap_or(&b.date).to_string()
                    },
                    ..Default::default()
                });
            d_entry.input_tokens = d_entry.input_tokens.saturating_add(b.input_tokens);
            d_entry.cache_read_tokens = d_entry
                .cache_read_tokens
                .saturating_add(b.cache_read_tokens);
            d_entry.cache_write_tokens = d_entry
                .cache_write_tokens
                .saturating_add(b.cache_write_tokens);
            d_entry.output_tokens = d_entry.output_tokens.saturating_add(b.output_tokens);
            d_entry.total_tokens = d_entry.total_tokens.saturating_add(b.total_tokens);
            d_entry.requests = d_entry.requests.saturating_add(b.requests);
            d_entry.peak_tokens = d_entry.peak_tokens.saturating_add(b.peak_tokens);
            d_entry.offpeak_tokens = d_entry.offpeak_tokens.saturating_add(b.offpeak_tokens);
            d_entry.cost_cny += b.cost_cny;
            d_entry.peak_cost_cny += b.peak_cost_cny;
            d_entry.offpeak_cost_cny += b.offpeak_cost_cny;
            daily_sessions
                .entry(b.date.clone())
                .or_default()
                .insert(sess.session_id.clone());

            let m_entry = model_acc
                .entry((b.model.clone(), b.provider.clone()))
                .or_default();
            m_entry.inp = m_entry.inp.saturating_add(b.input_tokens);
            m_entry.cr = m_entry.cr.saturating_add(b.cache_read_tokens);
            m_entry.cw = m_entry.cw.saturating_add(b.cache_write_tokens);
            m_entry.out = m_entry.out.saturating_add(b.output_tokens);
            m_entry.tot = m_entry.tot.saturating_add(b.total_tokens);
            m_entry.req = m_entry.req.saturating_add(b.requests);
            m_entry.cost += b.cost_cny;
            m_entry.peak_cost += b.peak_cost_cny;
            m_entry.offpeak_cost += b.offpeak_cost_cny;
            m_entry.priced = m_entry.priced || b.priced;

            let p_entry = project_acc.entry(sess.cwd.clone()).or_default();
            p_entry.inp = p_entry.inp.saturating_add(b.input_tokens);
            p_entry.cr = p_entry.cr.saturating_add(b.cache_read_tokens);
            p_entry.cw = p_entry.cw.saturating_add(b.cache_write_tokens);
            p_entry.out = p_entry.out.saturating_add(b.output_tokens);
            p_entry.tot = p_entry.tot.saturating_add(b.total_tokens);
            p_entry.req = p_entry.req.saturating_add(b.requests);
            p_entry.cost += b.cost_cny;
            p_entry.sess_set.insert(sess.session_id.clone());
            if sess.last_active_ms > p_entry.last_ms {
                p_entry.last_ms = sess.last_active_ms;
            }
        }

        if sess_total > 0 || sess_requests > 0 {
            active_sessions_in_range += 1;
            let model = sess_models
                .into_iter()
                .max_by_key(|(_, tot)| *tot)
                .map(|(m, _)| m)
                .unwrap_or_else(|| sess.primary_model.clone());
            let title = if sess.title.is_empty() {
                format!("会话 {}", sess.session_id.chars().take(16).collect::<String>())
            } else {
                sess.title.clone()
            };
            recent_sessions.push(DshRecentSession {
                id: sess.session_id.clone(),
                title,
                project: project_name_from_cwd(&sess.cwd),
                cwd: sess.cwd.clone(),
                model,
                total_tokens: sess_total,
                input_tokens: sess_input,
                cache_read_tokens: sess_cache_read,
                output_tokens: sess_output,
                requests: sess_requests,
                cache_hit_pct: calc_cache_hit_pct(sess_input, sess_cache_read, sess_cache_write),
                cost_cny: round4(sess_cost),
                last_active: format_beijing_ms(sess.last_active_ms),
                last_active_ms: sess.last_active_ms,
            });
        }
    }

    let mut finalize_day = |date: String, default_label: String| -> DshDailyTokenPoint {
        let mut pt = daily_acc.remove(&date).unwrap_or_else(|| DshDailyTokenPoint {
            date: date.clone(),
            label: default_label,
            ..Default::default()
        });
        pt.sessions = daily_sessions
            .get(&date)
            .map(|s| s.len() as u32)
            .unwrap_or(0);
        pt.cache_hit_pct = calc_cache_hit_pct(
            pt.input_tokens,
            pt.cache_read_tokens,
            pt.cache_write_tokens,
        );
        pt.cost_cny = round4(pt.cost_cny);
        pt.peak_cost_cny = round4(pt.peak_cost_cny);
        pt.offpeak_cost_cny = round4(pt.offpeak_cost_cny);
        pt
    };

    let daily: Vec<DshDailyTokenPoint> = if range_days > 0 {
        (0..range_days)
            .rev()
            .map(|offset| {
                let d = today_bj - ChronoDuration::days(offset as i64);
                let date = d.format("%Y-%m-%d").to_string();
                let lbl = if d == today_bj {
                    "今日".to_string()
                } else {
                    d.format("%m-%d").to_string()
                };
                finalize_day(date, lbl)
            })
            .collect()
    } else if let Some(earliest) = earliest_active_date {
        let span = (today_bj - earliest).num_days().clamp(0, 730);
        let start = today_bj - ChronoDuration::days(span);
        (0..=span)
            .map(|offset| {
                let d = start + ChronoDuration::days(offset);
                let date = d.format("%Y-%m-%d").to_string();
                let lbl = if d == today_bj {
                    "今日".to_string()
                } else {
                    d.format("%m-%d").to_string()
                };
                finalize_day(date, lbl)
            })
            .collect()
    } else {
        Vec::new()
    };

    let mut by_model: Vec<DshModelTokenStat> = model_acc
        .into_iter()
        .map(|((model, provider), m)| DshModelTokenStat {
            model,
            provider,
            input_tokens: m.inp,
            cache_read_tokens: m.cr,
            output_tokens: m.out,
            total_tokens: m.tot,
            requests: m.req,
            cache_hit_pct: calc_cache_hit_pct(m.inp, m.cr, m.cw),
            cost_cny: round4(m.cost),
            peak_cost_cny: round4(m.peak_cost),
            offpeak_cost_cny: round4(m.offpeak_cost),
            priced: m.priced,
        })
        .collect();
    by_model.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens));

    let mut by_project: Vec<DshProjectTokenStat> = project_acc
        .into_iter()
        .map(|(cwd, p)| DshProjectTokenStat {
            name: project_name_from_cwd(&cwd),
            cwd,
            input_tokens: p.inp,
            cache_read_tokens: p.cr,
            output_tokens: p.out,
            total_tokens: p.tot,
            requests: p.req,
            sessions: p.sess_set.len() as u32,
            cache_hit_pct: calc_cache_hit_pct(p.inp, p.cr, p.cw),
            cost_cny: round4(p.cost),
            last_active: format_beijing_ms(p.last_ms),
        })
        .collect();
    by_project.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens));

    recent_sessions.sort_by(|a, b| b.last_active_ms.cmp(&a.last_active_ms));
    recent_sessions.truncate(20);

    DshTokenSummary {
        available: true,
        dsh_dir: dsh_dir_str,
        scanned_files,
        parsed_ms: started.elapsed().as_millis() as u64,
        range_days,
        today_tokens,
        yesterday_tokens,
        today_cost_cny: round4(today_cost_cny),
        yesterday_cost_cny: round4(yesterday_cost_cny),
        total_tokens,
        total_input_tokens,
        total_cache_read_tokens,
        total_output_tokens,
        total_requests,
        total_sessions: active_sessions_in_range,
        cache_hit_pct: calc_cache_hit_pct(
            total_input_tokens,
            total_cache_read_tokens,
            total_cache_write_tokens,
        ),
        total_cost_cny: round4(total_cost_cny),
        peak_cost_cny: round4(peak_cost_cny),
        offpeak_cost_cny: round4(offpeak_cost_cny),
        offpeak_saved_cny: round4(offpeak_cost_cny),
        peak_tokens,
        offpeak_tokens,
        daily,
        by_model,
        by_project,
        recent_sessions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;

    fn compress_frame(text: &str) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = zstd::stream::write::Encoder::new(&mut out, 1).unwrap();
        enc.write_all(text.as_bytes()).unwrap();
        enc.finish().unwrap();
        out
    }

    #[test]
    fn parses_multiframe_zstd_session_and_extracts_model_and_usage() {
        let f1 = compress_frame(&format!(
            "{}\n",
            json!({
                "type": "session",
                "version": 4,
                "id": "session-abc-123",
                "createdAt": 1796262900000_i64,
                "cwd": "D:\\work\\szkingdom\\guotai"
            })
        ));
        let f2 = compress_frame(&format!(
            "{}\n{}\n",
            json!({
                "type": "session/title",
                "seq": 2,
                "time": 1796262910000_i64,
                "data": { "title": "测试多帧 Token 统计" }
            }),
            json!({
                "type": "assistant/message",
                "seq": 3,
                "time": 1796262972398_i64,
                "data": {
                    "usage": {
                        "inputTokens": 6839,
                        "outputTokens": 280,
                        "totalTokens": 13391,
                        "cacheReadTokens": 6272
                    },
                    "stream": [
                        {
                            "type": "chunk",
                            "chunk": {
                                "type": "finish",
                                "replayState": {
                                    "response": {
                                        "provider": "magpie",
                                        "model": "auto/deepseek-v4.1-flash"
                                    }
                                }
                            }
                        }
                    ]
                }
            })
        ));
        let f3 = compress_frame(&format!(
            "{}\n",
            json!({
                "type": "assistant/message",
                "seq": 4,
                "time": 1796262977342_i64,
                "data": {
                    "usage": {
                        "inputTokens": 4694,
                        "outputTokens": 446,
                        "totalTokens": 14356,
                        "cacheReadTokens": 9216
                    },
                    "stream": [
                        {
                            "type": "chunk",
                            "chunk": {
                                "type": "finish",
                                "replayState": {
                                    "response": {
                                        "provider": "magpie",
                                        "model": "auto/deepseek-v4.1-flash"
                                    }
                                }
                            }
                        }
                    ]
                }
            })
        ));

        let mut combined = Vec::new();
        combined.extend(f1);
        combined.extend(f2);
        combined.extend(f3);

        let parsed = parse_zstd_session_reader(&combined[..], "fallback", "", 0).unwrap();
        assert_eq!(parsed.session_id, "session-abc-123");
        assert_eq!(parsed.cwd, "D:\\work\\szkingdom\\guotai");
        assert_eq!(parsed.title, "测试多帧 Token 统计");
        assert_eq!(parsed.primary_model, "auto/deepseek-v4.1-flash");
        assert_eq!(parsed.buckets.len(), 1);
        let b = &parsed.buckets[0];
        assert_eq!(b.provider, "magpie");
        assert_eq!(b.model, "auto/deepseek-v4.1-flash");
        assert_eq!(b.input_tokens, 6839 + 4694);
        assert_eq!(b.cache_read_tokens, 6272 + 9216);
        assert_eq!(b.output_tokens, 280 + 446);
        assert_eq!(b.total_tokens, 13391 + 14356);
        assert_eq!(b.requests, 2);
        assert!(b.priced);
        assert!(b.cost_cny > 0.0);
    }

    #[test]
    fn peak_offpeak_classification_beijing_time() {
        use chrono::TimeZone;
        let bj = beijing_offset();
        // 2026-12-03 is Thursday
        assert!(is_peak_beijing_time(bj.with_ymd_and_hms(2026, 12, 3, 10, 30, 0).unwrap()));
        assert!(is_peak_beijing_time(bj.with_ymd_and_hms(2026, 12, 3, 15, 0, 0).unwrap()));
        assert!(!is_peak_beijing_time(bj.with_ymd_and_hms(2026, 12, 3, 8, 30, 0).unwrap()));
        assert!(!is_peak_beijing_time(bj.with_ymd_and_hms(2026, 12, 3, 12, 30, 0).unwrap()));
        assert!(!is_peak_beijing_time(bj.with_ymd_and_hms(2026, 12, 3, 20, 0, 0).unwrap()));
        // 2026-12-05 is Saturday
        assert!(!is_peak_beijing_time(bj.with_ymd_and_hms(2026, 12, 5, 10, 30, 0).unwrap()));
        // 2026-10-01 is National Day holiday (Thursday)
        assert!(!is_peak_beijing_time(bj.with_ymd_and_hms(2026, 10, 1, 10, 30, 0).unwrap()));
    }

    #[test]
    fn estimates_deepseek_flash_and_pro_peak_offpeak_costs() {
        let flash_peak = estimate_step_cost_cny("auto/deepseek-v4.1-flash", 1_000_000, 1_000_000, 0, 1_000_000, true).unwrap();
        assert!((flash_peak - 10.04).abs() < 1e-9);
        let flash_off = estimate_step_cost_cny("deepseek-flash", 1_000_000, 1_000_000, 0, 1_000_000, false).unwrap();
        assert!((flash_off - 5.02).abs() < 1e-9);

        let pro_peak = estimate_step_cost_cny("deepseek-v4-pro", 1_000_000, 1_000_000, 0, 1_000_000, true).unwrap();
        assert!((pro_peak - 36.30).abs() < 1e-9);
        let pro_off = estimate_step_cost_cny("deepseek-v4-pro", 1_000_000, 1_000_000, 0, 1_000_000, false).unwrap();
        assert!((pro_off - 18.15).abs() < 1e-9);

        assert!(estimate_step_cost_cny("trae-cn/glm-5.3-flash", 10_000, 0, 0, 1_000, true).is_none());
    }
}
