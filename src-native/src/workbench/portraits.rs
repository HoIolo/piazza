use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

use cpui::{Bitmap, Color, Ui};

use crate::{
    orchestration::{model::TaskAccess, profiles::AgentProfile},
    skin,
};

const COMMANDER_PNG: &[u8] = include_bytes!("../../assets/agent-commander.png");
const SCOUT_PNG: &[u8] = include_bytes!("../../assets/agent-scout.png");
const REVIEWER_PNG: &[u8] = include_bytes!("../../assets/agent-reviewer.png");
const BUILDER_PNG: &[u8] = include_bytes!("../../assets/agent-builder.png");
const DESIGNER_PNG: &[u8] = include_bytes!("../../assets/agent-designer.png");
const GUARDIAN_PNG: &[u8] = include_bytes!("../../assets/agent-guardian.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentRole {
    Commander,
    Scout,
    Reviewer,
    Builder,
    Designer,
    Guardian,
}

pub const ALL_PRESETS: [(AgentRole, &str, &str); 6] = [
    (AgentRole::Commander, "commander", "主控"),
    (AgentRole::Scout, "scout", "调研"),
    (AgentRole::Reviewer, "reviewer", "审查"),
    (AgentRole::Builder, "builder", "构建"),
    (AgentRole::Designer, "designer", "设计"),
    (AgentRole::Guardian, "guardian", "守护"),
];

impl AgentRole {
    pub fn key(self) -> &'static str {
        match self {
            Self::Commander => "commander",
            Self::Scout => "scout",
            Self::Reviewer => "reviewer",
            Self::Builder => "builder",
            Self::Designer => "designer",
            Self::Guardian => "guardian",
        }
    }

    pub fn from_key(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "commander" => Some(Self::Commander),
            "scout" => Some(Self::Scout),
            "reviewer" => Some(Self::Reviewer),
            "builder" => Some(Self::Builder),
            "designer" => Some(Self::Designer),
            "guardian" => Some(Self::Guardian),
            _ => None,
        }
    }

    pub fn from_access(access: &TaskAccess) -> Self {
        match access {
            TaskAccess::ReadOnly => Self::Scout,
            TaskAccess::WorkspaceCopy => Self::Builder,
        }
    }

    pub fn fallback_for(agent_id: Option<&str>, access: &TaskAccess) -> Self {
        match agent_id.map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("architect") => Self::Scout,
            Some("reviewer") => Self::Reviewer,
            Some("tester") => Self::Builder,
            Some("designer" | "frontend" | "ui") => Self::Designer,
            Some("security" | "ops" | "backend") => Self::Guardian,
            _ => Self::from_access(access),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Commander => "主控规划",
            Self::Scout => "架构调研",
            Self::Reviewer => "代码审查",
            Self::Builder => "隔离构建",
            Self::Designer => "视觉设计",
            Self::Guardian => "系统守护",
        }
    }

    #[allow(dead_code)]
    pub fn tint(self, colors: &skin::Palette) -> Color {
        match self {
            Self::Commander => colors.agent_tint,
            Self::Scout => colors.agent_scout_tint,
            Self::Reviewer => Color::hex(0x2e9e82).alpha(0.12),
            Self::Builder => colors.agent_builder_tint,
            Self::Designer => Color::hex(0xd4963a).alpha(0.12),
            Self::Guardian => Color::hex(0x4b68c8).alpha(0.12),
        }
    }

    pub fn accent(self, colors: &skin::Palette) -> Color {
        match self {
            Self::Commander => colors.agent_accent,
            Self::Scout => colors.agent_scout,
            Self::Reviewer => Color::hex(0x2e9e82),
            Self::Builder => colors.agent_builder,
            Self::Designer => Color::hex(0xd4963a),
            Self::Guardian => Color::hex(0x4b68c8),
        }
    }

    fn crop(self) -> (f32, f32, f32) {
        match self {
            Self::Commander => (1.26, 0.50, 0.43),
            Self::Scout => (1.24, 0.50, 0.44),
            Self::Reviewer => (1.24, 0.50, 0.44),
            Self::Builder => (1.22, 0.50, 0.46),
            Self::Designer => (1.24, 0.50, 0.44),
            Self::Guardian => (1.24, 0.50, 0.44),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    Circle,
    Rounded(u16),
}

pub fn circle(ui: &mut Ui<'_>, role: AgentRole, size: f32) {
    let dark = ui.theme().is_dark();
    let phys = (size * ui.scale()).round().clamp(16.0, 256.0) as u32;
    if let Some(bmp) = cached_preset_bitmap(role, dark, phys, Shape::Circle) {
        ui.image(&bmp).size(size, size).passive();
    }
}

pub fn circle_spec(ui: &mut Ui<'_>, spec: Option<&str>, fallback: AgentRole, size: f32) {
    let dark = ui.theme().is_dark();
    let phys = (size * ui.scale()).round().clamp(16.0, 256.0) as u32;
    if let Some(raw) = spec.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(path) = raw.strip_prefix("file:") {
            if let Some(bmp) = cached_file_bitmap(path, fallback, dark, phys, Shape::Circle) {
                ui.image(&bmp).size(size, size).passive();
                return;
            }
        } else if let Some(role) = AgentRole::from_key(raw) {
            circle(ui, role, size);
            return;
        }
    }
    circle(ui, fallback, size);
}

