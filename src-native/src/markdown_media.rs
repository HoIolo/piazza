use std::{
    cell::RefCell,
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, OnceLock, mpsc},
    time::UNIX_EPOCH,
};

use cpui::{Bitmap, CursorIcon, IconName, Ui, Waker};

use crate::{
    chat_ui::state::UiState,
    image_lightbox::{self, LightboxImage},
    markdown_fade::FadeWindow,
    skin,
};

const MAX_IMG_W: f32 = 460.0;
const MAX_IMG_H: f32 = 280.0;
const MIN_IMG_SIDE: f32 = 48.0;
const IMG_RADIUS: f32 = 10.0;
const CACHE_CAP: usize = 64;
const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedLocal {
    pub abs: PathBuf,
    pub rel_in_cwd: Option<String>,
    pub line: Option<usize>,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct CacheKey {
    path: String,
    len: u64,
    mtime_nanos: u128,
    max_w_px: u32,
}

struct DecodedCard {
    bitmap: Bitmap,
    disp_w: f32,
    disp_h: f32,
}

type Slot = Arc<OnceLock<Option<DecodedCard>>>;
type Job = (PathBuf, f32, f32, Slot, Waker);

thread_local! {
    static IMAGE_CACHE: RefCell<HashMap<CacheKey, Slot>> = RefCell::new(HashMap::new());
}

pub fn trim_cache() {
    IMAGE_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        cache.clear();
        cache.shrink_to_fit();
    });
}

static IMAGE_JOBS: LazyLock<mpsc::Sender<Job>> = LazyLock::new(|| {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::Builder::new()
        .name("md-images".into())
        .spawn(move || {
            for (path, max_w, max_h, slot, wake) in rx {
                let decoded = decode_file_card(&path, max_w, max_h);
                let _ = slot.set(decoded);
                wake.wake();
            }
        })
        .expect("markdown image worker");
    tx
});

pub fn is_web_url(dest: &str) -> bool {
    url::Url::parse(dest.trim()).is_ok_and(|u| matches!(u.scheme(), "https" | "http"))
}

pub fn is_allowed_link(dest: &str) -> bool {
    let trimmed = dest.trim();
    if trimmed.is_empty() {
        return false;
    }
    if is_web_url(trimmed) {
        return true;
    }
    is_local_target(trimmed)
}

pub fn is_local_target(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return false;
    }
    if trimmed.starts_with("file://") {
        return true;
    }
    // Reject non-file URI schemes such as javascript:, data:, mailto:, tel:, etc.,
    // while allowing Windows drive letters (`C:\...`, `C:/...`).
    if let Some(colon) = trimmed.find(':') {
        let prefix = &trimmed[..colon];
        let is_win_drive = prefix.len() == 1 && prefix.as_bytes()[0].is_ascii_alphabetic();
        let before_sep = !prefix.contains('/') && !prefix.contains('\\');
        if before_sep && !is_win_drive {
            return false;
        }
    }
    true
}

pub fn resolve_local_path(raw: &str, cwd: &str) -> Option<ResolvedLocal> {
    let trimmed = raw.trim();
    if !is_local_target(trimmed) {
        return None;
    }
    let (without_frag, mut line) = split_fragment(trimmed);
    let (without_line, colon_line) = split_colon_line(without_frag);
    if line.is_none() {
        line = colon_line;
    }
    let path_str = if let Some(rest) = without_line.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let decoded = percent_decode(rest);
        normalize_file_uri_path(&decoded)
    } else {
        let direct = without_line.to_owned();
        if direct.contains('%') && !candidate_exists(&direct, cwd) {
            percent_decode(&direct)
        } else {
            direct
        }
    };
    let path_str = path_str.strip_prefix(r"\\?\").unwrap_or(&path_str);
    if path_str.is_empty() {
        return None;
    }
    let raw_path = if path_str == "~" || path_str.starts_with("~/") {
        crate::external::expand_home(path_str)
    } else {
        PathBuf::from(path_str)
    };
    let abs = if raw_path.is_absolute() || looks_like_win_abs(path_str) {
        raw_path
    } else if !cwd.is_empty() {
        Path::new(cwd).join(raw_path)
    } else {
        raw_path
    };
    let rel_in_cwd = relative_inside_cwd(&abs, cwd);
    Some(ResolvedLocal {
        abs,
        rel_in_cwd,
        line,
    })
}

