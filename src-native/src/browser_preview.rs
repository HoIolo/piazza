use std::collections::hash_map::RandomState;
use std::fs::{self, File};
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

const MAX_LOCAL_FILE_BYTES: u64 = 16 * 1024 * 1024;
const STREAM_CHUNK_BYTES: usize = 64 * 1024;
const MEDIA_PLAYER_ROUTE: &str = "__piazza_media__/player";
const MEDIA_STREAM_ROUTE: &str = "__piazza_media__/stream";

#[derive(Default)]
struct PreviewTarget {
    root_dir: Option<PathBuf>,
    media_file: Option<PathBuf>,
}

pub struct PreviewServer {
    port: u16,
    token: String,
    target: Arc<RwLock<PreviewTarget>>,
    listener: JoinHandle<()>,
}

impl PreviewServer {
    pub async fn start() -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|error| error.to_string())?;
        let port = listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .port();
        let token = generate_token();
        let target = Arc::new(RwLock::new(PreviewTarget::default()));
        let loop_token = token.clone();
        let loop_target = target.clone();
        let listener = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve_preview_conn(
                    stream,
                    loop_token.clone(),
                    loop_target.clone(),
                ));
            }
        });
        Ok(Self {
            port,
            token,
            target,
            listener,
        })
    }

    pub fn local_url(&self, path: &str, revision: u64) -> Result<String, String> {
        let file = resolve_local_html(path)?;
        let directory = file.parent().ok_or("无法读取 HTML 所在目录")?;
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("HTML 文件名无效")?;
        let mut target = self.target.write().map_err(|error| error.to_string())?;
        target.root_dir = Some(directory.to_path_buf());
        Ok(format!(
            "http://127.0.0.1:{}/{}/{}?v={revision}",
            self.port,
            self.token,
            percent_encode_segment(name)
        ))
    }

    pub fn media_player_url(
        &self,
        path: &Path,
        dark: bool,
        revision: u64,
    ) -> Result<String, String> {
        let canonical =
            fs::canonicalize(path).map_err(|e| format!("无法打开媒体文件：{e}"))?;
        if !canonical.is_file() {
            return Err("只能播放普通媒体文件".into());
        }
        if !is_video_path(&canonical) && !is_audio_path(&canonical) {
            return Err("暂不支持内置播放此格式".into());
        }
        let mut target = self.target.write().map_err(|error| error.to_string())?;
        target.media_file = Some(canonical);
        let theme = if dark { 1 } else { 0 };
        Ok(format!(
            "http://127.0.0.1:{}/{}/{MEDIA_PLAYER_ROUTE}?dark={theme}&v={revision}",
            self.port, self.token
        ))
    }

    pub fn clear_media(&self) {
        if let Ok(mut target) = self.target.write() {
            target.media_file = None;
        }
    }
}

impl Drop for PreviewServer {
    fn drop(&mut self) {
        self.listener.abort();
    }
}

pub fn is_video_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "mp4" | "m4v" | "mov" | "webm" | "ogv" | "mkv" | "avi"
            )
        })
}