pub fn circle_for_profile(
    ui: &mut Ui<'_>,
    profile: Option<&AgentProfile>,
    agent_id: Option<&str>,
    access: &TaskAccess,
    size: f32,
) {
    let fallback = AgentRole::fallback_for(profile.map(|p| p.id.as_str()).or(agent_id), access);
    let spec = profile.and_then(|p| p.avatar.as_deref());
    circle_spec(ui, spec, fallback, size);
}

#[allow(dead_code)]
pub fn card(ui: &mut Ui<'_>, role: AgentRole, size: f32, radius: f32) {
    let dark = ui.theme().is_dark();
    let phys = (size * ui.scale()).round().clamp(24.0, 320.0) as u32;
    let phys_r = (radius * ui.scale()).round().clamp(4.0, 96.0) as u16;
    if let Some(bmp) = cached_preset_bitmap(role, dark, phys, Shape::Rounded(phys_r)) {
        ui.image(&bmp).size(size, size).passive();
    }
}

/// Copies or converts a user-picked image into `~/.piazza/agent/agents/avatars/<slug>-<ts>.png`
/// and returns its `file:<path>` spec string.
pub fn import_custom_avatar(src: &Path, slug_hint: &str) -> Result<String, String> {
    if !src.is_file() {
        return Err("找不到所选头像图片文件".into());
    }
    let avatars_dir = crate::data_dir::agent_dir()?
        .join("agents")
        .join("avatars");
    std::fs::create_dir_all(&avatars_dir).map_err(|e| format!("创建头像目录失败：{e}"))?;
    let clean_slug: String = slug_hint
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(24)
        .collect();
    let stem = if clean_slug.is_empty() {
        "custom"
    } else {
        clean_slug.as_str()
    };
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let dst = avatars_dir.join(format!("{stem}-{ts}.png"));

    let raw = std::fs::read(src).map_err(|e| format!("读取图片失败：{e}"))?;
    if Bitmap::from_png(&raw).is_ok() {
        std::fs::write(&dst, &raw).map_err(|e| format!("保存 PNG 头像失败：{e}"))?;
        return Ok(format!("file:{}", dst.to_string_lossy()));
    }

    convert_to_png(src, &dst)?;
    let verify = std::fs::read(&dst).map_err(|e| format!("校验转换后头像失败：{e}"))?;
    if Bitmap::from_png(&verify).is_err() {
        let _ = std::fs::remove_file(&dst);
        return Err("所选图片格式暂不支持，请选择 PNG 或 JPG 图片".into());
    }
    Ok(format!("file:{}", dst.to_string_lossy()))
}

#[cfg(target_os = "windows")]
fn convert_to_png(src: &Path, dst: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = r#"
param($src, $dst)
Add-Type -AssemblyName System.Drawing
$img = [System.Drawing.Image]::FromFile($src)
$side = [Math]::Min($img.Width, $img.Height)
$sx = [int](($img.Width - $side) / 2)
$sy = [int](($img.Height - $side) / 2)
$bmp = New-Object System.Drawing.Bitmap(320, 320)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
$g.DrawImage($img, (New-Object System.Drawing.Rectangle(0, 0, 320, 320)), (New-Object System.Drawing.Rectangle($sx, $sy, $side, $side)), [System.Drawing.GraphicsUnit]::Pixel)
$bmp.Save($dst, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose(); $img.Dispose()
"#;
    let status = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script, "--"])
        .arg(src)
        .arg(dst)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("转换头像格式失败：{e}"))?;
    if !status.success() {
        return Err("仅支持常见 PNG / JPG / BMP 图片作为自定义头像".into());
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn convert_to_png(src: &Path, dst: &Path) -> Result<(), String> {
    let status = std::process::Command::new("sips")
        .args(["-s", "format", "png", "-Z", "320"])
        .arg(src)
        .arg("--out")
        .arg(dst)
        .status()
        .map_err(|_| "请上传 PNG 格式的自定义头像".to_owned())?;
    if !status.success() {
        return Err("请上传 PNG 格式的自定义头像".into());
    }
    Ok(())
}

fn source_bitmap(role: AgentRole) -> Option<&'static Bitmap> {
    static CMD: OnceLock<Option<Bitmap>> = OnceLock::new();
    static SCT: OnceLock<Option<Bitmap>> = OnceLock::new();
    static REV: OnceLock<Option<Bitmap>> = OnceLock::new();
    static BLD: OnceLock<Option<Bitmap>> = OnceLock::new();
    static DSG: OnceLock<Option<Bitmap>> = OnceLock::new();
    static GRD: OnceLock<Option<Bitmap>> = OnceLock::new();
    let (slot, bytes) = match role {
        AgentRole::Commander => (&CMD, COMMANDER_PNG),
        AgentRole::Scout => (&SCT, SCOUT_PNG),
        AgentRole::Reviewer => (&REV, REVIEWER_PNG),
        AgentRole::Builder => (&BLD, BUILDER_PNG),
        AgentRole::Designer => (&DSG, DESIGNER_PNG),
        AgentRole::Guardian => (&GRD, GUARDIAN_PNG),
    };
    slot.get_or_init(|| Bitmap::from_png(bytes).ok()).as_ref()
}

