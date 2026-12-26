//! Token 消耗聚合模块：扫描会话记录与后台任务用量日志，按时间范围、模型、用途和日期汇总。

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenCounts {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub reasoning: u64,
    pub total: u64,
    pub calls: u64,
}

impl TokenCounts {
    pub fn add(&mut self, other: &Self) {
        self.input += other.input;
        self.output += other.output;
        self.cache_read += other.cache_read;
        self.cache_write += other.cache_write;
        self.reasoning += other.reasoning;
        self.total += other.total;
        self.calls += other.calls;
    }

    pub fn cache_hit_ratio(&self) -> f32 {
        let prompt_total = self.input + self.cache_read + self.cache_write;
        if prompt_total == 0 {
            0.0
        } else {
            self.cache_read as f32 / prompt_total as f32
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsageCategory {
    Chat,
    Compaction,
    Orchestration,
    MemoryExtract,
    MemoryDream,
    Title,
    Evolution,
}

impl UsageCategory {
    pub const ALL: [Self; 7] = [
        Self::Chat,
        Self::Compaction,
        Self::Orchestration,
        Self::MemoryExtract,
        Self::MemoryDream,
        Self::Title,
        Self::Evolution,
    ];

    pub fn from_kind(kind: &str) -> Self {
        match kind {
            "memory_extract" => Self::MemoryExtract,
            "memory_dream" => Self::MemoryDream,
            "title" => Self::Title,
            "compaction" => Self::Compaction,
            "orchestration" | "subagent" => Self::Orchestration,
            "evolution" => Self::Evolution,
            _ => Self::Chat,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Chat => "主对话与编程",
            Self::Compaction => "上下文压缩",
            Self::Orchestration => "子代理与任务编排",
            Self::MemoryExtract => "后台记忆提炼",
            Self::MemoryDream => "记忆整理去重 (Dream)",
            Self::Title => "会话标题生成",
            Self::Evolution => "经验提炼",
        }
    }

    pub fn is_background(self) -> bool {
        !matches!(self, Self::Chat)
    }

    /// 仅依赖 `usage/background.jsonl` 实时采集、旧历史会话中原本未落盘的类别。
    pub fn is_realtime_log_only(self) -> bool {
        matches!(
            self,
            Self::MemoryExtract | Self::MemoryDream | Self::Title | Self::Evolution
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsageRange {
    Days7,
    #[default]
    Days30,
    All,
}

impl UsageRange {
    pub fn code(self) -> &'static str {
        match self {
            Self::Days7 => "7d",
            Self::Days30 => "30d",
            Self::All => "all",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "7d" => Self::Days7,
            "all" => Self::All,
            _ => Self::Days30,
        }
    }

    fn chart_days(self) -> usize {
        match self {
            Self::Days7 => 7,
            Self::Days30 => 14,
            Self::All => 14,
        }
    }

    fn cutoff_day(self, today_day: i64) -> Option<i64> {
        match self {
            Self::Days7 => Some(today_day - 6),
            Self::Days30 => Some(today_day - 29),
            Self::All => None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUsage {
    pub provider: String,
    pub model: String,
    pub counts: TokenCounts,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUsage {
    pub date: String,
    pub short_label: String,
    pub input: u64,
    pub chat_input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub reasoning: u64,
    pub background: u64,
    pub total: u64,
    pub calls: u64,
    pub by_category: Vec<(UsageCategory, TokenCounts)>,
    pub by_model: Vec<ModelUsage>,
}

impl DailyUsage {
    pub fn cache_hit_ratio(&self) -> f32 {
        let prompt_total = self.input + self.cache_read + self.cache_write;
        if prompt_total == 0 {
            0.0
        } else {
            self.cache_read as f32 / prompt_total as f32
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageReport {
    pub totals: TokenCounts,
    pub background_totals: TokenCounts,
    pub by_model: Vec<ModelUsage>,
    pub by_category: Vec<(UsageCategory, TokenCounts)>,
    pub daily: Vec<DailyUsage>,
    pub session_files: usize,
    pub background_log_entries: usize,
}

const CACHE_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct BucketRecord {
    /// 30 分钟粒度的时间槽（`epoch_secs / 1800`），兼顾全时区精确分日与极致压缩体积。
    slot_30m: Option<i64>,
    category: UsageCategory,
    provider: String,
    model: String,
    counts: TokenCounts,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CachedSessionFile {
    len: u64,
    mtime_ms: u64,
    buckets: Vec<BucketRecord>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct PersistentCache {
    version: u32,
    files: HashMap<String, CachedSessionFile>,
}

static MEM_CACHE: OnceLock<Mutex<HashMap<String, PersistentCache>>> = OnceLock::new();

/// 扫描默认数据目录下的全部会话与后台日志并汇总 Token 消耗（带增量文件缓存）。
#[allow(dead_code)]
pub fn scan(range: UsageRange) -> Result<UsageReport, String> {
    let agent_dir = crate::data_dir::agent_dir()?;
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    Ok(scan_dir_cached(&agent_dir, range, now_secs, true))
}

pub fn scan_dir(agent_dir: &Path, range: UsageRange, now_secs: i64) -> UsageReport {
    scan_dir_cached(agent_dir, range, now_secs, false)
}

fn scan_dir_cached(
    agent_dir: &Path,
    range: UsageRange,
    now_secs: i64,
    persist_cache: bool,
) -> UsageReport {
    let tz_offset = local_offset_secs(now_secs);
    let today_day = (now_secs + tz_offset).div_euclid(86_400);
    let cutoff = range.cutoff_day(today_day);

    let sessions_root = agent_dir.join("sessions");
    let mut session_paths = Vec::new();
    collect_jsonl_files(&sessions_root, &mut session_paths);

    let cache_key = agent_dir.to_string_lossy().into_owned();
    let cache_path = agent_dir.join("usage").join("scan-cache-v1.json");
    let mut cache = if persist_cache {
        load_cache(&cache_key, &cache_path)
    } else {
        PersistentCache {
            version: CACHE_VERSION,
            files: HashMap::new(),
        }
    };

    let mut acc = Accumulator::new(cutoff, tz_offset);
    let mut live_keys = HashMap::with_capacity(session_paths.len());
    let mut dirty = false;

    for (path, is_orchestration) in session_paths {
        acc.session_files += 1;
        let rel = path
            .strip_prefix(&sessions_root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        live_keys.insert(rel.clone(), ());

        let stamp = file_stamp(&path);
        let reused = match (stamp, cache.files.get(&rel)) {
            (Some((len, mtime_ms)), Some(cached))
                if cached.len == len && cached.mtime_ms == mtime_ms =>
            {
                Some(&cached.buckets)
            }
            _ => None,
        };

        if let Some(buckets) = reused {
            for b in buckets {
                acc.record(
                    b.slot_30m.map(|s| s * 1_800),
                    b.category,
                    &b.provider,
                    &b.model,
                    b.counts,
                );
            }
            continue;
        }

        let buckets = parse_session_file_buckets(&path, is_orchestration);
        for b in &buckets {
            acc.record(
                b.slot_30m.map(|s| s * 1_800),
                b.category,
                &b.provider,
                &b.model,
                b.counts,
            );
        }
        if let Some((len, mtime_ms)) = stamp {
            cache.files.insert(
                rel,
                CachedSessionFile {
                    len,
                    mtime_ms,
                    buckets,
                },
            );
            dirty = true;
        }
    }

    let before_len = cache.files.len();
    cache.files.retain(|k, _| live_keys.contains_key(k));
    if cache.files.len() != before_len {
        dirty = true;
    }
    if persist_cache {
        store_cache(&cache_key, &cache_path, cache, dirty);
    }

    let bg_log = agent_dir.join("usage").join("background.jsonl");
    if bg_log.is_file() {
        acc.scan_background_file(&bg_log);
    }

    acc.finish(today_day, range.chart_days())
}

fn collect_jsonl_files(root: &Path, out: &mut Vec<(PathBuf, bool)>) {
    if !root.is_dir() {
        return;
    }
    let mut stack = vec![(root.to_path_buf(), false)];
    while let Some((dir, in_orchestration)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                let orch = in_orchestration || name_str.eq_ignore_ascii_case("orchestration");
                stack.push((path, orch));
            } else if path.extension().is_some_and(|e| e == "jsonl") {
                out.push((path, in_orchestration));
            }
        }
    }
}

fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64);
    Some((meta.len(), mtime_ms))
}

fn load_cache(cache_key: &str, cache_path: &Path) -> PersistentCache {
    let map = MEM_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = map.lock() {
        if let Some(existing) = guard.get(cache_key) {
            return existing.clone();
        }
    }
    if let Ok(bytes) = std::fs::read(cache_path) {
        if let Ok(parsed) = serde_json::from_slice::<PersistentCache>(&bytes) {
            if parsed.version == CACHE_VERSION {
                if let Ok(mut guard) = map.lock() {
                    guard.insert(cache_key.to_owned(), parsed.clone());
                }
                return parsed;
            }
        }
    }
    PersistentCache {
        version: CACHE_VERSION,
        files: HashMap::new(),
    }
}

fn store_cache(cache_key: &str, cache_path: &Path, cache: PersistentCache, dirty: bool) {
    let map = MEM_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = map.lock() {
        guard.insert(cache_key.to_owned(), cache.clone());
    }
    if !dirty {
        return;
    }
    if let Some(parent) = cache_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec(&cache) {
        let tmp = cache_path.with_extension("json.tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, cache_path);
        }
    }
}

fn parse_session_file_buckets(path: &Path, is_orchestration: bool) -> Vec<BucketRecord> {
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let mut reader = BufReader::with_capacity(128 * 1024, file);
    let mut buf = Vec::with_capacity(8 * 1024);
    let mut cur_provider = String::new();
    let mut cur_model = String::new();
    let mut grouped: BTreeMap<(Option<i64>, UsageCategory, String, String), TokenCounts> =
        BTreeMap::new();

    let default_chat_cat = if is_orchestration {
        UsageCategory::Orchestration
    } else {
        UsageCategory::Chat
    };

    loop {
        buf.clear();
        let Ok(n) = reader.read_until(b'\n', &mut buf) else {
            break;
        };
        if n == 0 {
            break;
        }
        // 只检查行首最多 384 字节即可过滤掉 95%+ 的超大 toolResult / user base64 图片行，
        // 避免对数百 MB 图片负载执行全行扫描或 JSON 解析。
        let head = &buf[..buf.len().min(384)];
        let is_message = has_subslice(head, br#""type":"message""#);
        let is_compaction = !is_message && has_subslice(head, br#""type":"compaction""#);
        let is_model_change =
            !is_message && !is_compaction && has_subslice(head, br#""type":"model_change""#);
        let is_usage_entry = !is_message
            && !is_compaction
            && !is_model_change
            && has_subslice(head, br#""type":"usage""#);

        if is_message {
            if !has_subslice(head, br#""role":"assistant""#) {
                continue;
            }
            let tail = &buf[buf.len().saturating_sub(4096)..];
            if !has_subslice(tail, br#""usage""#) && !has_subslice(&buf, br#""usage""#) {
                continue;
            }
        } else if !is_compaction && !is_model_change && !is_usage_entry {
            continue;
        }

        let Ok(val) = serde_json::from_slice::<Value>(&buf) else {
            continue;
        };

        if is_model_change {
            if let Some(p) = val.get("provider").and_then(Value::as_str) {
                cur_provider = p.trim().to_owned();
            }
            if let Some(m) = val
                .get("modelId")
                .or_else(|| val.get("model"))
                .and_then(Value::as_str)
            {
                cur_model = m.trim().to_owned();
            }
            continue;
        }

        let mut push = |secs: Option<i64>,
                        cat: UsageCategory,
                        provider: &str,
                        model: &str,
                        counts: TokenCounts| {
            let slot = secs.map(|s| s.div_euclid(1_800));
            let key = (
                slot,
                cat,
                provider.trim().to_owned(),
                if model.trim().is_empty() {
                    "未知模型".to_owned()
                } else {
                    model.trim().to_owned()
                },
            );
            grouped.entry(key).or_default().add(&counts);
        };

        if is_message {
            let Some(msg) = val.get("message") else {
                continue;
            };
            if msg.get("role").and_then(Value::as_str) != Some("assistant") {
                continue;
            }
            let provider = msg.get("provider").and_then(Value::as_str).unwrap_or("");
            let model = msg.get("model").and_then(Value::as_str).unwrap_or("");
            if !provider.trim().is_empty() {
                cur_provider = provider.trim().to_owned();
            }
            if !model.trim().is_empty() {
                cur_model = model.trim().to_owned();
            }
            let Some(usage) = msg.get("usage").and_then(parse_usage_obj) else {
                continue;
            };
            let secs = val
                .get("timestamp")
                .and_then(Value::as_str)
                .and_then(parse_iso_secs)
                .or_else(|| {
                    msg.get("timestamp")
                        .and_then(Value::as_i64)
                        .map(|ms| ms / 1000)
                });
            push(secs, default_chat_cat, &cur_provider, &cur_model, usage);
        } else if is_compaction {
            let Some(usage) = val.get("usage").and_then(parse_usage_obj) else {
                continue;
            };
            let secs = val
                .get("timestamp")
                .and_then(Value::as_str)
                .and_then(parse_iso_secs);
            let provider = val
                .get("provider")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&cur_provider);
            let model = val
                .get("model")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&cur_model);
            push(secs, UsageCategory::Compaction, provider, model, usage);
        } else if is_usage_entry {
            let Some(usage) = val.get("usage").and_then(parse_usage_obj) else {
                continue;
            };
            let secs = val
                .get("timestamp")
                .and_then(Value::as_str)
                .and_then(parse_iso_secs);
            let kind = val.get("kind").and_then(Value::as_str).unwrap_or("");
            let provider = val
                .get("provider")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&cur_provider);
            let model = val
                .get("model")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(&cur_model);
            push(secs, UsageCategory::from_kind(kind), provider, model, usage);
        }
    }

    grouped
        .into_iter()
        .map(|((slot_30m, category, provider, model), counts)| BucketRecord {
            slot_30m,
            category,
            provider,
            model,
            counts,
        })
        .collect()
}

struct Accumulator {
    cutoff_day: Option<i64>,
    tz_offset: i64,
    totals: TokenCounts,
    background_totals: TokenCounts,
    models: BTreeMap<(String, String), TokenCounts>,
    categories: BTreeMap<UsageCategory, TokenCounts>,
    days: BTreeMap<i64, DailyUsage>,
    day_models: BTreeMap<i64, BTreeMap<(String, String), TokenCounts>>,
    day_categories: BTreeMap<i64, BTreeMap<UsageCategory, TokenCounts>>,
    session_files: usize,
    background_log_entries: usize,
}

impl Accumulator {
    fn new(cutoff_day: Option<i64>, tz_offset: i64) -> Self {
        Self {
            cutoff_day,
            tz_offset,
            totals: TokenCounts::default(),
            background_totals: TokenCounts::default(),
            models: BTreeMap::new(),
            categories: BTreeMap::new(),
            days: BTreeMap::new(),
            day_models: BTreeMap::new(),
            day_categories: BTreeMap::new(),
            session_files: 0,
            background_log_entries: 0,
        }
    }

    fn record(
        &mut self,
        secs: Option<i64>,
        category: UsageCategory,
        provider: &str,
        model: &str,
        counts: TokenCounts,
    ) {
        if counts.total == 0 {
            return;
        }
        let local_day = secs.map(|s| (s + self.tz_offset).div_euclid(86_400));
        if let Some(cutoff) = self.cutoff_day {
            if local_day.is_none_or(|d| d < cutoff) {
                return;
            }
        }
        self.totals.add(&counts);
        if category.is_background() {
            self.background_totals.add(&counts);
        }
        let model_key = (
            provider.trim().to_owned(),
            if model.trim().is_empty() {
                "未知模型".to_owned()
            } else {
                model.trim().to_owned()
            },
        );
        self.models
            .entry(model_key.clone())
            .or_default()
            .add(&counts);
        self.categories.entry(category).or_default().add(&counts);
        if let Some(day) = local_day {
            let bucket = self.days.entry(day).or_default();
            bucket.input += counts.input;
            bucket.cache_write += counts.cache_write;
            bucket.reasoning += counts.reasoning;
            if category.is_background() {
                bucket.background += counts.total;
            } else {
                bucket.chat_input += counts.input + counts.cache_write;
                bucket.cache_read += counts.cache_read;
                bucket.output += counts.output;
            }
            bucket.total += counts.total;
            bucket.calls += counts.calls;
            self.day_models
                .entry(day)
                .or_default()
                .entry(model_key)
                .or_default()
                .add(&counts);
            self.day_categories
                .entry(day)
                .or_default()
                .entry(category)
                .or_default()
                .add(&counts);
        }
    }

    fn scan_background_file(&mut self, path: &Path) {
        let Ok(file) = File::open(path) else {
            return;
        };
        let reader = BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            let Some(counts) = parse_usage_obj(&val) else {
                continue;
            };
            self.background_log_entries += 1;
            let secs = val
                .get("ts")
                .and_then(Value::as_str)
                .and_then(parse_iso_secs);
            let kind = val.get("kind").and_then(Value::as_str).unwrap_or("");
            let provider = val.get("provider").and_then(Value::as_str).unwrap_or("");
            let model = val.get("model").and_then(Value::as_str).unwrap_or("");
            self.record(
                secs,
                UsageCategory::from_kind(kind),
                provider,
                model,
                counts,
            );
        }
    }

    fn finish(self, today_day: i64, chart_days: usize) -> UsageReport {
        let mut by_model: Vec<ModelUsage> = self
            .models
            .into_iter()
            .map(|((provider, model), counts)| ModelUsage {
                provider,
                model,
                counts,
            })
            .collect();
        by_model.sort_by(|a, b| {
            b.counts
                .total
                .cmp(&a.counts.total)
                .then_with(|| a.model.cmp(&b.model))
        });

        let by_category: Vec<(UsageCategory, TokenCounts)> = UsageCategory::ALL
            .into_iter()
            .map(|cat| (cat, self.categories.get(&cat).copied().unwrap_or_default()))
            .collect();

        let start_day = today_day - (chart_days.saturating_sub(1) as i64);
        let daily: Vec<DailyUsage> = (start_day..=today_day)
            .map(|day| {
                let (y, m, d) = civil_from_days(day);
                let mut item = self.days.get(&day).cloned().unwrap_or_default();
                item.date = format!("{y:04}-{m:02}-{d:02}");
                item.short_label = format!("{m}/{d}");
                if let Some(cats) = self.day_categories.get(&day) {
                    let mut list: Vec<(UsageCategory, TokenCounts)> =
                        cats.iter().map(|(&c, &v)| (c, v)).collect();
                    list.sort_by(|a, b| b.1.total.cmp(&a.1.total).then_with(|| a.0.cmp(&b.0)));
                    item.by_category = list;
                }
                if let Some(models) = self.day_models.get(&day) {
                    let mut list: Vec<ModelUsage> = models
                        .iter()
                        .map(|((provider, model), &counts)| ModelUsage {
                            provider: provider.clone(),
                            model: model.clone(),
                            counts,
                        })
                        .collect();
                    list.sort_by(|a, b| {
                        b.counts
                            .total
                            .cmp(&a.counts.total)
                            .then_with(|| a.model.cmp(&b.model))
                    });
                    item.by_model = list;
                }
                item
            })
            .collect();

        UsageReport {
            totals: self.totals,
            background_totals: self.background_totals,
            by_model,
            by_category,
            daily,
            session_files: self.session_files,
            background_log_entries: self.background_log_entries,
        }
    }
}

fn parse_usage_obj(val: &Value) -> Option<TokenCounts> {
    let obj = val.as_object()?;
    let pick = |keys: &[&str]| -> u64 {
        keys.iter()
            .find_map(|k| obj.get(*k).and_then(Value::as_u64))
            .unwrap_or(0)
    };
    let input = pick(&["input", "inputTokens", "promptTokens"]);
    let output = pick(&["output", "outputTokens", "completionTokens"]);
    let cache_read = pick(&["cacheRead", "cacheReadInputTokens"]);
    let cache_write = pick(&["cacheWrite", "cacheCreationInputTokens"]);
    let reasoning = pick(&["reasoning", "reasoningTokens"]);
    let reported = pick(&["totalTokens", "total"]);
    let total = if reported > 0 {
        reported
    } else {
        input + output + cache_read + cache_write
    };
    if total == 0 {
        return None;
    }
    Some(TokenCounts {
        input,
        output,
        cache_read,
        cache_write,
        reasoning,
        total,
        calls: 1,
    })
}

fn has_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn parse_iso_secs(raw: &str) -> Option<i64> {
    let bytes = raw.trim().as_bytes();
    if bytes.len() < 19 || bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'T' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| raw.trim().get(r)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let days = days_from_civil(y, m as u32, d as u32);
    Some(days * 86_400 + hh * 3_600 + mm * 60 + ss)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + u64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (y + i64::from(m <= 2), m, d)
}

#[cfg(windows)]
fn local_offset_secs(secs: i64) -> i64 {
    #[repr(C)]
    #[derive(Default)]
    struct Tm {
        sec: i32,
        min: i32,
        hour: i32,
        mday: i32,
        mon: i32,
        year: i32,
        wday: i32,
        yday: i32,
        isdst: i32,
    }
    unsafe extern "C" {
        fn _localtime64_s(tm: *mut Tm, time: *const i64) -> i32;
    }
    let mut tm = Tm::default();
    if unsafe { _localtime64_s(&mut tm, &secs) == 0 } {
        let local_days = days_from_civil(tm.year as i64 + 1900, (tm.mon + 1) as u32, tm.mday as u32);
        let local_secs =
            local_days * 86_400 + tm.hour as i64 * 3_600 + tm.min as i64 * 60 + tm.sec as i64;
        return local_secs - secs;
    }
    0
}

#[cfg(unix)]
fn local_offset_secs(secs: i64) -> i64 {
    #[repr(C)]
    #[derive(Default)]
    struct Tm {
        sec: i32,
        min: i32,
        hour: i32,
        mday: i32,
        mon: i32,
        year: i32,
        wday: i32,
        yday: i32,
        isdst: i32,
        gmtoff: isize,
        zone: usize,
    }
    unsafe extern "C" {
        fn localtime_r(time: *const i64, tm: *mut Tm) -> *mut Tm;
    }
    let mut tm = Tm::default();
    let ptr = unsafe { localtime_r(&secs, &mut tm) };
    if !ptr.is_null() {
        return tm.gmtoff as i64;
    }
    0
}

#[cfg(not(any(windows, unix)))]
fn local_offset_secs(_secs: i64) -> i64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregates_sessions_compactions_orchestration_and_background_usage() {
        let root = std::env::temp_dir().join(format!("piazza-usage-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let sess_dir = root.join("sessions").join("--demo--");
        let orch_dir = root
            .join("sessions")
            .join("orchestration")
            .join("workers")
            .join("1");
        let usage_dir = root.join("usage");
        std::fs::create_dir_all(&sess_dir).unwrap();
        std::fs::create_dir_all(&orch_dir).unwrap();
        std::fs::create_dir_all(&usage_dir).unwrap();

        let session_lines = [
            r#"{"type":"session","id":"s1","timestamp":"2026-12-24T01:00:00Z","cwd":"/demo"}"#,
            r#"{"type":"model_change","id":"mc1","timestamp":"2026-12-24T01:00:01Z","provider":"magpie","modelId":"DeepSeek Flash"}"#,
            r#"{"type":"message","id":"m1","timestamp":"2026-12-24T01:00:05Z","message":{"role":"assistant","provider":"magpie","model":"DeepSeek Flash","usage":{"input":1000,"output":200,"cacheRead":3000,"cacheWrite":0,"totalTokens":4200}}}"#,
            r#"{"type":"compaction","id":"c1","timestamp":"2026-12-24T02:00:00Z","tokensBefore":9000,"summary":"compact","usage":{"input":800,"output":120,"cacheRead":0,"cacheWrite":0,"totalTokens":920}}"#,
            r#"{"type":"message","id":"m2","timestamp":"2026-12-10T01:00:05Z","message":{"role":"assistant","provider":"anthropic","model":"claude-sonnet-4-6","usage":{"input":500,"output":100,"cacheRead":0,"cacheWrite":0,"totalTokens":600}}}"#,
        ]
        .join("\n");
        std::fs::write(sess_dir.join("s1.jsonl"), session_lines).unwrap();

        let orch_lines = [
            r#"{"type":"session","id":"w1","timestamp":"2026-12-24T02:10:00Z","cwd":"/demo"}"#,
            r#"{"type":"message","id":"om1","timestamp":"2026-12-24T02:11:00Z","message":{"role":"assistant","provider":"magpie","model":"DeepSeek Flash","usage":{"input":300,"output":50,"cacheRead":0,"cacheWrite":0,"totalTokens":350}}}"#,
        ]
        .join("\n");
        std::fs::write(orch_dir.join("read.jsonl"), orch_lines).unwrap();

        let bg_lines = [
            r#"{"ts":"2026-12-24T03:00:00Z","kind":"memory_extract","provider":"magpie","model":"DeepSeek Flash","input":400,"output":80,"cacheRead":0,"cacheWrite":0,"reasoning":0,"total":480}"#,
            r#"{"ts":"2026-12-23T05:00:00Z","kind":"memory_dream","provider":"magpie","model":"DeepSeek Flash","input":700,"output":150,"cacheRead":0,"cacheWrite":0,"reasoning":0,"total":850}"#,
        ]
        .join("\n");
        std::fs::write(usage_dir.join("background.jsonl"), bg_lines).unwrap();

        let now = parse_iso_secs("2026-12-24T12:00:00Z").unwrap();
        let r7 = scan_dir(&root, UsageRange::Days7, now);
        assert_eq!(r7.session_files, 2);
        assert_eq!(r7.background_log_entries, 2);
        // 4200 (chat) + 920 (compaction) + 350 (orchestration) + 480 (extract) + 850 (dream) = 6800
        assert_eq!(r7.totals.total, 6800);
        assert_eq!(r7.background_totals.total, 920 + 350 + 480 + 850);
        assert_eq!(r7.by_model.len(), 1);
        assert_eq!(r7.by_model[0].model, "DeepSeek Flash");
        assert_eq!(r7.daily.len(), 7);
        let today = r7.daily.last().unwrap();
        assert_eq!(today.by_model.len(), 1);
        assert_eq!(today.by_model[0].model, "DeepSeek Flash");
        assert!(
            today
                .by_category
                .iter()
                .any(|(c, t)| *c == UsageCategory::Compaction && t.total == 920)
        );
        assert!(
            today
                .by_category
                .iter()
                .any(|(c, t)| *c == UsageCategory::MemoryExtract && t.total == 480)
        );

        let comp = r7
            .by_category
            .iter()
            .find(|(c, _)| *c == UsageCategory::Compaction)
            .map(|(_, t)| t.total)
            .unwrap();
        assert_eq!(comp, 920);
        let orch = r7
            .by_category
            .iter()
            .find(|(c, _)| *c == UsageCategory::Orchestration)
            .map(|(_, t)| t.total)
            .unwrap();
        assert_eq!(orch, 350);

        let all = scan_dir(&root, UsageRange::All, now);
        assert_eq!(all.totals.total, 7400);
        assert_eq!(all.by_model.len(), 2);

        let _ = std::fs::remove_dir_all(&root);
    }
}
