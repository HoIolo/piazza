use std::borrow::Cow;

/// Stabilizes partial Markdown while streaming so users never see raw `**`, `` ` ``, `~~`,
/// bare heading `#`, or half-typed `[label](https://...` syntax flickering and reflowing lines.
pub fn stabilize_streaming(source: &str) -> Cow<'_, str> {
    if source.is_empty() {
        return Cow::Borrowed(source);
    }
    let mut in_fence = false;
    let mut fence_char = '`';
    let mut fence_len = 0usize;
    let mut last_para_start = 0usize;
    let mut offset = 0usize;

    for raw_line in source.split_inclusive('\n') {
        let line = raw_line.trim_end_matches(['\r', '\n']);
        let trimmed = line.trim_start();
        if let Some((ch, count)) = fence_prefix(trimmed) {
            if !in_fence {
                in_fence = true;
                fence_char = ch;
                fence_len = count;
            } else if ch == fence_char && count >= fence_len && trimmed[count..].trim().is_empty() {
                in_fence = false;
                last_para_start = offset + raw_line.len();
            }
        } else if !in_fence && trimmed.is_empty() {
            last_para_start = offset + raw_line.len();
        }
        offset += raw_line.len();
    }

    if in_fence {
        // Inside an open code fence: suppress lone trailing backtick/tilde line while closing fence streams.
        let last_nl = source.rfind('\n').map_or(0, |i| i + 1);
        let tail = source[last_nl..].trim_start();
        if !tail.is_empty() && tail.len() < fence_len && tail.chars().all(|c| c == fence_char) {
            return Cow::Owned(source[..last_nl].to_owned());
        }
        return Cow::Borrowed(source);
    }

    let mut out = source.to_owned();

    // 1. Suppress bare block-start markers on the trailing line until real content arrives.
    let last_nl = out.rfind('\n').map_or(0, |i| i + 1);
    let tail_trimmed = out[last_nl..].trim_start();
    if is_bare_block_prefix(tail_trimmed) {
        out.truncate(last_nl);
        return Cow::Owned(out);
    }

    // 2. Stabilize incomplete inline link `[label](url...` at the end of the active paragraph.
    if let Some(fixed) = fix_incomplete_link(&out, last_para_start) {
        out = fixed;
    }

    // 3. Auto-close unclosed inline code / bold / strikethrough / italic in the active paragraph.
    let active = &out[last_para_start.min(out.len())..];
    let mut in_code = false;
    let mut bold_open = false;
    let mut strike_open = false;
    let mut italic_open = false;
    let bytes = active.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'`' {
            in_code = !in_code;
            i += 1;
            continue;
        }
        if in_code {
            i += 1;
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'*' {
            bold_open = !bold_open;
            i += 2;
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'~' && bytes[i + 1] == b'~' {
            strike_open = !strike_open;
            i += 2;
            continue;
        }
        if bytes[i] == b'*' {
            // Avoid treating list bullet `* ` at line start as italic.
            let at_line_start = i == 0 || bytes[i - 1] == b'\n';
            let followed_by_space = i + 1 < bytes.len() && bytes[i + 1] == b' ';
            if !(at_line_start && followed_by_space) {
                italic_open = !italic_open;
            }
            i += 1;
            continue;
        }
        i += 1;
    }

    // Strip dangling bare marker characters right at the end with no content after them.
    if in_code && out.ends_with('`') {
        out.pop();
        return Cow::Owned(out);
    }
    if !in_code {
        if bold_open && out.ends_with("**") {
            out.truncate(out.len() - 2);
            bold_open = false;
        } else if strike_open && out.ends_with("~~") {
            out.truncate(out.len() - 2);
            strike_open = false;
        } else if italic_open && out.ends_with('*') && !out.ends_with("**") {
            out.pop();
            italic_open = false;
        } else if !bold_open && out.ends_with('*') && out.len() >= 2 && !out.ends_with("**") {
            // Possible first `*` of a closing `**` or opening `**`: leave if valid italic, else trim lone trailing `*` after whitespace.
            if out[..out.len() - 1].ends_with([' ', '\n', '，', '。', '：']) {
                out.pop();
            }
        }
    }

    if in_code {
        out.push('`');
    }
    if italic_open {
        out.push('*');
    }
    if strike_open {
        out.push_str("~~");
    }
    if bold_open {
        out.push_str("**");
    }
    Cow::Owned(out)
}

fn fence_prefix(trimmed: &str) -> Option<(char, usize)> {
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = trimmed.chars().take_while(|&c| c == first).count();
    (count >= 3).then_some((first, count))
}

fn is_bare_block_prefix(trimmed: &str) -> bool {
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.len() <= 6 && trimmed.chars().all(|c| c == '#') {
        return true;
    }
    matches!(trimmed, "`" | "``" | "```" | "~" | "~~" | "~~~" | "-" | "*" | "+" | ">")
}

fn fix_incomplete_link(text: &str, para_start: usize) -> Option<String> {
    let active = &text[para_start.min(text.len())..];
    let sep = active.rfind("](")?;
    if active[sep + 2..].contains(')') {
        return None;
    }
    let open = active[..sep].rfind('[')?;
    if active[open + 1..sep].contains('\n') {
        return None;
    }
    let is_image = open > 0 && active.as_bytes()[open - 1] == b'!';
    let cut = if is_image { open - 1 } else { open };
    let label = if is_image { "" } else { &active[open + 1..sep] };
    let mut fixed = String::with_capacity(text.len());
    fixed.push_str(&text[..para_start + cut]);
    fixed.push_str(label);
    Some(fixed)
}