pub fn open_link(chat_ui: Option<&mut UiState>, dest: &str) {
    let trimmed = dest.trim();
    if is_web_url(trimmed) {
        let _ = open::that_detached(trimmed);
        return;
    }
    let cwd = chat_ui.as_deref().map_or("", |s| s.cwd.as_str());
    let Some(resolved) = resolve_local_path(trimmed, cwd) else {
        return;
    };
    if is_raster_image(&resolved.abs) && open_image_in_lightbox(&resolved.abs) {
        return;
    }
    if resolved.abs.is_file()
        && let Some(rel) = resolved.rel_in_cwd
        && let Some(state) = chat_ui
    {
        state.pending_open_file = Some(rel);
        return;
    }
    if resolved.abs.exists() {
        let _ = crate::external::open_default(&resolved.abs);
    }
}

pub fn render_image(
    ui: &mut Ui<'_>,
    chat_ui: Option<&mut UiState>,
    alt: &str,
    src: &str,
    max_w: f32,
    fade: Option<FadeWindow>,
) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let alpha = fade.map_or(1.0, |f| f.element_opacity(0.0));
    let cwd = chat_ui.as_deref().map_or("", |s| s.cwd.as_str());
    let resolved = resolve_local_path(src, cwd);

    let Some(path) = resolved.as_ref().map(|r| &r.abs).filter(|p| p.is_file()) else {
        render_fallback_chip(ui, alt, src, alpha);
        return;
    };
    let Ok(meta) = std::fs::metadata(path) else {
        render_fallback_chip(ui, alt, src, alpha);
        return;
    };
    if meta.len() == 0 || meta.len() > MAX_IMAGE_BYTES {
        render_fallback_chip(ui, alt, src, alpha);
        return;
    }
    let mtime_nanos = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let limit_w = max_w.min(MAX_IMG_W).max(120.0);
    let key = CacheKey {
        path: path.to_string_lossy().into_owned(),
        len: meta.len(),
        mtime_nanos,
        max_w_px: limit_w.round() as u32,
    };
    let slot = load_or_queue(ui, key.clone(), path, limit_w, MAX_IMG_H);
    let ready = slot.get();

    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    let anim_key = hasher.finish();
    let reveal = ui.animate(("md-img", anim_key), f32::from(ready.is_some()));

    let caption = caption_of(alt, src);
    let mut clicked = false;
    ui.column()
        .w_fill()
        .gap(5.0)
        .opacity(alpha)
        .children(|ui| {
            match ready {
                Some(Some(card)) => {
                    let (_, resp) = ui
                        .row()
                        .size(card.disp_w + 2.0, card.disp_h + 2.0)
                        .p(1.0)
                        .center()
                        .rounded(IMG_RADIUS)
                        .bg(colors.surface)
                        .border(1, colors.border)
                        .hover(|s| s.border(1, colors.border_strong))
                        .as_button(
                            if caption.is_empty() {
                                "查看图像".to_owned()
                            } else {
                                format!("查看图像：{caption}")
                            },
                            None,
                        )
                        .children_with_response(|ui| {
                            ui.row().opacity(reveal).children(|ui| {
                                ui.image(&card.bitmap)
                                    .size(card.disp_w, card.disp_h)
                                    .passive();
                            });
                        });
                    if resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    let _ = crate::markdown_link_menu::path_context_menu(
                        ui,
                        &resp,
                        path,
                        resolved.as_ref().and_then(|r| r.rel_in_cwd.as_deref()),
                    );
                    clicked = resp.clicked();
                }
                Some(None) => {
                    render_fallback_chip(ui, alt, src, 1.0);
                }
                None => {
                    ui.row()
                        .size(limit_w.min(220.0), 132.0)
                        .center()
                        .rounded(IMG_RADIUS)
                        .bg(colors.surface)
                        .border(1, colors.border)
                        .children(|ui| {
                            ui.icon(IconName::Image)
                                .size(20)
                                .text_color(colors.tertiary)
                                .passive();
                        });
                }
            }
            if !caption.is_empty() && matches!(ready, Some(Some(_))) {
                ui.row().max_w(limit_w).children(|ui| {
                    ui.text(caption)
                        .text_size(12.0)
                        .text_color(colors.tertiary)
                        .truncate();
                });
            }
        });
    if clicked {
        let _ = open_image_in_lightbox(path);
    }
}