fn cached_preset_bitmap(
    role: AgentRole,
    dark: bool,
    out_size: u32,
    shape: Shape,
) -> Option<Bitmap> {
    static CACHE: OnceLock<Mutex<HashMap<(AgentRole, bool, u32, Shape), Bitmap>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().ok()?;
    let key = (role, dark, out_size, shape);
    if let Some(bmp) = map.get(&key) {
        return Some(bmp.clone());
    }
    let src = source_bitmap(role)?;
    let (zoom, cx, cy) = match shape {
        Shape::Circle => role.crop(),
        Shape::Rounded(_) => (1.06, 0.50, 0.47),
    };
    let bmp = build_portrait(src, role, dark, out_size, shape, zoom, cx, cy)?;
    map.insert(key, bmp.clone());
    Some(bmp)
}

fn cached_file_bitmap(
    path: &str,
    accent_role: AgentRole,
    dark: bool,
    out_size: u32,
    shape: Shape,
) -> Option<Bitmap> {
    static CACHE: OnceLock<Mutex<HashMap<(String, bool, u32, Shape), Option<Bitmap>>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().ok()?;
    let key = (path.to_owned(), dark, out_size, shape);
    if let Some(entry) = map.get(&key) {
        return entry.clone();
    }
    let rendered = std::fs::read(PathBuf::from(path))
        .ok()
        .and_then(|bytes| Bitmap::from_png(&bytes).ok())
        .and_then(|src| build_portrait(&src, accent_role, dark, out_size, shape, 1.0, 0.50, 0.50));
    if map.len() > 64 {
        map.clear();
    }
    map.insert(key, rendered.clone());
    rendered
}

