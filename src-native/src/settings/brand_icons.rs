use std::{cell::RefCell, collections::HashMap};

use crate::{chat_ui::motion::ease, sidebar_icons::settings::LAYERS, skin, skin_tokens::px};
use cpui::{Bitmap, Rect, Ui};

macro_rules! logos {
    ($($shared:literal),* ; $($pair:literal),*) => {
        fn asset(key: &str, dark: bool) -> Option<(&'static str, &'static [u8])> {
            match key {
                $($shared => Some(($shared, include_bytes!(concat!("../../assets/brands/", $shared, ".png")))),)*
                $($pair => Some(($pair, if dark {
                    include_bytes!(concat!("../../assets/brands/", $pair, "-dark.png"))
                } else {
                    include_bytes!(concat!("../../assets/brands/", $pair, ".png"))
                })),)*
                _ => None,
            }
        }
        #[cfg(test)]
        const BRANDS: &[&str] = &[$($shared,)* $($pair,)*];
    }
}

logos!(
    "codex", "claude", "google", "gemini", "deepseek", "bedrock", "ling", "azure", "cloudflare", "fireworks", "googlecloud", "huggingface", "meta",
    "minimax", "mistral", "nvidia", "openrouter", "qwen", "together", "zhipu", "cohere", "perplexity", "modelscope" ;
    "openai", "anthropic", "githubcopilot", "grok", "xai",
    "magpie", "baseten", "cerebras", "groq", "kimi", "moonshot", "opencode", "typesafeai", "vercel", "xiaomimimo", "zai", "ollama"
);

fn provider(id: &str) -> Option<&'static str> {
    let id = id.trim().to_ascii_lowercase();
    let key = id.strip_prefix("custom-").unwrap_or(&id);
    let brand = match key {
        "openai-codex" | "openai codex" => "codex",
        "github-copilot" | "github copilot" => "githubcopilot",
        "google-vertex" | "vertex" => "googlecloud",
        "google-ai-ultra" => "gemini",
        "amazon-bedrock" => "bedrock",
        "ant-ling" => "ling",
        "azure-openai" => "azure",
        "cloudflare-ai-gateway" | "cloudflare-workers-ai" => "cloudflare",
        "kimi-coding" => "kimi",
        "minimax-cn" => "minimax",
        "moonshotai" | "moonshotai-cn" => "moonshot",
        "opencode-go" => "opencode",
        "typesafe" => "typesafeai",
        "vercel-ai-gateway" => "vercel",
        "zai-coding-cn" | "z.ai" => "zai",
        "xiaomi" | "mimo" => "xiaomimimo",
        k if k.starts_with("xiaomi-token-plan-") => "xiaomimimo",
        k if k.starts_with("qwen-token-plan") => "qwen",
        other => other,
    };
    asset(brand, false).map(|(key, _)| key)
}

fn family(text: &str) -> Option<&'static str> {
    let text = text.rsplit('/').next()?.trim().to_ascii_lowercase();
    let token = text.split(['-', ' ', '.', ':', '_', '@']).next()?;
    Some(match token {
        "claude" => "claude",
        "gemini" | "gemma" | "imagen" | "veo" => "gemini",
        "grok" => "grok",
        "kimi" => "kimi",
        "glm" => "zhipu",
        "llama" => "meta",
        "mistral" | "mixtral" | "codestral" | "devstral" => "mistral",
        "gpt" if text.contains("codex") => "codex",
        "gpt" | "chatgpt" | "o1" | "o3" | "o4" => "openai",
        k if k.starts_with("qwen") => "qwen",
        other => return provider(other),
    })
}

