use std::borrow::Cow;

use cpui::{CursorIcon, IconName, Rect, Sizing, Ui};

use crate::{
    chat::Chat,
    chat_ui::motion::{ease, ease_out},
    protocol::Model,
    settings::brand_icons,
    sidebar_menu_ui::{menu_item, menu_sep},
    skin,
    skin_tokens::motion_factor,
};

/// Human-friendly display label for built-in provider IDs; custom provider keys stay intact.
pub(crate) fn provider_label(id: &str) -> Cow<'_, str> {
    let trimmed = id.trim();
    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "openai" => Cow::Borrowed("OpenAI"),
        "openai-codex" => Cow::Borrowed("OpenAI Codex"),
        "anthropic" => Cow::Borrowed("Anthropic"),
        "deepseek" => Cow::Borrowed("DeepSeek"),
        "google" => Cow::Borrowed("Google"),
        "google-vertex" | "vertex" => Cow::Borrowed("Google Vertex"),
        "google-ai-ultra" => Cow::Borrowed("Google AI Ultra"),
        "github-copilot" => Cow::Borrowed("GitHub Copilot"),
        "azure" | "azure-openai" => Cow::Borrowed("Azure OpenAI"),
        "amazon-bedrock" => Cow::Borrowed("Amazon Bedrock"),
        "openrouter" => Cow::Borrowed("OpenRouter"),
        "moonshotai" | "moonshotai-cn" => Cow::Borrowed("Moonshot"),
        "kimi-coding" => Cow::Borrowed("Kimi"),
        "minimax" | "minimax-cn" => Cow::Borrowed("MiniMax"),
        "zhipu" | "zai" | "zai-coding-cn" => Cow::Borrowed("Z.AI"),
        "qwen" | "qwen-token-plan" | "qwen-token-plan-cn" => Cow::Borrowed("Qwen"),
        "xai" => Cow::Borrowed("xAI"),
        "mistral" => Cow::Borrowed("Mistral"),
        "groq" => Cow::Borrowed("Groq"),
        "nvidia" => Cow::Borrowed("NVIDIA"),
        "cerebras" => Cow::Borrowed("Cerebras"),
        "together" => Cow::Borrowed("Together"),
        "fireworks" => Cow::Borrowed("Fireworks"),
        "vercel-ai-gateway" => Cow::Borrowed("Vercel"),
        "cloudflare-ai-gateway" | "cloudflare-workers-ai" => Cow::Borrowed("Cloudflare"),
        "ollama" => Cow::Borrowed("Ollama"),
        "magpie" => Cow::Borrowed("Magpie"),
        _ => Cow::Borrowed(trimmed),
    }
}

