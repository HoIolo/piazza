use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

/// 取标题时最多读到这么多字节。
///
/// 不能用「读前 N 字节再按行切」的老办法：一条带图的用户消息单行就能有
/// 200KB 以上，按字节窗口切开会把 JSON 从中间劈断，解析失败后标题退化成
/// 「新对话」，点进会话才被前端补上——表现就是「标题自己变了」。
/// 这里改成逐行流式读（与 pi 的 buildSessionInfo 一致），窗口只限制总量。
const TITLE_SCAN_BYTES: usize = 1024 * 1024;

#[path = "session_names.rs"]
mod session_names;

/// 侧栏单条会话
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMeta {
    pub id: String,
    pub path: String,
    pub title: String,
    pub timestamp: String,
    /// 文件最后修改时间。只反映「最后活动」，会被新一轮对话不断推新
    pub modified_ms: u64,
    /// 会话创建时间，取自会话头的时间戳，永不改变。
    /// 侧栏要按「添加先后」排，不能用 modified_ms——那会让老会话一跳回顶部
    pub created_ms: u64,
}

/// 侧栏的项目分组
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectGroup {
    pub cwd: String,
    pub name: String,
    pub sessions: Vec<SessionMeta>,
    pub latest_ms: u64,
}

/// 切换会话时的本地磁盘快照，让界面在 pi 冷启/切换前先秒开消息流
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub session_name: Option<String>,
    pub messages: Vec<serde_json::Value>,
}

/// 扫描全部会话并按真实工作目录分组。
///
/// 注意不能用目录名反推路径：存储目录是把 `/` 替换成 `-` 得到的，
/// 该变换有损——`--Users-haha-Desktop-xinlian-h5-live-streaming--`
/// 的真实 cwd 其实是 `/Users/haha/Desktop/xinlian/h5-live-streaming`
/// （两级目录），反解会得到错误路径。真实 cwd 只能从文件头里读。
pub fn scan() -> Result<Vec<ProjectGroup>, String> {
    scan_with_initial_project(|_| {})
}

/// Sorting needs the session headers only. The native app can start Pi for the
/// selected workspace while the sidebar checks full files for renamed sessions.
pub fn scan_with_initial_project(initial: impl FnOnce(&str)) -> Result<Vec<ProjectGroup>, String> {
    let root = crate::data_dir::sessions_dir()?;

    if !root.exists() {
        return Ok(Vec::new());
    }

    let mut groups: BTreeMap<String, ProjectGroup> = BTreeMap::new();

    let dirs_iter = std::fs::read_dir(&root).map_err(|e| e.to_string())?;
    for dir in dirs_iter.filter_map(Result::ok) {
        if !dir.path().is_dir() {
            continue;
        }
        let files = match std::fs::read_dir(dir.path()) {
            Ok(f) => f,
            Err(_) => continue,
        };
        for file in files.filter_map(Result::ok) {
            let path = file.path();
            if path.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            if let Some((cwd, meta)) = parse_session_head(&path) {
                let group = groups.entry(cwd.clone()).or_insert_with(|| ProjectGroup {
                    name: project_name_of(&cwd),
                    cwd,
                    sessions: Vec::new(),
                    latest_ms: 0,
                });
                group.sessions.push(meta);
            }
        }
    }

    /*
     * 排序只给一个确定的默认值：会话按创建时间倒序、项目按最新一条会话的
     * 创建时间倒序。前端存了用户拖出来的顺序时会整份覆盖掉它，所以这里
     * 绝不能用 modified_ms——那是「最后活动」，会让老会话一跳回顶部。
     */
    let mut result: Vec<ProjectGroup> = groups.into_values().collect();
    for group in &mut result {
        group.sessions.sort_by_key(|s| Reverse(s.created_ms));
        // 项目按「最新建的那条会话」排，而不是按谁最后被翻出来用过
        group.latest_ms = group.sessions.first().map_or(0, |s| s.created_ms);
    }
    result.sort_by_key(|g| Reverse(g.latest_ms));
    if let Some(first) = result.first() {
        initial(&first.cwd);
    }
    for group in &mut result {
        for session in &mut group.sessions {
            resolve_session_title(session);
        }
    }
    Ok(result)
}

fn resolve_session_title(session: &mut SessionMeta) {
    if let Some(name) = session_names::latest(Path::new(&session.path), &session.id) {
        session.title = truncate_title(&name);
    }
}

/// 把一条会话移进废纸篓。
///
/// 移而不删：会话记录是用户的东西，手滑了还能从废纸篓捞回来。
/// 路径来自前端，必须先确认它确实是会话目录下的 .jsonl——
/// 否则这个命令就成了「把任意文件丢进废纸篓」的通道。
pub fn trash(path: &str) -> Result<(), String> {
    let root = crate::data_dir::sessions_dir()?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let target = Path::new(path).canonicalize().map_err(|e| e.to_string())?;

    if !target.starts_with(&root) || target.extension().is_none_or(|e| e != "jsonl") {
        return Err("只能删除会话记录文件".into());
    }

    let trash = trash_dir()?;
    move_to_trash(&target, &trash)
}