type Cache = HashMap<(&'static str, bool, usize), Bitmap>;
thread_local! { static ICONS: RefCell<Cache> = RefCell::default(); }

fn show(ui: &mut Ui<'_>, brand: Option<&str>, size: f32) -> bool {
    let dark = ui.theme().is_dark();
    let Some((key, bytes)) = brand.and_then(|b| asset(b, dark)) else {
        return false;
    };
    let side = (size * ui.scale()).round().clamp(1., 80.) as usize;
    let image = ICONS.with_borrow_mut(|icons| {
        let id = (key, dark, side);
        if let Some(bmp) = icons.get(&id) {
            return Some(bmp.clone());
        }
        let source = Bitmap::from_png(bytes).ok()?;
        let bmp = crate::bitmap_sample::frame(&source, 0, side, 1)?;
        icons.insert(id, bmp.clone());
        Some(bmp)
    });
    if let Some(image) = image {
        ui.image(&image).size(size, size).passive();
        return true;
    }
    false
}

/// Renders a compact provider logo (light/dark aware) or a stable geometric mark for custom gateways.
pub(crate) fn provider_mark(ui: &mut Ui<'_>, key: &str, size: f32) {
    let colors = skin::palette(ui.theme().is_dark());
    let brand = provider(key);
    if !show(ui, brand, size) {
        let bits = key
            .bytes()
            .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
        let color = [
            colors.blue_link,
            colors.agent_scout,
            colors.agent_builder,
            colors.agent_accent,
        ][(bits % 4) as usize];
        ui.canvas(size, size).passive().paint(move |p| {
            let step = size / 3.;
            for i in 0..9 {
                let x = (i % 3) as f32 * step;
                let y = (i / 3) as f32 * step;
                let a = if bits & (4 << i) != 0 || i == 4 {
                    1.
                } else {
                    0.28
                };
                p.rounded(
                    Rect::new(x + step * 0.1, y + step * 0.1, step * 0.8, step * 0.8),
                    step * 0.26,
                    color.alpha(a),
                );
            }
        });
    }
}

pub(super) fn tile(ui: &mut Ui<'_>, key: &str, name: &str, open: bool) {
    let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
    let emphasis = ui.animate_curve("catalog-icon", f32::from(open), 1.0, ease);
    let brand = provider(key).or_else(|| provider(name));
    ui.row()
        .size(layout.nav_indent, layout.nav_indent)
        .center()
        .bg(colors.hover.mix(colors.blue.alpha(0.10), emphasis))
        .rounded(layout.item_radius)
        .children(|ui| {
            let size = px("sp-5");
            if !show(ui, brand, size) {
                // Stable local mark for unknown gateways. Never contact a configured host for artwork.
                let bits = key
                    .bytes()
                    .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
                let color = [
                    colors.blue_link,
                    colors.agent_scout,
                    colors.agent_builder,
                    colors.agent_accent,
                ][(bits % 4) as usize];
                ui.canvas(size, size).passive().paint(move |p| {
                    let step = size / 3.;
                    for i in 0..9 {
                        let x = (i % 3) as f32 * step;
                        let y = (i / 3) as f32 * step;
                        let a = if bits & (4 << i) != 0 || i == 4 {
                            1.
                        } else {
                            0.28
                        };
                        p.rounded(
                            Rect::new(x + step * 0.1, y + step * 0.1, step * 0.8, step * 0.8),
                            step * 0.26,
                            color.alpha(a),
                        );
                    }
                });
            }
        });
}

pub(super) fn model(ui: &mut Ui<'_>, key: &str, id: &str, name: &str) {
    let brand = family(id)
        .or_else(|| family(name))
        .or_else(|| provider(key));
    if !show(ui, brand, px("sp-4")) {
        LAYERS.show(ui, skin::palette(ui.theme().is_dark()).secondary);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logos_decode_and_scale_for_both_themes() {
        for &name in BRANDS {
            for dark in [false, true] {
                let bmp = Bitmap::from_png(asset(name, dark).unwrap().1).unwrap();
                assert_eq!(bmp.size(), (80, 80));
                let small = crate::bitmap_sample::frame(&bmp, 0, 16, 1).unwrap();
                assert!(small.rgba().chunks_exact(4).any(|p| p[3] > 128), "{name}");
            }
        }
    }
    #[test]
    fn provider_aliases_and_namespaced_models_use_separate_marks() {
        assert_eq!(provider("openai-codex"), Some("codex"));
        assert_eq!(provider("OpenAI"), Some("openai"));
        assert_eq!(provider("custom-magpie"), Some("magpie"));
        assert_eq!(provider("custom-openai-compatible"), None);
        assert_eq!(family("gateway/DeepSeek-V4-flash"), Some("deepseek"));
        assert_eq!(family("Grok-4.7"), Some("grok"));
        assert_eq!(family("claude-sonnet-4"), Some("claude"));
        assert_eq!(family("not-gpt"), None);
    }
}