/// Groups models by provider, placing the active model's provider first and sorting models
/// within each group by `settings::model_order::rank`.
pub(crate) fn group_models<'a>(
    models: &'a [(Option<Model>, Model)],
    active_provider: Option<&str>,
) -> Vec<(String, Vec<&'a Model>)> {
    let mut groups: Vec<(String, Vec<&'a Model>)> = Vec::new();
    for (_, model) in models {
        if let Some((_, list)) = groups.iter_mut().find(|(p, _)| p == &model.provider) {
            list.push(model);
        } else {
            groups.push((model.provider.clone(), vec![model]));
        }
    }
    for (_, list) in &mut groups {
        list.sort_by_cached_key(|m| crate::settings::model_order::rank(&m.id));
    }
    if let Some(active) = active_provider
        && let Some(pos) = groups.iter().position(|(p, _)| p == active)
        && pos > 0
    {
        let first = groups.remove(pos);
        groups.insert(0, first);
    }
    groups
}

fn matches_query(model: &Model, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    model.display_name().to_lowercase().contains(q)
        || model.id.to_lowercase().contains(q)
        || model.provider.to_lowercase().contains(q)
        || provider_label(&model.provider).to_lowercase().contains(q)
}

pub fn model_list_pane(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    can_back: bool,
    interactive: bool,
    chosen: &mut Option<Model>,
) {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let border = colors.border_subtle;
    let active_provider = chat.model.as_ref().map(|m| m.provider.as_str());
    let all_groups = group_models(&chat.models, active_provider);
    let providers: Vec<String> = all_groups.iter().map(|(p, _)| p.clone()).collect();
    if let Some(sel) = &chat.picker_provider
        && !providers.iter().any(|p| p == sel)
    {
        chat.picker_provider = None;
    }

    let mut search_submitted = false;
    let mut go_back = false;
    let mut next_provider = chat.picker_provider.clone();
    let mut clear_query = false;

    ui.column().w_fill().gap(2.0).children(|ui| {
        // Unified top bar: compact back button + native soft-surface search input.
        ui.row()
            .w_fill()
            .px(4.0)
            .pt(4.0)
            .pb(4.0)
            .gap(6.0)
            .items_center()
            .children(|ui| {
                if can_back {
                    let (_, back) = ui
                        .row()
                        .size(28.0, 28.0)
                        .center()
                        .rounded(layout.item_radius)
                        .hover(|s| s.bg(colors.hover))
                        .as_button("返回", None)
                        .children_with_response(|ui| {
                            ui.icon(IconName::ArrowLeft)
                                .size(14)
                                .text_color(colors.secondary)
                                .passive();
                        });
                    if back.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if back.clicked() {
                        go_back = true;
                    }
                }
                ui.row()
                    .fill()
                    .h(28.0)
                    .px(8.0)
                    .gap(6.0)
                    .items_center()
                    .rounded(layout.item_radius)
                    .bg(colors.hover)
                    .border(1, colors.border_subtle)
                    .focus_within(|s| s.bg(colors.surface).border(1, colors.blue))
                    .children(|ui| {
                        ui.icon(IconName::Search)
                            .size(13)
                            .text_color(colors.tertiary)
                            .passive();
                        let prev = chat.picker_query.clone();
                        let mut input = ui
                            .text_input(&mut chat.picker_query)
                            .bare()
                            .small()
                            .placeholder("搜索模型或供应商…")
                            .w_fill();
                        if interactive {
                            input = input.autofocus();
                        }
                        let resp = input.response();
                        search_submitted = resp.submitted();
                        if chat.picker_query != prev && !chat.picker_query.trim().is_empty() {
                            next_provider = None;
                        }
                        if !chat.picker_query.is_empty() {
                            let (_, clear) = ui
                                .row()
                                .size(18.0, 18.0)
                                .center()
                                .rounded(999.0)
                                .hover(|s| s.bg(colors.hover))
                                .children_with_response(|ui| {
                                    ui.icon(IconName::Close)
                                        .size(11)
                                        .text_color(colors.tertiary)
                                        .passive();
                                });
                            if clear.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if clear.clicked() {
                                clear_query = true;
                            }
                        }
                    });
            });

        // Quick provider filter pills when 2+ providers are available.
        if providers.len() >= 2 {
            ui.scroll()
                .flex_row()
                .w_fill()
                .px(4.0)
                .pb(4.0)
                .gap(4.0)
                .items_center()
                .children(|ui| {
                    if provider_pill(ui, None, "全部", next_provider.is_none()) {
                        next_provider = None;
                    }
                    for prov in &providers {
                        let active = next_provider.as_deref() == Some(prov.as_str());
                        let label = provider_label(prov);
                        if provider_pill(ui, Some(prov.as_str()), &label, active) {
                            next_provider = (!active).then(|| prov.clone());
                        }
                    }
                });
        }

        ui.row().w_fill().px(4.0).pb(2.0).children(|ui| {
            ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
                p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), border);
            });
        });

        let q = chat.picker_query.trim().to_lowercase();
        let filtered: Vec<(&str, Vec<&Model>)> = all_groups
            .iter()
            .filter(|(prov, _)| {
                next_provider
                    .as_deref()
                    .is_none_or(|sel| sel == prov.as_str())
            })
            .filter_map(|(prov, list)| {
                let hits: Vec<&Model> = list
                    .iter()
                    .copied()
                    .filter(|m| matches_query(m, &q))
                    .collect();
                (!hits.is_empty()).then_some((prov.as_str(), hits))
            })
            .collect();

        if search_submitted
            && let Some(first) = filtered.first().and_then(|(_, list)| list.first())
        {
            *chosen = Some((*first).clone());
            ui.close_popover();
        }

        // Smooth fade/rise whenever switching provider filter pills or refining search.
        let swap_t = ui.animate_from(
            ("mp-list-swap", next_provider.as_deref(), q.as_str()),
            0.0,
            1.0,
            motion_factor("dur-fast"),
        );
        let swap_eased = ease_out(swap_t);

        ui.scroll().w_fill().max_h(300.0).children(|ui| {
            ui.column()
                .w_fill()
                .pl(2.0)
                .pr(10.0)
                .gap(1.0)
                .opacity(swap_eased)
                .offset(0.0, 4.0 * (1.0 - swap_eased))
                .children(|ui| {
                    if filtered.is_empty() {
                        ui.row().w_fill().py(18.0).center().children(|ui| {
                            ui.text("没有匹配的模型")
                                .text_size(13.0)
                                .text_color(colors.tertiary);
                        });
                    } else {
                        for (gi, (prov, list)) in filtered.iter().enumerate() {
                            if gi > 0 {
                                ui.row().w_fill().px(6.0).py(4.0).children(|ui| {
                                    ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
                                        p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), border);
                                    });
                                });
                            }
                            // Provider section header: brand mark + friendly name + model count.
                            ui.row()
                                .w_fill()
                                .px(6.0)
                                .pt(if gi == 0 { 2.0 } else { 3.0 })
                                .pb(2.0)
                                .gap(6.0)
                                .items_center()
                                .children(|ui| {
                                    brand_icons::provider_mark(ui, prov, 13.0);
                                    ui.text(provider_label(prov))
                                        .text_size(11.5)
                                        .font_medium()
                                        .text_color(colors.secondary)
                                        .truncate();
                                    ui.spacer();
                                    ui.text(format!("{}", list.len()))
                                        .text_size(11.0)
                                        .text_color(colors.tertiary)
                                        .no_shrink();
                                });

                            for model in list {
                                let active = chat.model.as_ref() == Some(*model);
                                let (_, item) = ui
                                    .row()
                                    .w_fill()
                                    .h(29.0)
                                    .px(8.0)
                                    .gap(6.0)
                                    .rounded(layout.item_radius)
                                    .items_center()
                                    .when(active, |r| r.bg(colors.selected))
                                    .hover(|s| {
                                        s.bg(if active {
                                            colors.selected
                                        } else {
                                            colors.hover
                                        })
                                    })
                                    .children_with_response(|ui| {
                                        if active {
                                            ui.text(model.display_name())
                                                .text_size(13.0)
                                                .font_medium()
                                                .text_color(colors.primary)
                                                .truncate()
                                                .w_fill();
                                        } else {
                                            ui.text(model.display_name())
                                                .text_size(13.0)
                                                .text_color(colors.primary)
                                                .truncate()
                                                .w_fill();
                                        }
                                        if active {
                                            ui.icon(IconName::Check)
                                                .size(14)
                                                .text_color(colors.primary)
                                                .passive();
                                        }
                                    });
                                if item.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if item.clicked() {
                                    *chosen = Some((*model).clone());
                                    ui.close_popover();
                                }
                            }
                        }
                    }
                });
        });

        menu_sep(ui);
        if menu_item(ui, IconName::Settings, "管理模型与账号", None, false).clicked() {
            ui.close_popover();
            ui.trigger(crate::settings::Navigation::Models);
        }
    });

    if clear_query {
        chat.picker_query.clear();
    }
    chat.picker_provider = next_provider;
    if go_back {
        chat.picker_models_view = false;
        chat.picker_query.clear();
        chat.picker_provider = None;
    }
}

