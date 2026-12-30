use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, OnceLock, Weak, mpsc},
};

use cpui::{Bitmap, CursorIcon, IconName, Ui, Waker};

#[path = "markdown_image_source.rs"]
mod image_source;
use image_source::{ImageId, Source};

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
const CACHE_CAP: usize = 128;
const CACHE_EVICT: usize = 32;
const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedLocal {
    pub abs: PathBuf,
    pub rel_in_cwd: Option<String>,
    pub line: Option<usize>,
}

#[derive(Hash, PartialEq, Eq)]
struct CacheKey {
    image: ImageId,
    max_w_px: u32,
}

struct DecodedCard {
    bitmap: Bitmap,
    disp_w: f32,
    disp_h: f32,
}

type Slot = Arc<OnceLock<Option<DecodedCard>>>;
type Job = (Source, f32, f32, Slot, Waker);

struct CacheEntry {
    slot: Slot,
    weak: Weak<String>,
    used: u64,
    placeholder: (f32, f32),
}

thread_local! {
    // Keep the allocation identity unique without retaining the original image bytes.
    static IMAGE_CACHE: RefCell<HashMap<CacheKey, CacheEntry>> = RefCell::new(HashMap::new());
    static CACHE_CLOCK: Cell<u64> = const { Cell::new(0) };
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
            for (source, max_w, max_h, slot, wake) in rx {
                let decoded = decode_card(&source, max_w, max_h);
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
    reads: &[&crate::chat_ui::types::ToolExec],
) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let alpha = fade.map_or(1.0, |f| f.element_opacity(0.0));
    let cwd = chat_ui.as_deref().map_or("", |s| s.cwd.as_str());
    let Some((image, source)) = image_source::resolve(src, cwd, reads) else {
        render_fallback_chip(ui, alt, src, alpha);
        return;
    };
    let limit_w = max_w.min(MAX_IMG_W).max(120.0);
    let key = CacheKey {
        image,
        max_w_px: limit_w.round() as u32,
    };
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    let anim_key = hasher.finish();
    let (slot, placeholder) = load_or_queue(ui, key, &source, limit_w, MAX_IMG_H);
    let ready = slot.get();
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
                    if let Source::File(path) = &source {
                        let rel = relative_inside_cwd(path, cwd);
                        let _ = crate::markdown_link_menu::path_context_menu(
                            ui,
                            &resp,
                            path,
                            rel.as_deref(),
                        );
                    }
                    clicked = resp.clicked();
                }
                Some(None) => {
                    render_fallback_chip(ui, alt, src, 1.0);
                }
                None => {
                    ui.row()
                        .size(placeholder.0 + 2.0, placeholder.1 + 2.0)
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
            if !caption.is_empty() && !matches!(ready, Some(None)) {
                ui.row().max_w(limit_w).children(|ui| {
                    ui.text(caption)
                        .text_size(12.0)
                        .text_color(colors.tertiary)
                        .truncate();
                });
            }
        });
    if clicked {
        source.open(src);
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

fn next_cache_tick() -> u64 {
    CACHE_CLOCK.with(|c| {
        let next = c.get().wrapping_add(1);
        c.set(next);
        next
    })
}

fn fit_card_size(sw: u32, sh: u32, max_w: f32, max_h: f32) -> (f32, f32) {
    let scale = (max_w / sw as f32).min(max_h / sh as f32).min(1.0);
    let disp_w = (sw as f32 * scale).round().clamp(MIN_IMG_SIDE, max_w);
    let disp_h = (sh as f32 * scale).round().clamp(MIN_IMG_SIDE, max_h);
    (disp_w, disp_h)
}

pub(crate) fn peek_image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    // PNG IHDR: 8-byte signature + 4-byte length + "IHDR" + 4-byte width + 4-byte height.
    if bytes.len() >= 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") && &bytes[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return (w > 0 && h > 0).then_some((w, h));
    }
    // JPEG SOF0/SOF2 markers carry big-endian height then width at offset +5..+9.
    if bytes.len() >= 4 && bytes[0] == 0xff && bytes[1] == 0xd8 {
        let mut i = 2usize;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xff {
                i += 1;
                continue;
            }
            while i < bytes.len() && bytes[i] == 0xff {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
            let marker = bytes[i];
            i += 1;
            if matches!(marker, 0xd8 | 0xd9 | 0x01 | 0xd0..=0xd7) {
                continue;
            }
            if i + 2 > bytes.len() {
                break;
            }
            let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
            if seg_len < 2 || i + seg_len > bytes.len() {
                break;
            }
            if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf)
                && seg_len >= 7
            {
                let h = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
                let w = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                return (w > 0 && h > 0).then_some((w, h));
            }
            i += seg_len;
        }
    }
    None
}