fn render_fallback_chip(ui: &mut Ui<'_>, alt: &str, src: &str, alpha: f32) {
    let colors = skin::palette(ui.theme().is_dark());
    let label = if !alt.trim().is_empty() {
        alt.trim().to_owned()
    } else {
        basename_of(src).to_owned()
    };
    let web = is_web_url(src);
    let (_, resp) = ui
        .row()
        .px(10.0)
        .py(6.0)
        .gap(6.0)
        .items_center()
        .rounded(8.0)
        .bg(colors.surface)
        .border(1, colors.border)
        .opacity(alpha)
        .when(web, |c| c.hover(|s| s.bg(colors.hover)))
        .children_with_response(|ui| {
            ui.icon(IconName::Image)
                .size(14)
                .text_color(colors.tertiary)
                .passive();
            ui.text(label)
                .text_size(12.5)
                .text_color(if web { colors.blue_link } else { colors.secondary })
                .truncate();
        });
    if web {
        if resp.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if resp.clicked() {
            let _ = open::that_detached(src.trim());
        }
    }
}

fn load_or_queue(ui: &Ui<'_>, key: CacheKey, path: &Path, max_w: f32, max_h: f32) -> Slot {
    IMAGE_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some(hit) = cache.get(&key) {
            return hit.clone();
        }
        if cache.len() >= CACHE_CAP {
            cache.clear();
        }
        let slot = Slot::default();
        if IMAGE_JOBS
            .send((path.to_path_buf(), max_w, max_h, slot.clone(), ui.waker()))
            .is_err()
        {
            let _ = slot.set(None);
        }
        cache.insert(key, slot.clone());
        slot
    })
}

fn decode_file_card(path: &Path, max_w: f32, max_h: f32) -> Option<DecodedCard> {
    let raw = std::fs::read(path).ok()?;
    let full = decode_bitmap(&raw)?;
    let (sw, sh) = full.size();
    if sw == 0 || sh == 0 {
        return None;
    }
    let scale = (max_w / sw as f32).min(max_h / sh as f32).min(1.0);
    let disp_w = (sw as f32 * scale).round().clamp(MIN_IMG_SIDE, max_w);
    let disp_h = (sh as f32 * scale).round().clamp(MIN_IMG_SIDE, max_h);
    let pw = (disp_w * 2.0).round().max(1.0) as u32;
    let ph = (disp_h * 2.0).round().max(1.0) as u32;
    let bitmap =
        image_lightbox::thumb::rounded_cover(&full, pw, ph, 2.0 * (IMG_RADIUS - 1.0));
    Some(DecodedCard {
        bitmap,
        disp_w,
        disp_h,
    })
}

pub(crate) fn open_image_in_lightbox(path: &Path) -> bool {
    let Ok(raw_bytes) = std::fs::read(path) else {
        return false;
    };
    let Some(bitmap) = decode_bitmap(&raw_bytes) else {
        return false;
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image.png".into());
    image_lightbox::open(
        vec![LightboxImage {
            name,
            bitmap,
            raw_bytes,
        }],
        0,
    );
    true
}

fn decode_bitmap(raw: &[u8]) -> Option<Bitmap> {
    if raw.starts_with(&[0xff, 0xd8]) {
        Bitmap::from_jpeg(raw).ok()
    } else if raw.starts_with(&[0x89, b'P', b'N', b'G']) {
        Bitmap::from_png(raw).ok()
    } else {
        Bitmap::from_png(raw).or_else(|_| Bitmap::from_jpeg(raw)).ok()
    }
}

fn is_raster_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
}