fn provider_pill(ui: &mut Ui<'_>, provider_id: Option<&str>, label: &str, active: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let key = provider_id.unwrap_or("__all__");
    let t = ui.animate_curve(
        ("mp-pill", key),
        f32::from(active),
        motion_factor("dur-fast"),
        ease,
    );
    let bg = colors.hover.alpha(0.0).mix(colors.selected, t);
    let border = colors.border_subtle.mix(colors.border_strong, t);
    let fg = colors.secondary.mix(colors.primary, t);
    let (_, pill) = ui
        .row()
        .h(24.0)
        .px(8.0)
        .gap(5.0)
        .items_center()
        .rounded(999.0)
        .bg(bg)
        .border(1, border)
        .hover(|s| {
            s.bg(if active {
                colors.selected
            } else {
                colors.hover
            })
        })
        .children_with_response(|ui| {
            if let Some(id) = provider_id {
                brand_icons::provider_mark(ui, id, 12.0);
            }
            ui.text(label)
                .text_size(11.5)
                .font_medium()
                .text_color(fg)
                .no_shrink();
        });
    if pill.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    pill.clicked()
}

#[cfg(test)]
mod tests {
    use cpui::{Context, Locale, Offscreen, Theme};
    use serde_json::json;

    use super::*;
    use crate::{visual::Preview, visual_fixture::fixture, worker::Worker};

