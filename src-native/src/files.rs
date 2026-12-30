use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::external;

/// 不进入的目录。这些要么是构建产物、要么是依赖，命中了也不是用户想引用的文件。
const SKIP_DIRS: [&str; 14] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    ".next",
    ".nuxt",
    "vendor",
    "__pycache__",
    ".venv",
    "venv",
    ".cache",
    "coverage",
];

/// 遍历上限。大仓库全量走一遍会明显卡顿，而提及场景只需要靠前的若干条。
const MAX_VISITED: usize = 30_000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileHit {
    /// 相对项目根的路径
    pub path: String,
    /// 文件名，供列表加粗显示
    pub name: String,
    /// 所在目录的相对路径，根目录为空串
    pub dir: String,
}

/// 打分：越小越靠前。
///
/// 文件名命中优于路径中段命中，浅层目录优于深层——按 @ 提及的实际用法，
/// 用户想找的通常是自己刚写的那个文件，而不是深埋在子目录里的同名文件。
fn score(relative: &str, name: &str, query: &str) -> Option<usize> {
    if query.is_empty() {
        return Some(relative.matches('/').count());
    }

    let lower_name = name.to_lowercase();
    let lower_path = relative.to_lowercase();
    let depth = relative.matches('/').count();

    if let Some(pos) = lower_name.find(query) {
        return Some(pos + depth);
    }
    if lower_path.contains(query) {
        return Some(1000 + depth);
    }
    None
}

fn walk(
    root: &Path,
    dir: &Path,
    query: &str,
    visited: &mut usize,
    hits: &mut Vec<(usize, FileHit)>,
) {
    if *visited >= MAX_VISITED {
        return;
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in entries.filter_map(Result::ok) {
        if *visited >= MAX_VISITED {
            return;
        }
        *visited += 1;

        let path = entry.path();
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };

        // 隐藏文件与忽略目录一并跳过；.pi 这类配置目录不是提及的目标
        if name.starts_with('.') || SKIP_DIRS.contains(&name.as_str()) {
            continue;
        }

        if path.is_dir() {
            walk(root, &path, query, visited, hits);
            continue;
        }

        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();

        if let Some(s) = score(&relative, &name, query) {
            let dir = relative
                .rsplit_once('/')
                .map(|(d, _)| d.to_string())
                .unwrap_or_default();
            hits.push((
                s,
                FileHit {
                    path: relative,
                    name,
                    dir,
                },
            ));
        }
    }
}

/// 在项目内搜索文件。query 为空时返回浅层文件，作为「刚打开菜单」的默认列表。
pub fn search_files(cwd: &str, query: &str, limit: usize) -> Vec<FileHit> {
    let root = Path::new(cwd);
    if !root.is_dir() {
        return Vec::new();
    }

    let query = query.trim().to_lowercase();
    let mut hits: Vec<(usize, FileHit)> = Vec::new();
    let mut visited = 0usize;
    walk(root, root, &query, &mut visited, &mut hits);

    hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.path.cmp(&b.1.path)));
    hits.into_iter().take(limit).map(|(_, hit)| hit).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceEntry {
    pub name: String,
    pub path: String,
    pub directory: bool,
    pub size: Option<u64>,
}

/// Strip the workspace from a slash-normalized display path. An unrelated
/// path may have a multibyte character spanning the end of the prefix.
pub(crate) fn strip_workspace_prefix<'a>(path: &'a str, cwd: &str) -> Option<&'a str> {
    let cwd = cwd.replace('\\', "/");
    let cwd = cwd.strip_prefix("//?/").unwrap_or(&cwd);
    let cwd = cwd.trim_end_matches('/');
    if cwd.is_empty() {
        return None;
    }
    #[cfg(windows)]
    let rest = {
        let (prefix, rest) = path.split_at_checked(cwd.len())?;
        prefix.eq_ignore_ascii_case(cwd).then_some(rest)?
    };
    #[cfg(not(windows))]
    let rest = path.strip_prefix(cwd)?;
    Some(rest.strip_prefix('/')?.trim_start_matches('/'))
}

pub(crate) fn workspace_path(cwd: &str, path: &str) -> Result<PathBuf, String> {
    let relative = Path::new(path);
    if relative
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("只能访问项目内的相对路径".into());
    }
    let root = fs::canonicalize(cwd).map_err(|err| err.to_string())?;
    let resolved = fs::canonicalize(root.join(relative)).map_err(|err| err.to_string())?;
    if !resolved.starts_with(&root) {
        return Err("路径在项目目录之外".into());
    }
    Ok(resolved)
}