/// 为指定会话记录文件追加一条 `session_info` 命名条目，
/// 供侧栏在不切换当前会话的情况下重命名任意历史会话。
#[allow(dead_code)]
pub fn rename(path: &str, name: &str) -> Result<String, String> {
    let root = crate::data_dir::sessions_dir()?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let target = Path::new(path).canonicalize().map_err(|e| e.to_string())?;

    if !target.starts_with(&root) || target.extension().is_none_or(|e| e != "jsonl") {
        return Err("只能重命名会话记录文件".into());
    }
    rename_file(&target, name)
}

fn rename_file(target: &Path, name: &str) -> Result<String, String> {
    let sanitized = name.replace(['\r', '\n'], " ");
    let sanitized = sanitized.trim();
    if sanitized.is_empty() {
        return Err("会话名称不能为空".into());
    }
    let (parent_id, ends_with_newline) = last_entry_id_and_newline(target)?;
    let id = next_entry_id(parent_id.as_deref());
    let timestamp = now_rfc3339_utc();
    let entry = serde_json::json!({
        "type": "session_info",
        "id": id,
        "parentId": parent_id,
        "timestamp": timestamp,
        "name": sanitized,
    });
    let line = serde_json::to_string(&entry).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(target)
        .map_err(|e| e.to_string())?;
    if !ends_with_newline {
        file.write_all(b"\n").map_err(|e| e.to_string())?;
    }
    file.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    file.write_all(b"\n").map_err(|e| e.to_string())?;
    Ok(truncate_title(sanitized))
}

fn last_entry_id_and_newline(path: &Path) -> Result<(Option<String>, bool), String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let ends_with_newline = if len == 0 {
        true
    } else {
        file.seek(SeekFrom::End(-1)).map_err(|e| e.to_string())?;
        let mut last = [0u8; 1];
        file.read_exact(&mut last).map_err(|e| e.to_string())?;
        file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        last[0] == b'\n'
    };
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut last_id = None;
    let mut head = Vec::new();
    loop {
        head.clear();
        let n = (&mut reader)
            .take(512)
            .read_until(b'\n', &mut head)
            .map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if head.last() != Some(&b'\n') {
            loop {
                let buf = reader.fill_buf().map_err(|e| e.to_string())?;
                if buf.is_empty() {
                    break;
                }
                let end = buf.iter().position(|&b| b == b'\n');
                let skip = end.map_or(buf.len(), |i| i + 1);
                reader.consume(skip);
                if end.is_some() {
                    break;
                }
            }
        }
        if let Some(id) = extract_entry_id_from_head(&head) {
            last_id = Some(id);
        }
    }
    Ok((last_id, ends_with_newline))
}