    fn mk(provider: &str, id: &str, name: &str) -> Model {
        serde_json::from_value(json!({
            "provider": provider,
            "id": id,
            "name": name,
        }))
        .unwrap()
    }

    #[test]
    fn group_models_places_active_provider_first_and_merges_interleaved_entries() {
        let models = vec![
            (None, mk("anthropic", "claude-sonnet-4-6", "Claude Sonnet 4.6")),
            (None, mk("openai", "gpt-5.2", "GPT-5.2")),
            (None, mk("anthropic", "claude-opus-4-6", "Claude Opus 4.6")),
            (None, mk("deepseek", "deepseek-flash", "DeepSeek Flash")),
        ];
        let grouped = group_models(&models, Some("deepseek"));
        let order: Vec<&str> = grouped.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(order, vec!["deepseek", "anthropic", "openai"]);
        assert_eq!(grouped[1].1.len(), 2);
    }

    #[test]
    fn model_picker_auto_refreshes_on_expand_groups_providers_and_filters_by_search() {
        let mut app = Preview(fixture(false));
        let (worker, mut inbox) = Worker::recording();
        app.0.chat.worker = Some(worker);
        app.0.chat.connected = true;
        let active = mk("deepseek", "deepseek-flash", "DeepSeek Flash");
        app.0.chat.model = Some(active.clone());
        app.0.chat.model_choice = Some(active.clone());
        app.0.chat.models = vec![
            (Some(active.clone()), active),
            (None, mk("openai", "gpt-6.2-sol", "GPT-6.2 Sol")),
            (None, mk("openai", "gpt-6.3-astra", "GPT-6.3 Astra")),
            (None, mk("anthropic", "claude-sonnet-4-6", "Claude Sonnet 4.6")),
        ];

        let mut ctx = Context::new(Theme {
            motion: 0.0,
            ..skin::theme(false)
        });
        ctx.set_locale(Locale::zh_cn());
        let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
        let click = |ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, x: f32, y: f32| {
            ctx.input.pointer = Some((x, y));
            ctx.frame(target, app);
            (ctx.input.down, ctx.input.pressed) = (true, true);
            ctx.frame(target, app);
            (ctx.input.down, ctx.input.pressed, ctx.input.released) = (false, false, true);
            ctx.frame(target, app);
            ctx.input.released = false;
            for _ in 0..3 {
                ctx.frame(target, app);
            }
        };
        for _ in 0..3 {
            ctx.frame(&mut target, &mut app);
        }

        // 1. Click model trigger ("DeepSeek Flash") in composer toolbar to open the popover.
        let trigger_bounds = ctx
            .accessibility()
            .nodes
            .iter()
            .find_map(|(_, n)| {
                n.value()
                    .or_else(|| n.label())
                    .filter(|t| t.contains("DeepSeek Flash"))
                    .and_then(|_| n.bounds())
            })
            .expect("model trigger label");
        click(
            &mut ctx,
            &mut target,
            &mut app,
            ((trigger_bounds.x0 + trigger_bounds.x1) / 2.0) as f32,
            ((trigger_bounds.y0 + trigger_bounds.y1) / 2.0) as f32,
        );

        // 2. Click the top model header row inside the popover (lowest y among matching labels) to expand the model list.
        let header_bounds = ctx
            .accessibility()
            .nodes
            .iter()
            .filter_map(|(_, n)| {
                n.value()
                    .or_else(|| n.label())
                    .filter(|t| t.contains("DeepSeek Flash"))
                    .and_then(|_| n.bounds())
            })
            .min_by(|a, b| a.y0.total_cmp(&b.y0))
            .expect("popover model header row");
        click(
            &mut ctx,
            &mut target,
            &mut app,
            ((header_bounds.x0 + header_bounds.x1) / 2.0) as f32,
            ((header_bounds.y0 + header_bounds.y1) / 2.0) as f32,
        );

        // Auto-refreshed exactly once on expand!
        let sent: Vec<serde_json::Value> = std::iter::from_fn(|| inbox.try_recv().ok()).collect();
        let refresh_count = sent.iter().filter(|v| v["type"] == "refresh_models").count();
        assert_eq!(refresh_count, 1, "expected 1 auto refresh_models on expand, got {sent:?}");

        let labels: Vec<String> = ctx
            .accessibility()
            .nodes
            .iter()
            .filter_map(|(_, n)| n.label().or_else(|| n.value()).map(str::to_owned))
            .collect();
        assert!(
            !labels.iter().any(|l| l.contains("刷新模型列表")),
            "manual 刷新模型列表 button should be removed"
        );
        assert!(
            labels.iter().any(|l| l == "OpenAI") && labels.iter().any(|l| l == "DeepSeek"),
            "expected grouped provider headers/pills, got {labels:?}"
        );

        // Search filters down to matching model cleanly.
        app.0.chat.picker_query = "astra".into();
        for _ in 0..2 {
            ctx.frame(&mut target, &mut app);
        }
        let filtered: Vec<String> = ctx
            .accessibility()
            .nodes
            .iter()
            .filter_map(|(_, n)| n.label().or_else(|| n.value()).map(str::to_owned))
            .collect();
        assert!(filtered.iter().any(|l| l == "GPT-6.3 Astra"));
        assert!(!filtered.iter().any(|l| l == "Claude Sonnet 4.6"));
    }

