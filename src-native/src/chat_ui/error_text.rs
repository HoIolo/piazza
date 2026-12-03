use serde_json::Value;

pub struct ErrorDescription {
    pub title: String,
    pub detail: Option<String>,
    pub request_id: Option<String>,
    pub aborted: bool,
}

fn status_hint(status: &str) -> &'static str {
    match status {
        "400" => "请求不被模型接受",
        "401" => "认证失败，检查 API Key",
        "403" => "无权访问该模型",
        "404" => "模型或接口不存在，检查模型 ID 与 baseUrl",
        "408" => "请求超时",
        "429" => "请求过于频繁，或已达该 provider 的用量上限",
        "500" => "模型服务内部错误",
        "502" => "模型服务网关错误",
        "503" => "模型服务暂不可用",
        "529" => "模型服务过载",
        _ => "请求失败",
    }
}

fn code_hint(code: &str) -> Option<&'static str> {
    Some(match code {
        "model_not_found" => "模型不存在或当前无可用渠道",
        "invalid_api_key" => "API Key 无效",
        "insufficient_quota" => "额度不足",
        "context_length_exceeded" => "上下文超出该模型上限",
        "rate_limit_exceeded" => "请求过于频繁",
        "FreeUsageLimitError" => "已达免费额度上限",
        _ => return None,
    })
}

fn contains_word_aborted(text: &str) -> bool {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == "aborted")
}

fn split_status(text: &str) -> Option<(&str, &str)> {
    let bytes = text.as_bytes();
    if bytes.len() < 4 || !bytes[..3].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let status = &text[..3];
    let rest = text[3..].trim_start();
    let rest = rest.strip_prefix(':').unwrap_or(rest).trim_start();
    if rest.is_empty() {
        return None;
    }
    Some((status, rest))
}

fn parse_upstream(raw: &str) -> (Option<String>, Option<String>) {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return (None, None);
    };
    let node = val.get("error").filter(|v| v.is_object()).unwrap_or(&val);
    let pick = |k: &str| {
        node.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    (pick("message"), pick("code").or_else(|| pick("type")))
}

fn strip_request_id(body: &str) -> (String, Option<String>) {
    let lower = body.to_ascii_lowercase();
    if let Some(start) = lower.find("(request id:")
        && let Some(end_rel) = body[start..].find(')')
    {
        let inner = body[start + "(request id:".len()..start + end_rel].trim();
        let cleaned = format!(
            "{}{}",
            body[..start].trim_end(),
            &body[start + end_rel + 1..]
        );
        return (cleaned.trim().to_owned(), Some(inner.to_owned()));
    }
    (body.trim().to_owned(), None)
}

/// Exact port of React `blocks/errorText.ts`: parses HTTP status, upstream JSON, request id, abort.
pub fn describe_error(raw: &str) -> ErrorDescription {
    let text = raw.trim();
    if contains_word_aborted(text) {
        return ErrorDescription {
            title: "已停止".into(),
            detail: None,
            request_id: None,
            aborted: true,
        };
    }
    let Some((status, rest)) = split_status(text) else {
        return ErrorDescription {
            title: text.to_owned(),
            detail: None,
            request_id: None,
            aborted: false,
        };
    };
    let (msg, code) = parse_upstream(rest);
    let body = msg.unwrap_or_else(|| rest.to_owned());
    let (cleaned, request_id) = strip_request_id(&body);
    let hint = code
        .as_deref()
        .and_then(code_hint)
        .unwrap_or_else(|| status_hint(status));
    ErrorDescription {
        title: format!("{hint}（{status}）"),
        detail: (!cleaned.is_empty()).then_some(cleaned),
        request_id,
        aborted: false,
    }
}