fn preview_placeholder(source: &Source, max_w: f32, max_h: f32) -> (f32, f32) {
    let fallback = (max_w.min(220.0), 132.0);
    let dims = match source {
        Source::File(path) => {
            let Ok(mut file) = std::fs::File::open(path) else {
                return fallback;
            };
            let mut head = [0u8; 4096];
            let Ok(n) = file.read(&mut head) else {
                return fallback;
            };
            peek_image_dimensions(&head[..n])
        }
        Source::Read(data) => {
            use base64::Engine;
            let prefix_len = data.len().min(64) / 4 * 4;
            let Ok(head) = base64::engine::general_purpose::STANDARD.decode(&data[..prefix_len])
            else {
                return fallback;
            };
            peek_image_dimensions(&head)
        }
    };
    dims.map_or(fallback, |(w, h)| fit_card_size(w, h, max_w, max_h))
}

fn load_or_queue(
    ui: &Ui<'_>,
    key: CacheKey,
    source: &Source,
    max_w: f32,
    max_h: f32,
) -> (Slot, (f32, f32)) {
    let tick = next_cache_tick();
    IMAGE_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if let Some(hit) = cache.get_mut(&key) {
            hit.used = tick;
            return (hit.slot.clone(), hit.placeholder);
        }
        if cache.len() >= CACHE_CAP {
            cache.retain(|k, entry| match k.image {
                ImageId::Read(_) => entry.weak.strong_count() > 0,
                ImageId::File(..) => true,
            });
            if cache.len() >= CACHE_CAP {
                let mut ages: Vec<u64> = cache.values().map(|e| e.used).collect();
                ages.sort_unstable();
                let cutoff = ages.get(CACHE_EVICT.min(ages.len().saturating_sub(1))).copied().unwrap_or(0);
                cache.retain(|_, entry| entry.used > cutoff);
            }
        }
        let placeholder = preview_placeholder(source, max_w, max_h);
        let slot = Slot::default();
        if IMAGE_JOBS
            .send((source.clone(), max_w, max_h, slot.clone(), ui.waker()))
            .is_err()
        {
            let _ = slot.set(None);
        }
        let weak = match source {
            Source::File(_) => Weak::new(),
            Source::Read(data) => Arc::downgrade(data),
        };
        cache.insert(
            key,
            CacheEntry {
                slot: slot.clone(),
                weak,
                used: tick,
                placeholder,
            },
        );
        (slot, placeholder)
    })
}

fn decode_card(source: &Source, max_w: f32, max_h: f32) -> Option<DecodedCard> {
    let full = match source {
        Source::File(path) => decode_bitmap(&std::fs::read(path).ok()?)?,
        Source::Read(data) => image_lightbox::decode(data)?.1,
    };
    let (sw, sh) = full.size();
    if sw == 0 || sh == 0 {
        return None;
    }
    let (disp_w, disp_h) = fit_card_size(sw, sh, max_w, max_h);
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
    let rel = crate::files::strip_workspace_prefix(norm_abs, cwd)?;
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