    #[test]
    fn composer_right_click_menu_supports_select_all_and_cut() {
        let mut app = Preview(fixture(false));
        app.0.chat.draft = "hello piazza".into();
        let mut ctx = Context::new(Theme {
            motion: 0.0,
            ..skin::theme(false)
        });
        ctx.set_locale(Locale::zh_cn());
        let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
        for _ in 0..3 {
            ctx.frame(&mut target, &mut app);
        }

        let input_bounds = ctx
            .accessibility()
            .nodes
            .iter()
            .find_map(|(_, n)| {
                n.value()
                    .filter(|v| *v == "hello piazza")
                    .and_then(|_| n.bounds())
            })
            .expect("composer textarea bounds");
        let cx = ((input_bounds.x0 + input_bounds.x1) / 2.0) as f32;
        let cy = ((input_bounds.y0 + input_bounds.y1) / 2.0) as f32;

        // Right-click composer textarea to open context menu.
        ctx.input.pointer = Some((cx, cy));
        ctx.frame(&mut target, &mut app);
        ctx.input.secondary = true;
        ctx.frame(&mut target, &mut app);
        ctx.input.secondary = false;
        ctx.frame(&mut target, &mut app);

        let find_item = |ctx: &Context, name: &str| {
            ctx.accessibility()
                .nodes
                .iter()
                .find_map(|(_, n)| (n.label() == Some(name)).then(|| n.bounds()).flatten())
        };
        assert!(find_item(&ctx, "剪切").is_some(), "missing 剪切 menu item");
        assert!(find_item(&ctx, "复制").is_some(), "missing 复制 menu item");
        assert!(find_item(&ctx, "粘贴").is_some(), "missing 粘贴 menu item");
        let sel_all = find_item(&ctx, "全选").expect("missing 全选 menu item");

        // Click 全选
        ctx.input.pointer = Some((((sel_all.x0 + sel_all.x1) / 2.0) as f32, ((sel_all.y0 + sel_all.y1) / 2.0) as f32));
        ctx.frame(&mut target, &mut app);
        (ctx.input.down, ctx.input.pressed) = (true, true);
        ctx.frame(&mut target, &mut app);
        (ctx.input.down, ctx.input.pressed, ctx.input.released) = (false, false, true);
        ctx.frame(&mut target, &mut app);
        ctx.input.released = false;
        ctx.frame(&mut target, &mut app);

        // Right-click again (selection must be preserved!) and click 剪切.
        ctx.input.pointer = Some((cx, cy));
        ctx.frame(&mut target, &mut app);
        ctx.input.secondary = true;
        ctx.frame(&mut target, &mut app);
        ctx.input.secondary = false;
        ctx.frame(&mut target, &mut app);

        let cut = find_item(&ctx, "剪切").expect("missing 剪切 after select all");
        ctx.input.pointer = Some((((cut.x0 + cut.x1) / 2.0) as f32, ((cut.y0 + cut.y1) / 2.0) as f32));
        ctx.frame(&mut target, &mut app);
        (ctx.input.down, ctx.input.pressed) = (true, true);
        ctx.frame(&mut target, &mut app);
        (ctx.input.down, ctx.input.pressed, ctx.input.released) = (false, false, true);
        let out = ctx.frame(&mut target, &mut app);
        ctx.input.released = false;
        assert_eq!(out.clipboard.as_deref(), Some("hello piazza"));
        assert!(app.0.chat.draft.is_empty());
    }

