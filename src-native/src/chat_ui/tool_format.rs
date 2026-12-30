#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolKind {
    Command,
    Read,
    Search,
    List,
    Edit,
    WebSearch,
    Web,
    Subagent,
    Other,
}

pub fn integration_source(tool_name: &str) -> Option<&str> {
    let rest = tool_name.strip_prefix("mcp__")?;
    let (source, _) = rest.split_once("__")?;
    (!source.is_empty()).then_some(source)
}

pub fn integration_summary(names: &[&str]) -> Option<String> {
    let mut sources: Vec<&str> = Vec::new();
    for name in names {
        if let Some(src) = integration_source(name)
            && !sources.contains(&src)
        {
            sources.push(src);
        }
    }
    if sources.is_empty() {
        return None;
    }
    let mut actions = String::new();
    if names.iter().any(|n| {
        let lower = n.to_ascii_lowercase();
        lower == "read"
            || lower == "read_file"
            || lower.starts_with("read_")
            || lower.ends_with("_read")
            || lower.ends_with("_read_file")
            || lower.contains("_read_")
    }) {
        actions.push_str("读取文件");
    }
    if names.iter().any(|n| {
        let lower = n.to_ascii_lowercase();
        lower.contains("bash")
            || lower.contains("exec")
            || lower.contains("run_code")
            || lower.contains("run_command")
    }) {
        actions.push_str("运行了命令");
    }
    Some(format!("已使用 {} 集成{actions}", sources.join("、")))
}

pub fn tool_verb(name: &str, running: bool) -> String {
    let pair = match name {
        "bash" | "powershell" => Some(("正在运行", "已运行")),
        "read" => Some(("正在读取", "已读取")),
        "write" => Some(("正在写入", "已写入")),
        "edit" => Some(("正在编辑", "已编辑")),
        "glob" | "find" => Some(("正在查找", "已查找")),
        "grep" => Some(("正在搜索", "已搜索")),
        "list" | "ls" => Some(("正在列出", "已列出")),
        "fetch" | "web_fetch" | "fetch_content" => Some(("正在访问网页", "已访问网页")),
        "web_search" | "search_web" => Some(("正在搜索网页", "已搜索网页")),
        "piazza_update_plan" | "todo" => Some(("正在更新清单", "已更新清单")),
        "memory_write" => Some(("正在记住", "已记住")),
        "memory_read" => Some(("正在回忆", "已读取记忆")),
        "memory_search" => Some(("正在检索记忆", "已检索记忆")),
        "memory_delete" => Some(("正在遗忘", "已删除记忆")),
        "session_search" => Some(("正在检索历史会话", "已检索历史会话")),
        "session_read" => Some(("正在读取引用会话", "已读取引用会话")),
        "spawn_subagent" | "subagent" => Some(("正在运行子代理", "子代理已完成")),
        "swarm_spawn" => Some(("正在派出工蜂", "已派出工蜂")),
        "swarm_tasks" => Some(("正在更新蜂巢任务", "已更新蜂巢任务")),
        "board_post" => Some(("正在发布留言", "已发布留言")),
        "board_read" => Some(("正在读取留言板", "已读取留言板")),
        "swarm_land" => Some(("正在落地工蜂改动", "已落地工蜂改动")),
        "swarm_remove" => Some(("正在退役工蜂", "已退役工蜂")),
        "swarm_end" => Some(("正在结束蜂巢", "已结束蜂巢")),
        _ => None,
    };
    match pair {
        Some((r, d)) => (if running { r } else { d }).to_owned(),
        None => {
            if running {
                format!("正在 {name}")
            } else {
                format!("已 {name}")
            }
        }
    }
}

pub fn tool_title(name: &str) -> &str {
    match name {
        "bash" | "powershell" => "Shell",
        "read" => "读取文件",
        "write" => "写入文件",
        "edit" => "编辑文件",
        "glob" | "find" => "查找文件",
        "grep" => "搜索内容",
        "list" | "ls" => "列出目录",
        "web_search" | "search_web" => "搜索网页",
        "fetch" | "web_fetch" | "fetch_content" => "访问网页",
        "memory_write" => "写入记忆",
        "memory_read" => "读取记忆",
        "memory_search" => "检索记忆",
        "memory_delete" => "删除记忆",
        "session_search" => "检索历史会话",
        "session_read" => "读取引用会话",
        "spawn_subagent" | "subagent" => "子代理",
        "swarm_spawn" => "派出工蜂",
        "swarm_tasks" => "蜂巢任务",
        "board_post" => "蜂巢留言",
        "board_read" => "读取留言板",
        "swarm_land" => "落地改动",
        "swarm_remove" => "退役工蜂",
        "swarm_end" => "结束蜂巢",
        other => other,
    }
}

pub fn tool_kind(name: &str) -> ToolKind {
    match name {
        "bash" | "powershell" => ToolKind::Command,
        "read" | "memory_read" | "session_read" => ToolKind::Read,
        "grep" | "glob" | "find" | "memory_search" | "session_search" => ToolKind::Search,
        "list" | "ls" => ToolKind::List,
        "edit" | "write" | "multi_edit" | "apply_patch" | "memory_write" | "memory_delete" => {
            ToolKind::Edit
        }
        "web_search" | "search_web" => ToolKind::WebSearch,
        "fetch" | "web_fetch" | "fetch_content" => ToolKind::Web,
        "spawn_subagent" | "subagent" | "swarm_spawn" | "swarm_tasks" | "board_post"
        | "board_read" | "swarm_land" | "swarm_remove" | "swarm_end" => ToolKind::Subagent,
        _ => ToolKind::Other,
    }
}

pub fn summarize_group(names: &[&str]) -> String {
    let mut counts = [0usize; 9];
    for name in names {
        let idx = match tool_kind(name) {
            ToolKind::Read => 0,
            ToolKind::Search => 1,
            ToolKind::List => 2,
            ToolKind::Edit => 3,
            ToolKind::Command => 4,
            ToolKind::WebSearch => 5,
            ToolKind::Web => 6,
            ToolKind::Subagent => 7,
            ToolKind::Other => 8,
        };
        counts[idx] += 1;
    }
    let templates: [(usize, &str, &str); 9] = [
        (0, "读取 ", " 个文件"),
        (1, "搜索 ", " 次"),
        (2, "列出 ", " 次目录"),
        (3, "编辑 ", " 个文件"),
        (4, "运行 ", " 条命令"),
        (5, "搜索 ", " 次网页"),
        (6, "访问 ", " 个网页"),
        (7, "运行 ", " 个子代理"),
        (8, "调用 ", " 次工具"),
    ];
    let parts: Vec<String> = templates
        .into_iter()
        .filter(|(i, _, _)| counts[*i] > 0)
        .map(|(i, pre, suf)| format!("{pre}{}{suf}", counts[i]))
        .collect();
    format!("已{}", parts.join("，"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_search_and_fetch_summaries_distinguish_searching_from_fetching() {
        assert_eq!(tool_verb("web_search", true), "正在搜索网页");
        assert_eq!(tool_verb("web_search", false), "已搜索网页");
        assert_eq!(tool_verb("fetch_content", false), "已访问网页");
        assert_eq!(
            summarize_group(&["bash", "web_search", "web_search"]),
            "已运行 1 条命令，搜索 2 次网页"
        );
        assert_eq!(
            summarize_group(&["web_search", "fetch"]),
            "已搜索 1 次网页，访问 1 个网页"
        );
    }
}