fn extract_entry_id_from_head(head: &[u8]) -> Option<String> {
    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(head) {
        if val.get("type").and_then(|v| v.as_str()) == Some("session") {
            return None;
        }
        return val
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
    }
    let text = std::str::from_utf8(head).ok()?;
    if text.contains(r#""type":"session""#) || text.contains(r#""type": "session""#) {
        return None;
    }
    let marker = r#""id":"#;
    let pos = text.find(marker)?;
    let rest = text[pos + marker.len()..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    let id = &rest[..end];
    (!id.is_empty()).then(|| id.to_owned())
}

fn next_entry_id(avoid: Option<&str>) -> String {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    loop {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let id = format!("{:08x}", (nanos ^ seq.rotate_left(17)) as u32);
        if avoid != Some(id.as_str()) {
            return id;
        }
    }
}

fn now_rfc3339_utc() -> String {
    let dur = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs() as i64;
    let millis = dur.subsec_millis();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3_600, (rem % 3_600) / 60, rem % 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = y + i64::from(mo <= 2);
    format!("{yr:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}.{millis:03}Z")
}

fn move_to_trash(target: &Path, trash: &Path) -> Result<(), String> {
    let name = target.file_name().ok_or("会话路径无效")?;
    std::fs::create_dir_all(trash).map_err(|e| e.to_string())?;
    let mut dest = trash.join(name);
    if dest.exists() {
        // 废纸篓里已有同名文件时补上时间戳，不覆盖先前删掉的那份
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        dest = trash.join(format!("{stamp}-{}", name.to_string_lossy()));
    }
    if let Err(err) = std::fs::rename(target, &dest) {
        std::fs::copy(target, &dest).map_err(|_| err.to_string())?;
        std::fs::remove_file(target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn trash_dir() -> Result<PathBuf, String> {
    if cfg!(target_os = "macos") {
        return Ok(dirs::home_dir().ok_or("无法定位用户主目录")?.join(".Trash"));
    }
    Ok(crate::data_dir::agent_dir()?.join("trash"))
}

/// 原地截断会话文件，只保留 session 头与 `entry_id` 之前的祖先链路，
/// 用于「编辑用户消息后原地重发」而不像 fork 那样在侧栏多出一条新会话。
pub fn truncate_before(path: &str, entry_id: &str) -> Result<(), String> {
    let root = crate::data_dir::sessions_dir()?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let target = Path::new(path).canonicalize().map_err(|e| e.to_string())?;

    if !target.starts_with(&root) || target.extension().is_none_or(|e| e != "jsonl") {
        return Err("只能编辑会话记录文件".into());
    }

    let raw = std::fs::read_to_string(&target).map_err(|e| e.to_string())?;
    let kept = filter_lines_before(&raw, entry_id)?;
    let tmp = target.with_extension("jsonl.tmp");
    std::fs::write(&tmp, kept.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| e.to_string())
}

fn filter_lines_before(raw: &str, entry_id: &str) -> Result<String, String> {
    let mut header_line: Option<String> = None;
    let mut lines: Vec<(String, Option<String>, String)> = Vec::new();
    let mut by_id: HashMap<String, usize> = HashMap::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        if val.get("type").and_then(|v| v.as_str()) == Some("session") {
            if header_line.is_none() {
                header_line = Some(trimmed.to_string());
            }
            continue;
        }
        let Some(id) = val.get("id").and_then(|v| v.as_str()).map(str::to_string) else {
            continue;
        };
        let parent_id = val
            .get("parentId")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let idx = lines.len();
        by_id.insert(id.clone(), idx);
        lines.push((id, parent_id, trimmed.to_string()));
    }

    let header = header_line.ok_or("会话文件缺少 session 头")?;
    let &target_idx = by_id
        .get(entry_id)
        .ok_or_else(|| format!("找不到待编辑的会话节点：{entry_id}"))?;

    let mut ancestors: Vec<usize> = Vec::new();
    let mut cursor = lines[target_idx]
        .1
        .as_deref()
        .and_then(|p| by_id.get(p))
        .copied();
    let mut visited = 0usize;
    while let Some(idx) = cursor {
        ancestors.push(idx);
        visited += 1;
        if visited > lines.len() {
            break;
        }
        cursor = lines[idx].1.as_deref().and_then(|p| by_id.get(p)).copied();
    }
    ancestors.reverse();

    let mut out = String::new();
    out.push_str(&header);
    out.push('\n');
    for idx in ancestors {
        out.push_str(&lines[idx].2);
        out.push('\n');
    }
    Ok(out)
}

/// 从磁盘直接解析某条会话当前活跃分支的消息快照。
///
/// 与 pi 的 `buildSessionContext` 逻辑一致：沿 `parentId` 从最新叶节点回溯到根，
/// 遇到 compaction 时从 `firstKeptEntryId` 起保留，避免跨项目切换时苦等 pi 冷启。
pub fn read_snapshot(path: &str) -> Result<SessionSnapshot, String> {
    let root = crate::data_dir::sessions_dir()?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let target = Path::new(path).canonicalize().map_err(|e| e.to_string())?;

    if !target.starts_with(&root) || target.extension().is_none_or(|e| e != "jsonl") {
        return Err("只能读取会话记录文件".into());
    }

    let file = std::fs::File::open(&target).map_err(|e| e.to_string())?;
    Ok(parse_snapshot(BufReader::new(file)))
}

struct RawEntry {
    id: String,
    parent_id: Option<String>,
    kind: String,
    /// 父条目的消息角色（user/assistant/toolResult…），用来识别引导消息
    parent_role: Option<String>,
    message: Option<serde_json::Value>,
    /// 条目写入文件的时刻，也就是这条消息**落定**的时间（见 completedAt 注释）
    entry_time: Option<String>,
    first_kept_id: Option<String>,
    name: Option<String>,
}

fn parse_snapshot<R: BufRead>(reader: R) -> SessionSnapshot {
    let mut entries: Vec<RawEntry> = Vec::new();
    let mut by_id: HashMap<String, usize> = HashMap::new();

    for line in reader.lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        let Some(kind) = val.get("type").and_then(|v| v.as_str()).map(str::to_string) else {
            continue;
        };
        if kind == "session" {
            continue;
        }
        let Some(id) = val.get("id").and_then(|v| v.as_str()).map(str::to_string) else {
            continue;
        };
        let parent_id = val
            .get("parentId")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let first_kept_id = val
            .get("firstKeptEntryId")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let name = if kind == "session_info" {
            val.get("name").and_then(|v| v.as_str()).map(str::to_string)
        } else {
            None
        };
        let entry_time = val
            .get("timestamp")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let message = if kind == "message" {
            val.get_mut("message").map(serde_json::Value::take)
        } else {
            None
        };

        let idx = entries.len();
        by_id.insert(id.clone(), idx);
        entries.push(RawEntry {
            id,
            parent_id,
            kind,
            parent_role: None,
            message,
            entry_time,
            first_kept_id,
            name,
        });
    }

    let Some(mut cur_idx) = entries.len().checked_sub(1) else {
        return SessionSnapshot {
            session_name: None,
            messages: Vec::new(),
        };
    };

    // 沿 parentId 回溯出从根到叶的活跃分支
    let mut branch: Vec<usize> = Vec::new();
    let mut visited = 0usize;
    loop {
        branch.push(cur_idx);
        visited += 1;
        if visited > entries.len() {
            break;
        }
        match entries[cur_idx]
            .parent_id
            .as_deref()
            .and_then(|p| by_id.get(p))
        {
            Some(&next) => cur_idx = next,
            None => break,
        }
    }
    branch.reverse();

    // 回填父节点角色：识别引导消息要用，趁 by_id 还在
    let roles: Vec<Option<String>> = entries
        .iter()
        .map(|e| {
            e.message
                .as_ref()
                .and_then(|m| m.get("role"))
                .and_then(|r| r.as_str())
                .map(str::to_string)
        })
        .collect();
    let parent_roles: Vec<Option<String>> = entries
        .iter()
        .map(|e| {
            e.parent_id
                .as_deref()
                .and_then(|p| by_id.get(p))
                .and_then(|&i| roles[i].clone())
        })
        .collect();
    for (entry, role) in entries.iter_mut().zip(parent_roles) {
        entry.parent_role = role;
    }

    let mut session_name = None;
    let mut last_compaction: Option<(usize, Option<String>)> = None;
    for (pos, &idx) in branch.iter().enumerate() {
        let entry = &entries[idx];
        if entry.kind == "session_info" && entry.name.is_some() {
            session_name = entry.name.clone();
        }
        if entry.kind == "compaction" {
            last_compaction = Some((pos, entry.first_kept_id.clone()));
        }
    }

    let active_indices: Vec<usize> = match last_compaction {
        Some((comp_pos, Some(first_kept))) => {
            let mut kept = Vec::new();
            let mut found = false;
            for &idx in &branch[..comp_pos] {
                if entries[idx].id == first_kept {
                    found = true;
                }
                if found {
                    kept.push(idx);
                }
            }
            kept.extend_from_slice(&branch[comp_pos + 1..]);
            kept
        }
        Some((comp_pos, None)) => branch[comp_pos + 1..].to_vec(),
        None => branch,
    };

    let mut messages = Vec::new();
    for idx in active_indices {
        let entry_time = entries[idx].entry_time.clone();
        // 先取走消息，下面还要读同一条目的 parent_role，不能同时持两个借用
        let parent_role = entries[idx].parent_role.clone();
        if let Some(mut msg) = entries[idx].message.take() {
            if msg.get("role").and_then(|r| r.as_str()) == Some("system") {
                continue;
            }
            normalize_snapshot_message(&mut msg);
            attach_completed_at(&mut msg, entry_time.as_deref());
            attach_steered(&mut msg, parent_role.as_deref());
            messages.push(msg);
        }
    }

    SessionSnapshot {
        session_name,
        messages,
    }
}

/// 标出「运行中插进来的引导消息」。
///
/// 引导是往正在跑的那一轮里补一句话，pi 把它接在**工具结果**之后，因此这条
/// user 消息的父节点是 toolResult；而正常提问总是接在 assistant 之后。
/// 实时路径靠发送侧记录认领，历史路径没有那份记录，只能看这个结构特征——
/// 缺了它，重开会话后引导会被当成新一轮提问，一句话被切成两轮。
///
/// 只认 toolResult：父节点是 assistant 的才是常规提问，其余（compaction、
/// session_info 之类）不猜，宁可维持原样。
fn attach_steered(msg: &mut serde_json::Value, parent_role: Option<&str>) {
    if parent_role != Some("toolResult") {
        return;
    }
    let Some(obj) = msg.as_object_mut() else {
        return;
    };
    if obj.get("role").and_then(|r| r.as_str()) == Some("user") {
        obj.insert("steered".into(), serde_json::Value::Bool(true));
    }
}

/// 把「消息落定时刻」作为 completedAt 挂到消息上。
///
/// 消息自带的 timestamp 是**开始**时刻（助手消息就是这一轮开始生成的时间），
/// 拿它减用户消息的时间永远接近 0，重开会话后「耗时」就会显示成 0 秒。
/// 条目写入文件的时刻才是真正的结束时刻。前端只在一处用到它（算本轮耗时），
/// 拿不到就退回 timestamp，不会影响别的逻辑。
fn attach_completed_at(msg: &mut serde_json::Value, entry_time: Option<&str>) {
    let (Some(obj), Some(time)) = (msg.as_object_mut(), entry_time) else {
        return;
    };
    obj.insert("completedAt".into(), serde_json::Value::String(time.into()));
}

/// 单条工具输出在前端快照中的最大字符数，避免几 MB 的文件读取结果卡住 IPC 序列化
const MAX_TOOL_RESULT_CHARS: usize = 24_000;

fn normalize_snapshot_message(msg: &mut serde_json::Value) {
    let Some(obj) = msg.as_object_mut() else {
        return;
    };
    if obj.get("content").is_none_or(|c| c.is_null()) {
        obj.insert("content".into(), serde_json::Value::Array(Vec::new()));
        return;
    }
    let is_tool = obj.get("role").and_then(|r| r.as_str()) == Some("toolResult");
    if !is_tool {
        return;
    }
    if let Some(blocks) = obj.get_mut("content").and_then(|c| c.as_array_mut()) {
        for block in blocks {
            if let Some(text_val) = block.get_mut("text") {
                if let Some(s) = text_val.as_str() {
                    if s.len() > MAX_TOOL_RESULT_CHARS && s.chars().count() > MAX_TOOL_RESULT_CHARS
                    {
                        let clipped: String = s.chars().take(MAX_TOOL_RESULT_CHARS).collect();
                        *text_val =
                            serde_json::Value::String(format!("{clipped}\n…[内容过长已截断]"));
                    }
                }
            }
        }
    }
}

fn project_name_of(cwd: &str) -> String {
    Path::new(cwd)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| cwd.to_string())
}

/// 读一个会话文件的元信息：cwd、id、首条用户消息、显式命名。
///
/// 逐行流式读，不按字节窗口切：一条带图的用户消息可能有几百 KB，
/// 窗口一劈就解析失败，标题会退化成「新对话」。
/// 读到 `TITLE_SCAN_BYTES` 或拿到足够信息就停，几十 MB 的会话也不会拖慢列表。
fn parse_session_head(path: &PathBuf) -> Option<(String, SessionMeta)> {
    let file = std::fs::File::open(path).ok()?;
    let modified_ms = std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let mut cwd = None;
    let mut id = String::new();
    let mut timestamp = String::new();
    let mut created_ms = 0u64;
    let mut first_user_text = None;

    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut scanned = 0usize;
    while scanned < TITLE_SCAN_BYTES {
        line.clear();
        // read_line 只认 LF，正好对应 JSONL 的分隔约定，也不会在 U+2028 处断开
        let Ok(n) = reader.read_line(&mut line) else {
            break;
        };
        if n == 0 {
            break;
        }
        scanned += n;
        let Ok(entry) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        match entry.get("type").and_then(|t| t.as_str()) {
            Some("session") => {
                cwd = entry
                    .get("cwd")
                    .and_then(|c| c.as_str())
                    .map(str::to_string);
                id = entry
                    .get("id")
                    .and_then(|i| i.as_str())
                    .unwrap_or("")
                    .to_string();
                timestamp = entry
                    .get("timestamp")
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .to_string();
                created_ms = rfc3339_to_millis(&timestamp).unwrap_or(modified_ms);
            }
            Some("message") if first_user_text.is_none() => {
                first_user_text = extract_user_text(&entry);
            }
            _ => {}
        }
        // 头部信息齐了就不必再往下读——后面动辄几十 MB 的工具输出
        if cwd.is_some() && first_user_text.is_some() {
            break;
        }
    }

    let title = first_user_text.unwrap_or_else(|| "新对话".to_string());

    Some((
        cwd?,
        SessionMeta {
            id,
            path: path.to_string_lossy().into_owned(),
            title: truncate_title(&title),
            timestamp,
            modified_ms,
            created_ms,
        },
    ))
}

/// 把会话头里的 RFC3339 时间戳换成毫秒。
///
/// 只解析 pi 自己写的形状（`2026-11-22T11:04:34.658Z`）：年-月-日T时:分:秒.毫秒Z。
/// 为这一个字段引入时间库不值得，格式不认识就返回 None，调用方退回文件时间。
fn rfc3339_to_millis(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    if bytes.len() < 20 || bytes[4] != b'-' || bytes[7] != b'-' || bytes[10] != b'T' {
        return None;
    }
    let num = |range: std::ops::Range<usize>| -> Option<i64> {
        text.get(range)?.parse::<i64>().ok()
    };
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hour, minute, second) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    // 毫秒段可有可无：小数点在第 19 位，其后最多三位（`.6` 与 `.658` 分别是 600/658）
    let millis = if bytes.get(19) == Some(&b'.') {
        let digits: String = text
            .get(20..)
            .unwrap_or("")
            .chars()
            .take_while(char::is_ascii_digit)
            .take(3)
            .collect();
        format!("{digits:0<3}").parse::<i64>().unwrap_or(0)
    } else {
        0
    };

    // 从 1970 起按天累计，避开时区与夏令时：会话头一律是 UTC
    let mut days = 0i64;
    for y in 1970..year {
        days += if is_leap(y) { 366 } else { 365 };
    }
    const MONTH_DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    for (index, len) in MONTH_DAYS.iter().enumerate().take((month - 1) as usize) {
        days += len + i64::from(index == 1 && is_leap(year));
    }
    days += day - 1;

    let secs = days * 86_400 + hour * 3_600 + minute * 60 + second;
    u64::try_from(secs * 1_000 + millis).ok()
}

fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}


/// 从 message 条目里取用户消息的纯文本。content 可能是字符串或内容块数组。
fn extract_user_text(entry: &serde_json::Value) -> Option<String> {
    let message = entry.get("message")?;
    if message.get("role")?.as_str()? != "user" {
        return None;
    }
    let content = message.get("content")?;

    if let Some(text) = content.as_str() {
        return non_empty(text);
    }

    content
        .as_array()?
        .iter()
        .find(|block| block.get("type").and_then(|t| t.as_str()) == Some("text"))
        .and_then(|block| block.get("text"))
        .and_then(|t| t.as_str())
        .and_then(non_empty)
}

fn non_empty(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// 侧栏一行放不下太长的标题，截断到合理长度；换行会破坏单行布局，一并压平。
fn truncate_title(title: &str) -> String {
    let flat = title.replace(['\n', '\r'], " ");
    let flat = flat.trim();
    let limit = 60;
    if flat.chars().count() <= limit {
        return flat.to_string();
    }
    flat.chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::{
        attach_completed_at, filter_lines_before, parse_snapshot, rfc3339_to_millis, truncate_title,
    };
    use std::io::Write;

    /// 引导消息接在工具结果之后，父节点是 toolResult；正常提问接在 assistant 之后。
    /// 重开会话后全靠这个结构特征把它认回「同一轮」，否则会被切成两轮。
    #[test]
    fn marks_user_message_after_tool_result_as_steered() {
        let mut lines = vec![
            r#"{"type":"message","id":"u1","parentId":null,"message":{"role":"user","content":"第一问"}}"#.to_string(),
            r#"{"type":"message","id":"a1","parentId":"u1","message":{"role":"assistant","content":[{"type":"toolCall","id":"c1","name":"bash","arguments":{}}]}}"#.to_string(),
            r#"{"type":"message","id":"t1","parentId":"a1","message":{"role":"toolResult","toolCallId":"c1","toolName":"bash","content":[],"isError":false}}"#.to_string(),
            r#"{"type":"message","id":"u2","parentId":"t1","message":{"role":"user","content":"跑的时候补一句"}}"#.to_string(),
            r#"{"type":"message","id":"a2","parentId":"u2","message":{"role":"assistant","content":[]}}"#.to_string(),
        ]
        .join("\n");

        let snap = parse_snapshot(Cursor::new(std::mem::take(&mut lines)));
        let steered: Vec<bool> = snap
            .messages
            .iter()
            .filter(|m| m.get("role").and_then(|r| r.as_str()) == Some("user"))
            .map(|m| m.get("steered").and_then(|v| v.as_bool()).unwrap_or(false))
            .collect();
        // 第一条是常规提问，第二条才是引导
        assert_eq!(steered, vec![false, true]);
    }

    /// 会话头里的时间戳换成毫秒，用来按「创建先后」排侧栏
    #[test]
    fn converts_session_header_timestamp_to_millis() {
        // 2026-11-22T11:04:34.658Z == 1795345474658ms（用 UTC，不受本地时区影响）
        assert_eq!(rfc3339_to_millis("2026-11-22T11:04:34.658Z"), Some(1_795_345_474_658));
        assert_eq!(rfc3339_to_millis("1970-01-01T00:00:00.000Z"), Some(0));
        // 毫秒段缺失或不足三位都按补零处理，不能算成 0
        assert_eq!(rfc3339_to_millis("1970-01-01T00:00:01Z"), Some(1_000));
        assert_eq!(rfc3339_to_millis("1970-01-01T00:00:00.6Z"), Some(600));
        // 认不出的形状退回 None，调用方会用文件时间兜底
        assert_eq!(rfc3339_to_millis(""), None);
        assert_eq!(rfc3339_to_millis("昨天"), None);
    }

    #[test]
    fn flattens_newlines_into_spaces() {
        assert_eq!(truncate_title("第一行\n第二行"), "第一行 第二行");
    }

    /// 按字符而非字节截断，否则中文标题会被切出半个字
    #[test]
    fn truncates_by_chars_not_bytes() {
        let title = "标".repeat(80);
        assert_eq!(truncate_title(&title).chars().count(), 60);
    }

    #[test]
    fn keeps_short_title_intact() {
        assert_eq!(truncate_title("  修复登录问题  "), "修复登录问题");
    }

    /// 带图的首条提问单行可达几百 KB，按字节窗口切会把它劈断。
    /// 这里造一条 200KB 的行，确认标题仍能读出来。
    #[test]
    fn reads_title_from_a_very_long_first_line() {
        let dir = std::env::temp_dir().join("piazza-long-line");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.jsonl");

        let image = "A".repeat(200 * 1024);
        let long_text = format!("看看这张图\\n\\n[Image: {image}]");
        let lines = [
            r#"{"type":"session","id":"s1","timestamp":"2026-01-01T00:00:00Z","cwd":"/tmp/demo"}"#.to_string(),
            r#"{"type":"message","id":"m0","parentId":null,"message":{"role":"system","content":"sys"}}"#.to_string(),
            format!(
                r#"{{"type":"message","id":"m1","parentId":"m0","message":{{"role":"user","content":[{{"type":"text","text":"{long_text}"}},{{"type":"image","data":"{image}"}}]}}}}"#
            ),
        ];
        let mut file = std::fs::File::create(&path).unwrap();
        for line in &lines {
            writeln!(file, "{line}").unwrap();
        }
        drop(file);

        let (cwd, meta) = super::parse_session_head(&path).expect("应能解析");
        assert_eq!(cwd, "/tmp/demo");
        assert!(
            meta.title.starts_with("看看这张图"),
            "实际标题：{}",
            meta.title
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 改名写在文件尾部，头部扫描看不到，必须从末尾找
    #[test]
    fn prefers_the_latest_explicit_name_from_the_tail() {
        let dir = std::env::temp_dir().join("piazza-tail-name");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.jsonl");

        let mut lines = vec![
            r#"{"type":"session","id":"s1","cwd":"/tmp/demo"}"#.to_string(),
            r#"{"type":"message","id":"m1","parentId":null,"message":{"role":"user","content":"第一句提问"}}"#.to_string(),
        ];
        // 中间塞够多的噪声，确保改名条目落在尾部窗口之外/之内都能被找到
        for i in 0..50 {
            lines.push(format!(
                r#"{{"type":"message","id":"n{i}","parentId":"m1","message":{{"role":"assistant","content":"{}"}}}}"#,
                "填充".repeat(200)
            ));
        }
        lines.push(
            r#"{"type":"session_info","id":"i1","parentId":"n1","name":"旧名字"}"#.to_string(),
        );
        lines.push(
            r#"{"type":"session_info","id":"i2","parentId":"i1","name":"修复登录重定向"}"#
                .to_string(),
        );

        let mut file = std::fs::File::create(&path).unwrap();
        for line in &lines {
            writeln!(file, "{line}").unwrap();
        }
        drop(file);

        let (_, mut meta) = super::parse_session_head(&path).expect("应能解析");
        super::resolve_session_title(&mut meta);
        assert_eq!(meta.title, "修复登录重定向");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn snapshot_follows_leaf_branch_and_compaction() {
        let jsonl = [
            r#"{"type":"session","id":"s1","cwd":"/tmp/demo"}"#,
            r#"{"type":"message","id":"m1","parentId":null,"message":{"role":"user","content":"old"}}"#,
            r#"{"type":"message","id":"m2","parentId":"m1","message":{"role":"assistant","content":[]}}"#,
            r#"{"type":"message","id":"m_fork","parentId":"m1","message":{"role":"user","content":"abandoned"}}"#,
            r#"{"type":"message","id":"m3","parentId":"m2","message":{"role":"user","content":"kept"}}"#,
            r#"{"type":"compaction","id":"c1","parentId":"m3","firstKeptEntryId":"m3","summary":"sum"}"#,
            r#"{"type":"session_info","id":"i1","parentId":"c1","name":"我的会话"}"#,
            r#"{"type":"message","id":"m4","parentId":"i1","message":{"role":"assistant","content":null}}"#,
        ]
        .join("\n");

        let snap = parse_snapshot(Cursor::new(jsonl.as_bytes()));
        assert_eq!(snap.session_name.as_deref(), Some("我的会话"));
        assert_eq!(snap.messages.len(), 2);
        assert_eq!(snap.messages[0]["content"], "kept");
        assert!(snap.messages[1]["content"].is_array());
    }

    #[test]
    fn truncates_session_strictly_before_target_entry() {
        let jsonl = [
            r#"{"type":"session","id":"s1","cwd":"/tmp/demo"}"#,
            r#"{"type":"model_change","id":"mc1","parentId":null,"provider":"p","modelId":"m"}"#,
            r#"{"type":"message","id":"u1","parentId":"mc1","message":{"role":"user","content":"first"}}"#,
            r#"{"type":"message","id":"a1","parentId":"u1","message":{"role":"assistant","content":[]}}"#,
            r#"{"type":"message","id":"u2","parentId":"a1","message":{"role":"user","content":"second"}}"#,
        ]
        .join("\n");

        let before_u2 = filter_lines_before(&jsonl, "u2").unwrap();
        let snap2 = parse_snapshot(Cursor::new(before_u2.as_bytes()));
        assert_eq!(snap2.messages.len(), 2);
        assert_eq!(snap2.messages[0]["content"], "first");

        let before_u1 = filter_lines_before(&jsonl, "u1").unwrap();
        let snap1 = parse_snapshot(Cursor::new(before_u1.as_bytes()));
        assert!(snap1.messages.is_empty());
        assert!(before_u1.contains(r#""id":"mc1""#));
    }

    /// 「耗时」曾经一直是 0 秒：消息自带的 timestamp 是开始时刻，减用户消息还是 0
    #[test]
    fn stamps_completed_at_from_entry_time() {
        let mut msg = serde_json::json!({"role": "assistant", "timestamp": 1_000});
        attach_completed_at(&mut msg, Some("2026-01-01T00:00:10Z"));
        assert_eq!(msg["completedAt"], "2026-01-01T00:00:10Z");
        // 开始时刻不能被覆盖，别的逻辑还靠它排序
        assert_eq!(msg["timestamp"], 1_000);
    }

    #[test]
    fn skips_completed_at_without_entry_time() {
        let mut msg = serde_json::json!({"role": "user"});
        attach_completed_at(&mut msg, None);
        assert!(msg.get("completedAt").is_none());
    }

    /// 快照里每条消息都要带上落定时刻，否则「耗时」只能拿开始时刻算，永远是 0
    #[test]
    fn snapshot_messages_carry_completed_at() {
        let jsonl = [
            r#"{"type":"session","id":"s1","timestamp":"2026-01-01T00:00:00Z","cwd":"/tmp/demo"}"#,
            r#"{"type":"message","id":"m1","parentId":null,"timestamp":"2026-01-01T00:00:01Z","message":{"role":"user","content":"跑一下测试","timestamp":1767225601000}}"#,
            r#"{"type":"message","id":"m2","parentId":"m1","timestamp":"2026-01-01T00:00:48Z","message":{"role":"assistant","content":[{"type":"text","text":"好了"}],"timestamp":1767225602000}}"#,
        ]
        .join("\n");
        let snapshot = parse_snapshot(std::io::Cursor::new(jsonl));
        assert_eq!(snapshot.messages.len(), 2);
        assert_eq!(snapshot.messages[1]["completedAt"], "2026-01-01T00:00:48Z");
        // 开始时刻原样保留
        assert_eq!(snapshot.messages[1]["timestamp"], 1_767_225_602_000i64);
    }

    #[test]
    fn move_to_trash_creates_missing_trash_dir_and_preserves_duplicates() {
        let root = std::env::temp_dir().join("piazza-trash-test");
        let _ = std::fs::remove_dir_all(&root);
        let sessions = root.join("sessions");
        let trash = root.join("trash");
        std::fs::create_dir_all(&sessions).unwrap();
        let file = sessions.join("demo.jsonl");
        std::fs::write(&file, "{}\n").unwrap();

        super::move_to_trash(&file, &trash).unwrap();
        assert!(!file.exists());
        assert!(trash.join("demo.jsonl").exists());

        std::fs::write(&file, "{\"v\":2}\n").unwrap();
        super::move_to_trash(&file, &trash).unwrap();
        assert!(!file.exists());
        assert_eq!(std::fs::read_dir(&trash).unwrap().count(), 2);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_file_appends_session_info_and_preserves_chain() {
        let dir = std::env::temp_dir().join(format!("piazza-rename-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("demo.jsonl");
        let big = "x".repeat(4000);
        let initial = [
            r#"{"type":"session","id":"sess-root","timestamp":"2026-01-01T00:00:00Z","cwd":"/tmp/demo"}"#,
            r#"{"type":"message","id":"m1","parentId":null,"timestamp":"2026-01-01T00:00:01Z","message":{"role":"user","content":"旧问题"}}"#,
            &format!(
                r#"{{"type":"message","id":"m2","parentId":"m1","timestamp":"2026-01-01T00:00:02Z","message":{{"role":"assistant","content":[{{"type":"text","text":"{big}"}}]}}}}"#
            ),
        ]
        .join("\n");
        // 刻意不写结尾换行，验证追加时会自动补上换行
        std::fs::write(&file, initial).unwrap();

        let title = super::rename_file(&file, "  新的\n会话标题  ").unwrap();
        assert_eq!(title, "新的 会话标题");
        assert!(super::rename_file(&file, "   ").is_err());

        assert_eq!(
            super::session_names::latest(&file, "sess-root").as_deref(),
            Some("新的 会话标题")
        );
        let raw = std::fs::read_to_string(&file).unwrap();
        let snap = parse_snapshot(Cursor::new(raw.as_bytes()));
        assert_eq!(snap.session_name.as_deref(), Some("新的 会话标题"));
        assert_eq!(snap.messages.len(), 2);

        let last_line: serde_json::Value =
            serde_json::from_str(raw.lines().last().unwrap()).unwrap();
        assert_eq!(last_line["type"], "session_info");
        assert_eq!(last_line["parentId"], "m2");
        assert_eq!(last_line["name"], "新的 会话标题");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