    #[test]
    fn model_picker_animates_width_smoothly_between_simple_and_list_views() {
        let mut app = Preview(fixture(false));
        let (worker, _inbox) = Worker::recording();
        app.0.chat.worker = Some(worker);
        app.0.chat.connected = true;
        app.0.chat.error = None;
        let active = mk("magpie", "deepseek-flash", "DeepSeek Flash");
        app.0.chat.model = Some(active.clone());
        app.0.chat.model_choice = Some(active.clone());
        app.0.chat.models = vec![
            (Some(active.clone()), active),
            (None, mk("openai", "gpt-6.3-astra", "GPT-6.3 Astra")),
            (None, mk("openai", "gpt-6.2-sol", "GPT-6.2 Sol")),
        ];
        let mut theme = skin::theme(false);
        theme.motion = 0.25;
        let mut ctx = Context::new(theme);
        ctx.set_locale(Locale::zh_cn());
        let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
        let t0 = std::time::Instant::now();
        ctx.input.time = Some(t0);
        for i in 0..3 {
            ctx.input.time = Some(t0 + std::time::Duration::from_millis(i * 16));
            ctx.frame(&mut target, &mut app);
        }

        let trigger = ctx
            .accessibility()
            .nodes
            .iter()
            .find_map(|(_, n)| {
                n.value()
                    .or_else(|| n.label())
                    .filter(|t| t.contains("DeepSeek Flash"))
                    .and_then(|_| n.bounds())
            })
            .expect("trigger");
        let cx = ((trigger.x0 + trigger.x1) / 2.0) as f32;
        let cy = ((trigger.y0 + trigger.y1) / 2.0) as f32;
        ctx.input.pointer = Some((cx, cy));
        ctx.input.time = Some(t0 + std::time::Duration::from_millis(60));
        ctx.frame(&mut target, &mut app);
        (ctx.input.down, ctx.input.pressed) = (true, true);
        ctx.input.time = Some(t0 + std::time::Duration::from_millis(76));
        ctx.frame(&mut target, &mut app);
        (ctx.input.down, ctx.input.pressed, ctx.input.released) = (false, false, true);
        ctx.input.time = Some(t0 + std::time::Duration::from_millis(92));
        ctx.frame(&mut target, &mut app);
        ctx.input.released = false;
        // Let popover fade-in finish in simple_pane (width = 254).
        for step in 1..=12 {
            ctx.input.time = Some(t0 + std::time::Duration::from_millis(92 + step * 30));
            ctx.frame(&mut target, &mut app);
        }
        let popover_width = |ctx: &Context| -> f32 {
            ctx.accessibility()
                .nodes
                .iter()
                .find_map(|(_, n)| {
                    (n.role() == cpui::accesskit::Role::Group)
                        .then(|| n.bounds())
                        .flatten()
                        .map(|b| (b.x1 - b.x0) as f32)
                })
                .expect("popover group bounds")
        };
        let simple_w = popover_width(&ctx);
        assert!(
            (simple_w - 254.0).abs() < 2.0,
            "simple pane width should be ~254, got {simple_w}"
        );

        // Toggle into model list view and step ~60ms into the transition: width must interpolate!
        app.0.chat.picker_models_view = true;
        let mut saw_mid = false;
        let mut prev_w = simple_w;
        for step in 1..=20 {
            ctx.input.time = Some(t0 + std::time::Duration::from_millis(452 + step * 16));
            ctx.frame(&mut target, &mut app);
            let w = popover_width(&ctx);
            if w > 256.0 && w < 298.0 {
                saw_mid = true;
            }
            assert!(w >= prev_w - 0.5, "width must expand monotonically: {prev_w} -> {w}");
            prev_w = w;
        }
        assert!(saw_mid, "expected smooth intermediate popover width frames between 254 and 300");
        assert!(
            (prev_w - 300.0).abs() < 2.0,
            "settled list pane width should be ~300, got {prev_w}"
        );
    }

