use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

const MAX_LOCAL_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Default)]
struct PreviewTarget {
    root_dir: Option<PathBuf>,
}

pub struct PreviewServer {
    port: u16,
    token: String,
    target: Arc<RwLock<PreviewTarget>>,
    listener: JoinHandle<()>,
}

impl PreviewServer {
    pub async fn start() -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|error| error.to_string())?;
        let port = listener.local_addr().map_err(|error| error.to_string())?.port();
        let token = generate_token();
        let target = Arc::new(RwLock::new(PreviewTarget::default()));
        let loop_token = token.clone();
        let loop_target = target.clone();
        let listener = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve_preview_conn(stream, loop_token.clone(), loop_target.clone()));
            }
        });
        Ok(Self { port, token, target, listener })
    }

    pub fn local_url(&self, path: &str, revision: u64) -> Result<String, String> {
        let file = resolve_local_html(path)?;
        let directory = file.parent().ok_or("无法读取 HTML 所在目录")?;
        let name = file.file_name().and_then(|name| name.to_str()).ok_or("HTML 文件名无效")?;
        let mut target = self.target.write().map_err(|error| error.to_string())?;
        target.root_dir = Some(directory.to_path_buf());
        Ok(format!("http://127.0.0.1:{}/{}/{}?v={revision}", self.port, self.token, percent_encode_segment(name)))
    }
}

impl Drop for PreviewServer {
    fn drop(&mut self) {
        self.listener.abort();
    }
}

fn generate_token() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut out = String::with_capacity(32);
    for idx in 0..4u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(idx);
        h.write_u64(ts);
        h.write_u32(std::process::id());
        out.push_str(&format!("{:08x}", h.finish() as u32));
    }
    out
}

fn resolve_local_html(path: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    let expanded = if let Some(rest) = trimmed.strip_prefix("~/") {
        dirs::home_dir()
            .ok_or_else(|| "无法定位用户主目录".to_string())?
            .join(rest)
    } else {
        PathBuf::from(trimmed)
    };
    let canonical = fs::canonicalize(&expanded).map_err(|e| format!("无法打开 HTML 文件：{e}"))?;
    if !canonical.is_file() {
        return Err("只能预览普通 HTML 文件".into());
    }
    let is_html = canonical
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"));
    if !is_html {
        return Err("仅支持预览 .html / .htm 文件".into());
    }
    Ok(canonical)
}

async fn serve_preview_conn(
    mut stream: TcpStream,
    token: String,
    target: Arc<RwLock<PreviewTarget>>,
) {
    let mut reader = BufReader::new(&mut stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).await.is_err() {
        return;
    }
    // 读完请求头，避免客户端提前收到 RST
    let mut header_line = String::new();
    for _ in 0..64 {
        header_line.clear();
        match reader.read_line(&mut header_line).await {
            Ok(0) | Err(_) => break,
            Ok(_) if header_line == "\r\n" || header_line == "\n" => break,
            Ok(_) => {}
        }
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("");
    if method != "GET" && method != "HEAD" {
        let _ = write_response(&mut stream, "405 Method Not Allowed", "text/plain", b"", true).await;
        return;
    }

    let path_only = raw_path.split('?').next().unwrap_or("");
    let prefix = format!("/{token}/");
    let Some(rel_encoded) = path_only.strip_prefix(&prefix) else {
        let _ = write_response(&mut stream, "404 Not Found", "text/plain", b"Not Found", method == "HEAD").await;
        return;
    };
    let rel_decoded = percent_decode(rel_encoded);
    let root_dir = target.read().ok().and_then(|g| g.root_dir.clone());
    let Some(root_dir) = root_dir else {
        let _ = write_response(&mut stream, "404 Not Found", "text/plain", b"No Preview Target", method == "HEAD").await;
        return;
    };

    let Some(file_path) = safe_join(&root_dir, &rel_decoded) else {
        let _ = write_response(&mut stream, "403 Forbidden", "text/plain", b"Forbidden", method == "HEAD").await;
        return;
    };

    let Ok(meta) = fs::metadata(&file_path) else {
        let _ = write_response(&mut stream, "404 Not Found", "text/plain", b"Not Found", method == "HEAD").await;
        return;
    };
    if !meta.is_file() || meta.len() > MAX_LOCAL_FILE_BYTES {
        let _ = write_response(&mut stream, "413 Payload Too Large", "text/plain", b"File Too Large", method == "HEAD").await;
        return;
    }

    let Ok(bytes) = fs::read(&file_path) else {
        let _ = write_response(&mut stream, "500 Internal Server Error", "text/plain", b"Read Error", method == "HEAD").await;
        return;
    };
    let mime = content_type_for(&file_path);
    let _ = write_response(&mut stream, "200 OK", mime, &bytes, method == "HEAD").await;
}

async fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    head_only: bool,
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if !head_only && !body.is_empty() {
        stream.write_all(body).await?;
    }
    stream.flush().await
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for b in segment.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut candidate = root.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(part) => candidate.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    let canonical = fs::canonicalize(candidate).ok()?;
    canonical.starts_with(root).then_some(canonical)
}

fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::{content_type_for, percent_decode, percent_encode_segment, safe_join};
    use std::fs;
    use std::path::Path;

    #[test]
    fn encodes_and_decodes_unicode_filename() {
        let name = "测试 报告#1.html";
        let encoded = percent_encode_segment(name);
        assert!(!encoded.contains(' '));
        assert!(!encoded.contains('#'));
        assert_eq!(percent_decode(&encoded), name);
    }

    #[test]
    fn blocks_path_traversal_outside_root() {
        let directory = tempfile::tempdir().unwrap();
        let dir = directory.path();
        let file = dir.join("index.html");
        fs::write(&file, "<h1>ok</h1>").unwrap();
        let root = fs::canonicalize(&dir).unwrap();

        assert!(safe_join(&root, "index.html").is_some());
        assert!(safe_join(&root, "../etc/passwd").is_none());
        assert!(safe_join(&root, "/etc/passwd").is_none());
    }

    #[test]
    fn resolves_common_mime_types() {
        assert_eq!(content_type_for(Path::new("a.html")), "text/html; charset=utf-8");
        assert_eq!(content_type_for(Path::new("a.css")), "text/css; charset=utf-8");
        assert_eq!(content_type_for(Path::new("a.js")), "application/javascript; charset=utf-8");
        assert_eq!(content_type_for(Path::new("a.png")), "image/png");
    }
}