pub fn is_audio_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "mp3" | "wav" | "m4a" | "aac" | "ogg" | "flac"
            )
        })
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
    // 读完请求头，避免客户端提前收到 RST，同时提取 Range 头用于媒体流式播放。
    let mut range_header = None;
    let mut header_line = String::new();
    for _ in 0..64 {
        header_line.clear();
        match reader.read_line(&mut header_line).await {
            Ok(0) | Err(_) => break,
            Ok(_) if header_line == "\r\n" || header_line == "\n" => break,
            Ok(_) => {
                if let Some((name, val)) = header_line.split_once(':')
                    && name.trim().eq_ignore_ascii_case("range")
                {
                    range_header = Some(val.trim().to_owned());
                }
            }
        }
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("");
    if method != "GET" && method != "HEAD" {
        let _ = write_response(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain",
            b"",
            true,
        )
        .await;
        return;
    }
    let head_only = method == "HEAD";

    let (path_only, query) = raw_path.split_once('?').unwrap_or((raw_path, ""));
    let prefix = format!("/{token}/");
    let Some(rel_encoded) = path_only.strip_prefix(&prefix) else {
        let _ = write_response(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"Not Found",
            head_only,
        )
        .await;
        return;
    };

    if rel_encoded == MEDIA_PLAYER_ROUTE {
        let media = target.read().ok().and_then(|g| g.media_file.clone());
        let Some(media_path) = media else {
            let _ = write_response(
                &mut stream,
                "404 Not Found",
                "text/plain",
                b"No Media Target",
                head_only,
            )
            .await;
            return;
        };
        let dark = query_param(query, "dark") == Some("1");
        let rev = query_param(query, "v").unwrap_or("0");
        let stream_url = format!("/{token}/{MEDIA_STREAM_ROUTE}?v={rev}");
        let html = build_media_player_html(&media_path, &stream_url, dark);
        let _ = write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            html.as_bytes(),
            head_only,
        )
        .await;
        return;
    }

    if rel_encoded == MEDIA_STREAM_ROUTE {
        let media = target.read().ok().and_then(|g| g.media_file.clone());
        let Some(media_path) = media else {
            let _ = write_response(
                &mut stream,
                "404 Not Found",
                "text/plain",
                b"No Media Target",
                head_only,
            )
            .await;
            return;
        };
        serve_streamed_file(&mut stream, &media_path, range_header.as_deref(), head_only).await;
        return;
    }

    let rel_decoded = percent_decode(rel_encoded);
    let root_dir = target.read().ok().and_then(|g| g.root_dir.clone());
    let Some(root_dir) = root_dir else {
        let _ = write_response(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"No Preview Target",
            head_only,
        )
        .await;
        return;
    };

    let Some(file_path) = safe_join(&root_dir, &rel_decoded) else {
        let _ = write_response(
            &mut stream,
            "403 Forbidden",
            "text/plain",
            b"Forbidden",
            head_only,
        )
        .await;
        return;
    };

    let Ok(meta) = fs::metadata(&file_path) else {
        let _ = write_response(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"Not Found",
            head_only,
        )
        .await;
        return;
    };
    if !meta.is_file() {
        let _ = write_response(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"Not Found",
            head_only,
        )
        .await;
        return;
    }
    if is_video_path(&file_path) || is_audio_path(&file_path) {
        serve_streamed_file(&mut stream, &file_path, range_header.as_deref(), head_only).await;
        return;
    }
    if meta.len() > MAX_LOCAL_FILE_BYTES {
        let _ = write_response(
            &mut stream,
            "413 Payload Too Large",
            "text/plain",
            b"File Too Large",
            head_only,
        )
        .await;
        return;
    }

    let Ok(bytes) = fs::read(&file_path) else {
        let _ = write_response(
            &mut stream,
            "500 Internal Server Error",
            "text/plain",
            b"Read Error",
            head_only,
        )
        .await;
        return;
    };
    let mime = content_type_for(&file_path);
    let _ = write_response(&mut stream, "200 OK", mime, &bytes, head_only).await;
}

async fn serve_streamed_file(
    stream: &mut TcpStream,
    file_path: &Path,
    range_header: Option<&str>,
    head_only: bool,
) {
    let Ok(mut file) = File::open(file_path) else {
        let _ = write_response(
            stream,
            "404 Not Found",
            "text/plain",
            b"Not Found",
            head_only,
        )
        .await;
        return;
    };
    let Ok(meta) = file.metadata() else {
        let _ = write_response(
            stream,
            "500 Internal Server Error",
            "text/plain",
            b"Stat Error",
            head_only,
        )
        .await;
        return;
    };
    let total = meta.len();
    let mime = content_type_for(file_path);

    let (status, start, len, content_range) = if let Some(raw_range) = range_header {
        match parse_byte_range(raw_range, total) {
            Some((s, e)) => (
                "206 Partial Content",
                s,
                e - s + 1,
                Some(format!("bytes {s}-{e}/{total}")),
            ),
            None => {
                let header = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(header.as_bytes()).await;
                let _ = stream.flush().await;
                return;
            }
        }
    } else {
        ("200 OK", 0, total, None)
    };

    let mut header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Length: {len}\r\nCache-Control: no-store\r\nConnection: close\r\n"
    );
    if let Some(cr) = content_range {
        header.push_str(&format!("Content-Range: {cr}\r\n"));
    }
    header.push_str("\r\n");

    if stream.write_all(header.as_bytes()).await.is_err() {
        return;
    }
    if head_only || len == 0 {
        let _ = stream.flush().await;
        return;
    }
    if file.seek(SeekFrom::Start(start)).is_err() {
        return;
    }

    let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
    let mut remaining = len;
    while remaining > 0 {
        let to_read = (remaining as usize).min(buf.len());
        match file.read(&mut buf[..to_read]) {
            Ok(0) => break,
            Ok(n) => {
                if stream.write_all(&buf[..n]).await.is_err() {
                    return;
                }
                remaining = remaining.saturating_sub(n as u64);
            }
            Err(_) => return,
        }
    }
    let _ = stream.flush().await;
}

/// Parses a single HTTP `Range: bytes=...` byte range against `total` file length.
pub(crate) fn parse_byte_range(header: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (start_s, end_s) = first.split_once('-')?;
    if start_s.is_empty() {
        let suffix: u64 = end_s.trim().parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }
    let start: u64 = start_s.trim().parse().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_s.trim().is_empty() {
        total - 1
    } else {
        let parsed: u64 = end_s.trim().parse().ok()?;
        if parsed < start {
            return None;
        }
        parsed.min(total - 1)
    };
    Some((start, end))
}

fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then_some(v)
    })
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn build_media_player_html(file: &Path, stream_url: &str, dark: bool) -> String {
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("media");
    let escaped_name = escape_html(name);
    let escaped_src = escape_html(stream_url);
    let is_audio = is_audio_path(file);
    let (bg, fg, muted, card_bg, border) = if dark {
        ("#141518", "#f4f4f5", "#a1a1aa", "#1e2025", "rgba(255,255,255,0.1)")
    } else {
        ("#ffffff", "#18181b", "#71717a", "#f8f9fb", "rgba(15,23,42,0.09)")
    };
    let media_markup = if is_audio {
        format!(
            r#"<div class="audio-card">
  <div class="audio-icon" aria-hidden="true">♪</div>
  <div class="audio-title">{escaped_name}</div>
  <audio id="media" controls preload="metadata" src="{escaped_src}"></audio>
</div>"#
        )
    } else {
        format!(
            r#"<video id="media" controls playsinline preload="metadata" src="{escaped_src}"></video>"#
        )
    };
    format!(
        r#"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{escaped_name}</title>
<style>
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  html, body {{
    width: 100%; height: 100%; overflow: hidden;
    background: {bg}; color: {fg};
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif;
    display: flex; align-items: center; justify-content: center;
  }}
  video {{
    width: 100%; height: 100%;
    object-fit: contain;
    background: #000;
    outline: none;
  }}
  .audio-card {{
    width: min(420px, calc(100% - 32px));
    padding: 24px 20px;
    border-radius: 14px;
    background: {card_bg};
    border: 1px solid {border};
    display: flex; flex-direction: column; align-items: center; gap: 14px;
  }}
  .audio-icon {{
    width: 48px; height: 48px; border-radius: 12px;
    display: flex; align-items: center; justify-content: center;
    font-size: 24px; background: {border}; color: {fg};
  }}
  .audio-title {{
    font-size: 13.5px; font-weight: 500; text-align: center;
    word-break: break-all; line-height: 1.45;
  }}
  audio {{ width: 100%; outline: none; }}
  .fallback {{
    display: none;
    padding: 24px; text-align: center; max-width: 360px;
    color: {muted}; font-size: 13px; line-height: 1.6;
  }}
  .fallback.show {{ display: block; }}
  .fallback strong {{ display: block; color: {fg}; font-size: 14px; margin-bottom: 6px; }}
</style>
</head>
<body>
{media_markup}
<div id="fallback" class="fallback">
  <strong>当前媒体格式暂不支持内置播放</strong>
  请点击上方「用默认应用打开」使用系统播放器播放。
</div>
<script>
  const media = document.getElementById('media');
  const fallback = document.getElementById('fallback');
  window.__piazzaPaused = false;
  window.__piazzaPause = () => {{
    window.__piazzaPaused = true;
    if (media) {{
      media.autoplay = false;
      media.pause();
    }}
  }};
  window.__piazzaStop = () => {{
    window.__piazzaPaused = true;
    if (media) {{
      media.autoplay = false;
      media.pause();
      media.removeAttribute('src');
      media.load();
    }}
  }};
  if (media) {{
    media.addEventListener('error', () => {{
      if (window.__piazzaPaused && !media.getAttribute('src')) return;
      media.style.display = 'none';
      const card = media.closest('.audio-card');
      if (card) card.style.display = 'none';
      fallback.classList.add('show');
    }});
    if (!window.__piazzaPaused && !document.hidden) {{
      media.play().catch(() => {{}});
    }}
    window.addEventListener('keydown', (e) => {{
      if (e.code === 'Space') {{
        e.preventDefault();
        if (media.paused) {{
          window.__piazzaPaused = false;
          media.play().catch(() => {{}});
        }} else {{
          media.pause();
        }}
      }} else if (e.code === 'ArrowLeft') {{
        media.currentTime = Math.max(0, media.currentTime - 5);
      }} else if (e.code === 'ArrowRight') {{
        media.currentTime = Math.min(media.duration || media.currentTime + 5, media.currentTime + 5);
      }} else if (e.key === 'm' || e.key === 'M') {{
        media.muted = !media.muted;
      }}
    }});
  }}
</script>
</body>
</html>"#
    )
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
        Some("mp4" | "m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("webm") => "video/webm",
        Some("ogv") => "video/ogg",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("m4a") => "audio/mp4",
        Some("aac") => "audio/aac",
        Some("ogg") => "audio/ogg",
        Some("flac") => "audio/flac",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PreviewServer, content_type_for, escape_html, is_audio_path, is_video_path,
        parse_byte_range, percent_decode, percent_encode_segment, safe_join,
    };
    use std::fs;
    use std::path::Path;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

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
        let root = fs::canonicalize(dir).unwrap();

        assert!(safe_join(&root, "index.html").is_some());
        assert!(safe_join(&root, "../etc/passwd").is_none());
        assert!(safe_join(&root, "/etc/passwd").is_none());
    }

    #[test]
    fn resolves_common_and_media_mime_types() {
        assert_eq!(
            content_type_for(Path::new("a.html")),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            content_type_for(Path::new("a.css")),
            "text/css; charset=utf-8"
        );
        assert_eq!(
            content_type_for(Path::new("a.js")),
            "application/javascript; charset=utf-8"
        );
        assert_eq!(content_type_for(Path::new("a.png")), "image/png");
        assert_eq!(content_type_for(Path::new("clip.mp4")), "video/mp4");
        assert_eq!(content_type_for(Path::new("clip.MOV")), "video/quicktime");
        assert_eq!(content_type_for(Path::new("track.mp3")), "audio/mpeg");
        assert!(is_video_path(Path::new("demo.MP4")));
        assert!(is_audio_path(Path::new("bgm.m4a")));
        assert_eq!(escape_html("<a&\"b\">"), "&lt;a&amp;&quot;b&quot;&gt;");
    }

    #[test]
    fn parses_http_byte_ranges() {
        assert_eq!(parse_byte_range("bytes=0-1", 100), Some((0, 1)));
        assert_eq!(parse_byte_range("bytes=10-", 100), Some((10, 99)));
        assert_eq!(parse_byte_range("bytes=-25", 100), Some((75, 99)));
        assert_eq!(parse_byte_range("bytes=50-500", 100), Some((50, 99)));
        assert_eq!(parse_byte_range("bytes=100-120", 100), None);
        assert_eq!(parse_byte_range("bytes=20-10", 100), None);
        assert_eq!(parse_byte_range("bytes=0-1", 0), None);
    }

    #[test]
    fn streams_media_player_html_and_206_byte_ranges() {
        let dir = tempfile::tempdir().unwrap();
        let mp4 = dir.path().join("【H3演示】测试.mp4");
        let payload: Vec<u8> = (0..4096).map(|i| (i % 251) as u8).collect();
        fs::write(&mp4, &payload).unwrap();

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let server = PreviewServer::start().await.unwrap();
            let player_url = server.media_player_url(&mp4, true, 1).unwrap();
            let parsed = url::Url::parse(&player_url).unwrap();
            let port = parsed.port().unwrap();
            let path_and_query = format!(
                "{}?{}",
                parsed.path(),
                parsed.query().unwrap_or_default()
            );

            // 1. Player HTML renders `<video>` pointing at the stream endpoint.
            let resp = raw_http(port, &format!("GET {path_and_query} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")).await;
            let resp_str = String::from_utf8_lossy(&resp);
            assert!(resp_str.starts_with("HTTP/1.1 200 OK"), "{resp_str}");
            assert!(resp_str.contains("<video id=\"media\""));
            assert!(resp_str.contains("__piazza_media__/stream"));

            // 2. Range probe (`bytes=0-1`, required by macOS WKWebView / Safari).
            let stream_path = format!("/{}/__piazza_media__/stream?v=1", server.token);
            let probe = raw_http(
                port,
                &format!(
                    "GET {stream_path} HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=0-1\r\n\r\n"
                ),
            )
            .await;
            let split = probe
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .expect("header separator");
            let head = std::str::from_utf8(&probe[..split]).unwrap();
            let body = &probe[split + 4..];
            assert!(head.starts_with("HTTP/1.1 206 Partial Content"), "{head}");
            assert!(head.contains("Accept-Ranges: bytes"), "{head}");
            assert!(head.contains("Content-Type: video/mp4"), "{head}");
            assert!(head.contains("Content-Range: bytes 0-1/4096"), "{head}");
            assert_eq!(body, &payload[0..2]);

            // 3. Mid-file range request.
            let mid = raw_http(
                port,
                &format!(
                    "GET {stream_path} HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=100-199\r\n\r\n"
                ),
            )
            .await;
            let split = mid.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
            assert_eq!(&mid[split + 4..], &payload[100..200]);

            // 4. Out-of-bounds range returns 416.
            let oob = raw_http(
                port,
                &format!(
                    "GET {stream_path} HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=9999-\r\n\r\n"
                ),
            )
            .await;
            assert!(String::from_utf8_lossy(&oob).starts_with("HTTP/1.1 416"));
        });
    }

    async fn raw_http(port: u16, req: &str) -> Vec<u8> {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(req.as_bytes()).await.unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).await.unwrap();
        out
    }
}