    #[test]
    #[ignore = "captures light & dark model picker + context menu previews into PIAZZA_PICKER_PREVIEW"]
    fn capture_model_picker_previews() {
        let dir = std::path::PathBuf::from(
            std::env::var("PIAZZA_PICKER_PREVIEW").expect("PIAZZA_PICKER_PREVIEW"),
        );
        std::fs::create_dir_all(&dir).unwrap();

        let save_png = |path: std::path::PathBuf, target: &Offscreen| {
            let f = target.snapshot();
            let mut file = std::fs::File::create(path).unwrap();
            let mut enc = png::Encoder::new(&mut file, f.width, f.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let mut rgba = Vec::with_capacity(f.pixels.len() * 4);
            for p in &f.pixels {
                rgba.extend_from_slice(&[
                    ((p >> 16) & 0xff) as u8,
                    ((p >> 8) & 0xff) as u8,
                    (p & 0xff) as u8,
                    ((p >> 24) & 0xff) as u8,
                ]);
            }
            w.write_image_data(&rgba).unwrap();
        };

        for (tag, dark) in [("light", false), ("dark", true)] {
            let mut app = Preview(fixture(dark));
            let (worker, _inbox) = Worker::recording();
            app.0.chat.worker = Some(worker);
            app.0.chat.connected = true;
            app.0.chat.error = None;
            let active = mk("magpie", "deepseek-flash", "DeepSeek Flash");
            app.0.chat.model = Some(active.clone());
            app.0.chat.model_choice = Some(active.clone());
            app.0.chat.models = vec![
                (Some(active.clone()), active),
                (None, mk("openai", "gpt-6.3-astra", "GPT-6.3 Astra")),
                (None, mk("openai", "gpt-6.2-astra", "GPT-6.2 Astra")),
                (None, mk("openai", "gpt-6.2-sol", "GPT-6.2 Sol")),
                (None, mk("openai", "gpt-6.1-sol", "GPT-6.1 Sol")),
                (None, mk("openai", "gpt-6.1-terra", "GPT-6.1 Terra")),
                (None, mk("openai", "gpt-6-astra", "GPT-6 Astra")),
                (None, mk("openai", "gpt-6-luna", "GPT-6 Luna")),
                (None, mk("servenAI", "claude-opus-4-6", "Claude Opus 4.6")),
                (None, mk("servenAI", "claude-sonnet-4-6", "Claude Sonnet 4.6")),
            ];
            let mut ctx = Context::new(Theme {
                motion: 0.0,
                ..skin::theme(dark)
            });
            ctx.set_locale(Locale::zh_cn());
            let mut target = Offscreen::new(1100.0, 760.0, 2.0).unwrap();
            let click = |ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, x: f32, y: f32| {
                ctx.input.pointer = Some((x, y));
                ctx.frame(target, app);
                (ctx.input.down, ctx.input.pressed) = (true, true);
                ctx.frame(target, app);
                (ctx.input.down, ctx.input.pressed, ctx.input.released) = (false, false, true);
                ctx.frame(target, app);
                ctx.input.released = false;
                for _ in 0..3 {
                    ctx.frame(target, app);
                }
            };
            for _ in 0..3 {
                ctx.frame(&mut target, &mut app);
            }
            let trigger = ctx
                .accessibility()
                .nodes
                .iter()
                .find_map(|(_, n)| {
                    n.value()
                        .or_else(|| n.label())
                        .filter(|t| t.contains("DeepSeek Flash"))
                        .and_then(|_| n.bounds())
                })
                .expect("trigger");
            click(
                &mut ctx,
                &mut target,
                &mut app,
                ((trigger.x0 + trigger.x1) / 2.0) as f32,
                ((trigger.y0 + trigger.y1) / 2.0) as f32,
            );
            let header = ctx
                .accessibility()
                .nodes
                .iter()
                .filter_map(|(_, n)| {
                    n.value()
                        .or_else(|| n.label())
                        .filter(|t| t.contains("DeepSeek Flash"))
                        .and_then(|_| n.bounds())
                })
                .min_by(|a, b| a.y0.total_cmp(&b.y0))
                .expect("header");
            click(
                &mut ctx,
                &mut target,
                &mut app,
                ((header.x0 + header.x1) / 2.0) as f32,
                ((header.y0 + header.y1) / 2.0) as f32,
            );
            save_png(dir.join(format!("model-picker-{tag}.png")), &target);

            // Also capture redesigned Swarm Message Board with Markdown & code blocks!
            let mut swarm_app = Preview(fixture(dark));
            let (sw_worker, _sw_inbox) = Worker::recording();
            swarm_app.0.chat.worker = Some(sw_worker);
            swarm_app.0.chat.connected = true;
            swarm_app.0.chat.error = None;
            swarm_app.0.chat.swarm.update(Some(crate::swarm::model::SwarmView {
                id: "sw-preview".into(),
                phase: crate::swarm::model::SwarmPhase::Running,
                goal: "制作离线单文件鹈鹕骑自行车 SVG 动画，不测试".into(),
                workspace: "worktree".into(),
                members: vec![
                    crate::swarm::model::SwarmMember {
                        name: "art".into(),
                        color_index: 0,
                        status: crate::swarm::model::MemberStatus::Working,
                        ..Default::default()
                    },
                    crate::swarm::model::SwarmMember {
                        name: "motion".into(),
                        color_index: 1,
                        status: crate::swarm::model::MemberStatus::Working,
                        ..Default::default()
                    },
                ],
                board: vec![
                    crate::swarm::model::BoardPost {
                        seq: 1,
                        from: "art".into(),
                        to: vec!["coordinator".into()],
                        intent: "sync".into(),
                        text: "1. **长嘴、小钩、下垂喉囊。** 上喙用浅金色，末端留一个向下的小钩；以下以嘴根为 `(0,0)`、面朝右：\n\n```svg\n<path fill=\"#E8A37A\" d=\"M0 0Q24-4 58 4Q65 5 62 11Q48 13 35 23\"/>\n<circle cx=\"-7\" cy=\"-3\" r=\"2.2\" fill=\"#243746\"/>\n```\n\n2. **浅青潮线和三截白色浪沫。** 下面按 `128` 单位宽绘制，可随画幅横向拉伸。".into(),
                        ts: 1,
                    },
                    crate::swarm::model::BoardPost {
                        seq: 2,
                        from: "motion".into(),
                        to: vec!["art".into(), "coordinator".into()],
                        intent: "question".into(),
                        text: "请问 `#crank` 的半径是否固定为 `32`？这样我可以按 `rotate(θ)` 对齐双脚踏板。".into(),
                        ts: 2,
                    },
                    crate::swarm::model::BoardPost {
                        seq: 3,
                        from: "system".into(),
                        to: vec![],
                        intent: "system".into(),
                        text: "蜂群已完成合并：已写入 `Downloads/pelican-bike.html`，可直接双击打开。".into(),
                        ts: 3,
                    },
                ],
                ..Default::default()
            }));
            swarm_app.0.chat.swarm.tab = crate::swarm::model::SwarmTab::Board;
            swarm_app.0.panel.open_swarm();
            let mut sw_ctx = Context::new(Theme {
                motion: 0.0,
                ..skin::theme(dark)
            });
            sw_ctx.set_locale(Locale::zh_cn());
            let mut sw_target = Offscreen::new(1100.0, 760.0, 2.0).unwrap();
            for _ in 0..4 {
                sw_ctx.frame(&mut sw_target, &mut swarm_app);
            }
            save_png(dir.join(format!("swarm-board-{tag}.png")), &sw_target);

            // Also capture bottom composer right-click context menu!
            if !dark {
                let mut rc_app = Preview(fixture(false));
                let (rc_worker, _rc_inbox) = Worker::recording();
                rc_app.0.chat.worker = Some(rc_worker);
                rc_app.0.chat.connected = true;
                rc_app.0.chat.error = None;
                rc_app.0.chat.draft = "测试右键菜单复制粘贴".into();
                let mut rc_ctx = Context::new(Theme {
                    motion: 0.0,
                    ..skin::theme(false)
                });
                rc_ctx.set_locale(Locale::zh_cn());
                let mut rc_target = Offscreen::new(1100.0, 760.0, 2.0).unwrap();
                for _ in 0..3 {
                    rc_ctx.frame(&mut rc_target, &mut rc_app);
                }
                let ib = rc_ctx
                    .accessibility()
                    .nodes
                    .iter()
                    .find_map(|(_, n)| {
                        n.value()
                            .filter(|v| *v == "测试右键菜单复制粘贴")
                            .and_then(|_| n.bounds())
                    })
                    .expect("composer input bounds");
                rc_ctx.input.pointer = Some((
                    ((ib.x0 + ib.x1) / 2.0) as f32,
                    ((ib.y0 + ib.y1) / 2.0) as f32,
                ));
                rc_ctx.frame(&mut rc_target, &mut rc_app);
                rc_ctx.input.secondary = true;
                rc_ctx.frame(&mut rc_target, &mut rc_app);
                rc_ctx.input.secondary = false;
                for _ in 0..3 {
                    rc_ctx.frame(&mut rc_target, &mut rc_app);
                }
                save_png(dir.join("composer-context-menu-light.png"), &rc_target);
            }
        }
    }
}
