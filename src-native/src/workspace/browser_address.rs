use std::path::Path;

use url::Url;

use super::file_pane::is_html;
use crate::browser_preview::PreviewServer;

#[derive(Default)]
pub struct Address {
    preview: Option<(PreviewServer, tokio::runtime::Runtime)>,
    preview_url: Option<String>,
}

impl Address {
    pub fn preview_url(&self) -> Option<&str> {
        self.preview_url.as_deref()
    }

    pub fn resolve(&mut self, cwd: &str, raw: &str) -> Result<String, String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err("请输入网址或 HTML 路径。".into());
        }
        let path = Path::new(raw);
        let relative = Path::new(cwd).join(path);
        if !is_web(raw)
            && is_html(raw)
            && (path.is_absolute() || raw.starts_with("~/") || relative.is_file())
        {
            let resolved = if path.is_absolute() || raw.starts_with("~/") {
                raw.into()
            } else {
                relative.to_string_lossy().into_owned()
            };
            return self.local(&resolved);
        }
        let url = if raw.contains("://") {
            raw.to_owned()
        } else {
            format!("https://{raw}")
        };
        if !is_web(&url) {
            return Err("请输入 HTTP 或 HTTPS 网址。".into());
        }
        self.preview_url = None;
        Ok(url)
    }

    fn local(&mut self, path: &str) -> Result<String, String> {
        if self.preview.is_none() {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .map_err(|error| error.to_string())?;
            let server = runtime.block_on(PreviewServer::start())?;
            self.preview = Some((server, runtime));
        }
        let url = self
            .preview
            .as_ref()
            .ok_or("本地预览未启动")?
            .0
            .local_url(path, 0)?;
        self.preview_url = Some(url.clone());
        Ok(url)
    }
}

pub fn is_web(input: &str) -> bool {
    Url::parse(input)
        .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host_str().is_some())
}