#[allow(clippy::too_many_arguments)]
fn build_portrait(
    src: &Bitmap,
    role: AgentRole,
    dark: bool,
    out_size: u32,
    shape: Shape,
    zoom: f32,
    cx: f32,
    cy: f32,
) -> Option<Bitmap> {
    let (sw, sh) = src.size();
    if sw == 0 || sh == 0 {
        return None;
    }
    let px = src.rgba();
    let colors = skin::palette(dark);
    let accent = role.accent(&colors);
    let ring = to_rgb(accent.mix(colors.border, if dark { 0.35 } else { 0.48 }));
    let ring_a = if dark { 0.80 } else { 0.68 };
    let dark_tint = to_rgb(colors.surface);
    let half = out_size as f32 * 0.5;
    let ring_w = (out_size as f32 / 28.0).clamp(1.1, 2.0);
    // Cover-crop non-square custom images cleanly without stretching.
    let (aspect_u, aspect_v) = if sw >= sh {
        (sh as f32 / sw as f32, 1.0)
    } else {
        (1.0, sw as f32 / sh as f32)
    };
    let mut buf = vec![0u8; (out_size * out_size * 4) as usize];

    for y in 0..out_size {
        for x in 0..out_size {
            let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let sdf = match shape {
                Shape::Circle => (dx * dx + dy * dy).sqrt() - half,
                Shape::Rounded(r) => rounded_box_sdf(dx, dy, half, half, r as f32),
            };
            let cov = (-sdf).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let (mut r, mut g, mut b) = sample_supersampled(
                px, sw, sh, x, y, out_size, zoom, cx, cy, aspect_u, aspect_v,
            );
            if dark {
                let norm = ((dx * dx + dy * dy).sqrt() / half).clamp(0.0, 1.25);
                let luma = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
                if luma > 0.84 && norm > 0.52 {
                    let edge = ((norm - 0.52) / 0.55).clamp(0.0, 1.0);
                    let high = ((luma - 0.84) / 0.16).clamp(0.0, 1.0);
                    let mix_t = edge * high * 0.42;
                    r = r * (1.0 - mix_t) + dark_tint.0 * mix_t;
                    g = g * (1.0 - mix_t) + dark_tint.1 * mix_t;
                    b = b * (1.0 - mix_t) + dark_tint.2 * mix_t;
                }
            }
            let edge_dist = -sdf;
            if edge_dist < ring_w {
                let ra = ring_a * ((ring_w - edge_dist).clamp(0.0, 1.0));
                r = r * (1.0 - ra) + ring.0 * ra;
                g = g * (1.0 - ra) + ring.1 * ra;
                b = b * (1.0 - ra) + ring.2 * ra;
            }
            let out = ((y * out_size + x) * 4) as usize;
            buf[out] = r.round().clamp(0.0, 255.0) as u8;
            buf[out + 1] = g.round().clamp(0.0, 255.0) as u8;
            buf[out + 2] = b.round().clamp(0.0, 255.0) as u8;
            buf[out + 3] = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    Bitmap::from_rgba(out_size, out_size, buf)
}

fn rounded_box_sdf(dx: f32, dy: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = dx.abs() - (bx - r);
    let qy = dy.abs() - (by - r);
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    out + inside - r
}

#[allow(clippy::too_many_arguments)]
fn sample_supersampled(
    px: &[u8],
    sw: u32,
    sh: u32,
    x: u32,
    y: u32,
    out_size: u32,
    zoom: f32,
    cx: f32,
    cy: f32,
    aspect_u: f32,
    aspect_v: f32,
) -> (f32, f32, f32) {
    let (mut sr, mut sg, mut sb) = (0.0, 0.0, 0.0);
    let samples = if out_size <= 96 { 4 } else { 2 };
    let inv = 1.0 / samples as f32;
    let total = (samples * samples) as f32;
    for sy_sub in 0..samples {
        for sx_sub in 0..samples {
            let u = (x as f32 + (sx_sub as f32 + 0.5) * inv) / out_size as f32;
            let v = (y as f32 + (sy_sub as f32 + 0.5) * inv) / out_size as f32;
            let su = (cx + (u - 0.5) * aspect_u / zoom).clamp(0.0, 1.0);
            let sv = (cy + (v - 0.5) * aspect_v / zoom).clamp(0.0, 1.0);
            let (pr, pg, pb) = bilinear(px, sw, sh, su, sv);
            sr += pr;
            sg += pg;
            sb += pb;
        }
    }
    (sr / total, sg / total, sb / total)
}

fn bilinear(px: &[u8], sw: u32, sh: u32, u: f32, v: f32) -> (f32, f32, f32) {
    let fx = (u * (sw - 1) as f32).clamp(0.0, (sw - 1) as f32);
    let fy = (v * (sh - 1) as f32).clamp(0.0, (sh - 1) as f32);
    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(sw - 1), (y0 + 1).min(sh - 1));
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let at = |x: u32, y: u32| {
        let i = ((y * sw + x) * 4) as usize;
        (px[i] as f32, px[i + 1] as f32, px[i + 2] as f32)
    };
    let (c00, c10, c01, c11) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let r = mix(mix(c00.0, c10.0, tx), mix(c01.0, c11.0, tx), ty);
    let g = mix(mix(c00.1, c10.1, tx), mix(c01.1, c11.1, tx), ty);
    let b = mix(mix(c00.2, c10.2, tx), mix(c01.2, c11.2, tx), ty);
    (r, g, b)
}

fn to_rgb(c: Color) -> (f32, f32, f32) {
    (c.r * 255.0, c.g * 255.0, c.b * 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_bitmaps_render_and_missing_custom_file_falls_back_cleanly() {
        for (role, key, _) in ALL_PRESETS {
            assert_eq!(AgentRole::from_key(key), Some(role));
            assert!(cached_preset_bitmap(role, false, 32, Shape::Circle).is_some());
            assert!(cached_preset_bitmap(role, true, 32, Shape::Circle).is_some());
        }
        assert!(
            cached_file_bitmap(
                "C:\\nonexistent\\missing-avatar-12345.png",
                AgentRole::Scout,
                false,
                32,
                Shape::Circle
            )
            .is_none()
        );
        assert!(import_custom_avatar(Path::new("C:\\nonexistent\\foo.png"), "test").is_err());
    }
}