/// 浏览单层目录，点开子目录时再读取，避免大型项目一次性扫描。
pub fn list_workspace_dir(cwd: &str, path: &str) -> Result<Vec<WorkspaceEntry>, String> {
    let directory = workspace_path(cwd, path)?;
    let entries = fs::read_dir(directory).map_err(|err| err.to_string())?;
    let mut result = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') || SKIP_DIRS.contains(&name.as_str()) {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() || kind.is_file() {
            let directory = kind.is_dir();
            let entry_path = Path::new(path)
                .join(&name)
                .to_string_lossy()
                .replace('\\', "/");
            let size = (!directory)
                .then(|| entry.metadata().ok().map(|m| m.len()))
                .flatten();
            result.push(WorkspaceEntry {
                name,
                path: entry_path,
                directory,
                size,
            });
        }
    }
    result.sort_by(|a, b| {
        b.directory
            .cmp(&a.directory)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(result)
}

fn validate_entry_name(name: &str) -> Result<&str, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err("名称不能为空或为保留目录名".into());
    }
    if trimmed.contains(['/', '\\', '\0']) {
        return Err("名称不能包含路径分隔符".into());
    }
    if cfg!(windows)
        && (trimmed.contains(['<', '>', ':', '"', '|', '?', '*'])
            || trimmed.ends_with('.'))
    {
        return Err("名称包含 Windows 不允许的字符".into());
    }
    Ok(trimmed)
}

fn join_rel(parent: &str, name: &str) -> String {
    let parent = parent.trim_matches(['/', '\\']);
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{}/{name}", parent.replace('\\', "/"))
    }
}

/// 在工作区内创建新文件或新文件夹。
#[allow(dead_code)]
pub fn create_workspace_entry(
    cwd: &str,
    parent_rel: &str,
    name: &str,
    directory: bool,
) -> Result<String, String> {
    let clean = validate_entry_name(name)?;
    let parent = workspace_path(cwd, parent_rel)?;
    if !parent.is_dir() {
        return Err("目标父路径不是目录".into());
    }
    let dest = parent.join(clean);
    if dest.exists() {
        return Err("同名文件或目录已存在".into());
    }
    if directory {
        fs::create_dir(&dest).map_err(|err| err.to_string())?;
    } else {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest)
            .map_err(|err| err.to_string())?;
    }
    Ok(join_rel(parent_rel, clean))
}

