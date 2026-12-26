/// Preserve the provider's wording. Only shorten the collapsed preview.
pub struct ErrorDescription<'a> {
    pub title: String,
    pub detail: Option<&'a str>,
}

pub fn describe_error(raw: &str) -> ErrorDescription<'_> {
    let preview: String = raw
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(52)
        .collect();
    let folded = preview != raw;
    ErrorDescription {
        title: if folded {
            format!("{preview}…")
        } else {
            preview
        },
        detail: folded.then_some(raw),
    }
}