fn caption_of<'a>(alt: &'a str, src: &str) -> &'a str {
    let trimmed = alt.trim();
    if trimmed.is_empty() || trimmed == src.trim() || trimmed == basename_of(src) {
        ""
    } else {
        trimmed
    }
}

fn basename_of(src: &str) -> &str {
    let (clean, _) = split_fragment(src.trim());
    clean.rsplit(['/', '\\']).next().unwrap_or(clean)
}

fn split_fragment(s: &str) -> (&str, Option<usize>) {
    let Some((base, frag)) = s.split_once('#') else {
        return (s, None);
    };
    let digits = frag.strip_prefix('L').or_else(|| frag.strip_prefix('l')).unwrap_or(frag);
    let num = digits
        .split(['-', ','])
        .next()
        .and_then(|d| d.parse::<usize>().ok());
    (base, num)
}

fn split_colon_line(s: &str) -> (&str, Option<usize>) {
    let Some(idx) = s.rfind(':') else {
        return (s, None);
    };
    // Never split Windows drive letter (`C:\...` or `file:///C:/...`).
    if idx <= 1 || s[..idx].ends_with('/') || s[..idx].ends_with('\\') {
        return (s, None);
    }
    let tail = &s[idx + 1..];
    if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
        let base = &s[..idx];
        // Handle `:line:col` by stripping a second numeric segment if present.
        if let Some(prev) = base.rfind(':')
            && prev > 1
            && !base[..prev].ends_with('/')
            && !base[..prev].ends_with('\\')
            && base[prev + 1..].bytes().all(|b| b.is_ascii_digit())
            && !base[prev + 1..].is_empty()
        {
            return (&base[..prev], base[prev + 1..].parse::<usize>().ok());
        }
        return (base, tail.parse::<usize>().ok());
    }
    (s, None)
}

fn normalize_file_uri_path(decoded: &str) -> String {
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        decoded[1..].to_owned()
    } else {
        decoded.to_owned()
    }
}

fn looks_like_win_abs(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\'))
        || s.starts_with(r"\\")
}

fn candidate_exists(s: &str, cwd: &str) -> bool {
    let p = Path::new(s);
    if p.is_absolute() || looks_like_win_abs(s) {
        p.exists()
    } else if !cwd.is_empty() {
        Path::new(cwd).join(p).exists()
    } else {
        p.exists()
    }
}

fn relative_inside_cwd(abs: &Path, cwd: &str) -> Option<String> {
    if cwd.is_empty() {
        return None;
    }
    let norm_abs = abs.to_string_lossy().replace('\\', "/");
    let norm_abs = norm_abs.strip_prefix("//?/").unwrap_or(&norm_abs);
    let norm_cwd = cwd.replace('\\', "/");
    let norm_cwd = norm_cwd.strip_prefix("//?/").unwrap_or(&norm_cwd);
    let trimmed_cwd = norm_cwd.trim_end_matches('/');
    if trimmed_cwd.is_empty() {
        return None;
    }
    #[cfg(windows)]
    let matched = norm_abs
        .len()
        > trimmed_cwd.len()
        && norm_abs[..trimmed_cwd.len()].eq_ignore_ascii_case(trimmed_cwd)
        && norm_abs.as_bytes().get(trimmed_cwd.len()) == Some(&b'/');
    #[cfg(not(windows))]
    let matched = norm_abs
        .strip_prefix(trimmed_cwd)
        .is_some_and(|rest| rest.starts_with('/'));
    if !matched {
        return None;
    }
    let rel = norm_abs[trimmed_cwd.len() + 1..].trim_start_matches('/');
    (!rel.is_empty() && !rel.split('/').any(|seg| seg == "..")).then(|| rel.to_owned())
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