/// 在工作区内重命名文件或目录。
#[allow(dead_code)]
pub fn rename_workspace_entry(cwd: &str, rel_path: &str, new_name: &str) -> Result<String, String> {
    if rel_path.trim().is_empty() {
        return Err("不能重命名项目根目录".into());
    }
    let clean = validate_entry_name(new_name)?;
    let source = workspace_path(cwd, rel_path)?;
    let root = fs::canonicalize(cwd).map_err(|err| err.to_string())?;
    if source == root {
        return Err("不能重命名项目根目录".into());
    }
    let parent = source.parent().ok_or("找不到父目录")?;
    let dest = parent.join(clean);
    let current_name = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let parent_rel = Path::new(rel_path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    if current_name == clean {
        return Ok(join_rel(&parent_rel, clean));
    }
    let case_only = current_name.eq_ignore_ascii_case(clean);
    if dest.exists() && !case_only {
        return Err("目标名称已存在".into());
    }
    fs::rename(&source, &dest).map_err(|err| err.to_string())?;
    Ok(join_rel(&parent_rel, clean))
}

/// 在工作区内删除文件或目录（拒绝删除项目根目录或越界路径）。
#[allow(dead_code)]
pub fn delete_workspace_entry(cwd: &str, rel_path: &str) -> Result<(), String> {
    if rel_path.trim().is_empty() {
        return Err("不能删除项目根目录".into());
    }
    let root = fs::canonicalize(cwd).map_err(|err| err.to_string())?;
    let target = workspace_path(cwd, rel_path)?;
    if target == root {
        return Err("不能删除项目根目录".into());
    }
    if target.is_dir() {
        fs::remove_dir_all(&target).map_err(|err| err.to_string())
    } else {
        fs::remove_file(&target).map_err(|err| err.to_string())
    }
}

/// 读取任意本地文件的内容，供正文里文件链接的「复制文件内容」用。
///
/// 与 `preview_workspace_file` 的区别：那个只能读项目内的相对路径（防止越权），
/// 这个要能读正文里出现的任意绝对路径——链接本身就是模型给出的，
/// 用户点「复制内容」就是明确要看那个文件。仍然限大小与文本类型。
pub fn read_any_file(path: &str) -> Result<String, String> {
    const MAX_BYTES: u64 = 512 * 1024;
    let file = external::expand_home(path);
    read_utf8_file(&file, MAX_BYTES, "文件超过 512 KB，无法复制内容")
}

pub fn preview_workspace_file(cwd: &str, path: &str) -> Result<String, String> {
    const MAX_BYTES: u64 = 512 * 1024;
    let file = workspace_path(cwd, path)?;
    read_utf8_file(&file, MAX_BYTES, "文件超过 512 KB，请使用系统应用打开")
}

/// 读取本地 HTML 文件供右侧内置浏览器预览（支持 `~/` 与绝对路径，限制 4 MB）。
pub fn read_html_preview(path: &str) -> Result<String, String> {
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    let expanded = if let Some(rest) = path.strip_prefix("~/") {
        dirs::home_dir()
            .ok_or_else(|| "无法定位用户主目录".to_string())?
            .join(rest)
    } else {
        PathBuf::from(path)
    };
    let resolved = fs::canonicalize(&expanded).map_err(|err| err.to_string())?;
    let is_html = resolved
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"));
    if !is_html {
        return Err("仅支持预览 HTML 文件".into());
    }
    read_utf8_file(
        &resolved,
        MAX_BYTES,
        "HTML 文件超过 4 MB，请使用系统浏览器打开",
    )
}

fn read_utf8_file(file: &Path, max_bytes: u64, too_large_msg: &str) -> Result<String, String> {
    if !file.is_file() {
        return Err("只能预览普通文件".into());
    }
    let mut data = Vec::new();
    File::open(file)
        .and_then(|f| f.take(max_bytes + 1).read_to_end(&mut data))
        .map_err(|err| err.to_string())?;
    if data.len() as u64 > max_bytes {
        return Err(too_large_msg.into());
    }
    if data.contains(&0) {
        return Err("该文件不是可预览文本".into());
    }
    String::from_utf8(data).map_err(|_| "该文件不是 UTF-8 文本".into())
}

#[cfg(test)]
mod tests {
    use super::{list_workspace_dir, preview_workspace_file, score};

    #[test]
    fn workspace_browses_and_previews_its_own_files() {
        let root = env!("CARGO_MANIFEST_DIR");
        let files = list_workspace_dir(root, "").unwrap();
        assert!(files
            .iter()
            .any(|entry| entry.path == "src" && entry.directory));
        let content = preview_workspace_file(root, "Cargo.toml").unwrap();
        assert!(content.starts_with("[package]"));
        assert!(preview_workspace_file(root, "src").is_err());
        assert!(preview_workspace_file(root, "../package.json").is_err());
        assert!(preview_workspace_file(root, "/etc/hosts").is_err());
    }

    #[test]
    fn ranks_filename_match_before_path_match() {
        let by_name = score("src/page.tsx", "page.tsx", "page").unwrap();
        let by_path = score("page/index.tsx", "index.tsx", "page").unwrap();
        assert!(by_name < by_path);
    }

    /// 同样命中文件名时，浅层的优先
    #[test]
    fn prefers_shallow_paths() {
        let shallow = score("app.ts", "app.ts", "app").unwrap();
        let deep = score("a/b/c/app.ts", "app.ts", "app").unwrap();
        assert!(shallow < deep);
    }

    #[test]
    fn returns_none_when_no_match() {
        assert!(score("src/page.tsx", "page.tsx", "zzz").is_none());
    }

    #[test]
    fn empty_query_ranks_by_depth() {
        assert!(score("a.ts", "a.ts", "").unwrap() < score("a/b/c.ts", "c.ts", "").unwrap());
    }

    /// 「复制文件内容」要能读项目外的绝对路径（正文链接常指向 /Applications 之类）
    #[test]
    fn reads_absolute_file_outside_workspace() {
        let dir = std::env::temp_dir().join("piazza-read-any");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("note.md");
        std::fs::write(&file, "# 标题\n正文").unwrap();

        let text = super::read_any_file(file.to_str().unwrap()).expect("应能读取");
        assert!(text.contains("正文"));
    }

    /// 目录不能当文件读
    #[test]
    fn rejects_directory_as_file() {
        let dir = std::env::temp_dir().join("piazza-read-dir");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(super::read_any_file(dir.to_str().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn creates_renames_and_deletes_workspace_entries_safely() {
        let dir = std::env::temp_dir().join(format!("piazza-ws-ops-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap();

        let folder = super::create_workspace_entry(cwd, "", "docs", true).unwrap();
        assert_eq!(folder, "docs");
        let file = super::create_workspace_entry(cwd, "docs", "note.md", false).unwrap();
        assert_eq!(file, "docs/note.md");
        assert!(super::create_workspace_entry(cwd, "docs", "note.md", false).is_err());
        assert!(super::create_workspace_entry(cwd, "docs", "../escape.txt", false).is_err());

        let renamed = super::rename_workspace_entry(cwd, "docs/note.md", "guide.md").unwrap();
        assert_eq!(renamed, "docs/guide.md");
        assert!(dir.join("docs").join("guide.md").is_file());
        assert!(super::rename_workspace_entry(cwd, "", "other").is_err());

        let entries = list_workspace_dir(cwd, "docs").unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "docs/guide.md");
        assert_eq!(entries[0].size, Some(0));

        super::delete_workspace_entry(cwd, "docs/guide.md").unwrap();
        assert!(!dir.join("docs").join("guide.md").exists());
        super::delete_workspace_entry(cwd, "docs").unwrap();
        assert!(!dir.join("docs").exists());
        assert!(super::delete_workspace_entry(cwd, "").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 量一次全项目扫描的耗时，确认 @ 提及在每键调用下不会成为瓶颈
    #[test]
    #[ignore]
    fn bench_search_project() {
        let cwd = std::env::var("BENCH_CWD").unwrap_or_else(|_| ".".into());
        for query in ["", "a", "app", "router"] {
            let t = std::time::Instant::now();
            let hits = super::search_files(&cwd, query, 40);
            println!("query={query:8} hits={:3} {:?}", hits.len(), t.elapsed());
        }
    }
}
