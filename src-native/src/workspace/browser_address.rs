use std::path::{Path, PathBuf};

use url::Url;

use super::file_pane::is_html;
use crate::browser_preview::PreviewServer;

pub struct Resolved {
    pub webview_url: String,
    pub display_url: String,
    pub local_file: Option<PathBuf>,
}

#[derive(Default)]
pub struct Address {
    preview: Option<(PreviewServer, tokio::runtime::Runtime)>,
    preview_url: Option<String>,
}

impl Address {
    pub fn preview_url(&self) -> Option<&str> {
        self.preview_url.as_deref()
    }

    pub fn resolve(&mut self, cwd: &str, raw: &str) -> Result<Resolved, String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err("请输入网址或 HTML 路径。".into());
        }
        if let Some(file_path) = parse_local_file_input(cwd, raw) {
            return self.local(&file_path);
        }
        let url = if raw.contains("://") {
            raw.to_owned()
        } else {
            format!("https://{raw}")
        };
        if !is_web(&url) {
            return Err("请输入 HTTP、HTTPS 网址或本地 HTML 路径。".into());
        }
        self.preview_url = None;
        Ok(Resolved {
            webview_url: url.clone(),
            display_url: url,
            local_file: None,
        })
    }

    fn local(&mut self, path: &Path) -> Result<Resolved, String> {
        if self.preview.is_none() {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .map_err(|error| error.to_string())?;
            let server = runtime.block_on(PreviewServer::start())?;
            self.preview = Some((server, runtime));
        }
        let canonical = std::fs::canonicalize(path)
            .map(|p| dunce::simplified(&p).to_path_buf())
            .unwrap_or_else(|_| dunce::simplified(path).to_path_buf());
        let url = self
            .preview
            .as_ref()
            .ok_or("本地预览未启动")?
            .0
            .local_url(&canonical.to_string_lossy(), 0)?;
        self.preview_url = Some(url.clone());
        let display_url = file_url(&canonical).unwrap_or_else(|| canonical.to_string_lossy().into_owned());
        Ok(Resolved {
            webview_url: url,
            display_url,
            local_file: Some(canonical),
        })
    }
}

/// Converts a local path to a browser-openable `file:///` URL (copy-pasteable into any browser).
pub fn file_url(path: &Path) -> Option<String> {
    let clean = std::fs::canonicalize(path)
        .map(|p| dunce::simplified(&p).to_path_buf())
        .unwrap_or_else(|_| dunce::simplified(path).to_path_buf());
    Url::from_file_path(&clean).ok().map(String::from)
}

/// Parses `file:///...`, absolute paths, `~/...`, or workspace-relative `.html/.htm` paths.
pub fn parse_local_file_input(cwd: &str, raw: &str) -> Option<PathBuf> {
    let raw = raw.trim();
    if raw.starts_with("file://") {
        let parsed = Url::parse(raw).ok()?;
        let path = parsed.to_file_path().ok()?;
        return is_html(&path.to_string_lossy()).then_some(path);
    }
    if is_web(raw) || !is_html(raw) {
        return None;
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        return Some(dirs::home_dir()?.join(rest));
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    let relative = Path::new(cwd).join(path);
    relative.is_file().then_some(relative)
}

/// Returns the workspace-relative path of `abs` if it lives inside `cwd`.
pub fn workspace_relative(cwd: &str, abs: &Path) -> Option<String> {
    let root = std::fs::canonicalize(cwd)
        .map(|p| dunce::simplified(&p).to_path_buf())
        .unwrap_or_else(|_| PathBuf::from(cwd));
    let target = std::fs::canonicalize(abs)
        .map(|p| dunce::simplified(&p).to_path_buf())
        .unwrap_or_else(|_| dunce::simplified(abs).to_path_buf());
    target
        .strip_prefix(&root)
        .ok()
        .map(|rel| rel.to_string_lossy().replace('\\', "/"))
}

pub fn is_web(input: &str) -> bool {
    Url::parse(input)
        .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_html_displays_copyable_file_url_and_roundtrips() {
        let dir = tempfile::tempdir().unwrap();
        let html = dir.path().join("pelican.html");
        std::fs::write(&html, "<h1>hi</h1>").unwrap();
        let cwd = dir.path().to_string_lossy().into_owned();

        let mut addr = Address::default();
        let first = addr.resolve(&cwd, "pelican.html").unwrap();
        assert!(first.webview_url.starts_with("http://127.0.0.1:"));
        assert!(
            first.display_url.starts_with("file:///"),
            "expected browser-copyable file:/// URL, got {}",
            first.display_url
        );
        assert!(first.display_url.ends_with("/pelican.html"));
        assert_eq!(
            workspace_relative(&cwd, first.local_file.as_deref().unwrap()).as_deref(),
            Some("pelican.html")
        );

        // Pasting the displayed `file:///` URL back into the address bar resolves cleanly.
        let second = addr.resolve(&cwd, &first.display_url).unwrap();
        assert_eq!(second.display_url, first.display_url);
        assert!(second.local_file.is_some());
    }
}
