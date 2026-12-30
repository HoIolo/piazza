use cpui::{Color, Rect, Sizing, Stroke, Ui};
use serde_json::Value;

use super::{
    motion,
    state::UiState,
    thinking, tool_group,
    tool_row::{self, Activity},
    tool_thumbnail,
    types::{MessageImage, ToolExec},
};
use crate::skin;

#[cfg(test)]
#[path = "tool_images_tests.rs"]
mod tests;

pub(super) const IMAGE_ICON: &str = "piazza-image-group";

pub(super) fn from_result(result: &Value) -> Vec<MessageImage> {
    result["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "image")
        .filter_map(|b| {
            Some(MessageImage {
                history_ref: None,
                mime_type: b["mimeType"].as_str().unwrap_or("image/png").to_owned(),
                data: b["data"].as_str().filter(|s| !s.is_empty())?.to_owned().into(),
            })
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunKind {
    Images,
    Subagents,
    Regular,
}

fn run_kind(tool: &ToolExec) -> RunKind {
    if super::subagent_card::is_subagent(tool) {
        RunKind::Subagents
    } else if !tool.is_error && !tool.images.is_empty() {
        RunKind::Images
    } else {
        RunKind::Regular
    }
}

#[cfg(test)]
fn has_images(tool: &ToolExec) -> bool {
    run_kind(tool) == RunKind::Images
}

fn groups<'a>(execs: &'a [&'a ToolExec]) -> impl Iterator<Item = &'a [&'a ToolExec]> {
    execs.chunk_by(|left, right| run_kind(left) == run_kind(right))
}

// Split only adjacent results so the transcript keeps the original action order.
pub(super) fn render_groups(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    key: &str,
    execs: &[&ToolExec],
    thought: Option<&str>,
) {
    // `swarm_spawn` is rendered directly as the rich inline Swarm Card inside the turn,
    // so skip its bare tool row to avoid duplicating the goal title right above the card.
    let visible: Vec<&ToolExec> = execs
        .iter()
        .copied()
        .filter(|e| e.name != "swarm_spawn")
        .collect();
    if visible.is_empty() {
        if let Some(text) = thought {
            thinking::render_active(ui, state, &format!("{key}:think"), text);
        }
        return;
    }
    let mut runs = groups(&visible).peekable();
    let mut first = true;
    while let Some(run) = runs.next() {
        let tail = thought.filter(|_| runs.peek().is_none());
        let id = &run[0].id;
        match run_kind(run[0]) {
            RunKind::Images => {
                let image_key = format!("images:{id}");
                ui.key(&image_key, |ui| render(ui, state, &image_key, run));
                if let Some(text) = tail {
                    thinking::render_active(ui, state, &format!("{key}:think"), text);
                }
            }
            RunKind::Subagents => {
                let sub_key = format!("subagents:{key}:{id}");
                ui.key(&sub_key, |ui| {
                    super::subagent_card::render_run(ui, state, &sub_key, run, tail);
                });
            }
            RunKind::Regular => {
                let group = if first {
                    key.to_owned()
                } else {
                    format!("{key}:{id}")
                };
                tool_group::render(ui, state, &group, run, tail);
            }
        }
        first = false;
    }
}

fn render(ui: &mut Ui<'_>, state: &mut UiState, key: &str, run: &[&ToolExec]) {
    let open = state.expanded_images.contains(key);
    let count: usize = run.iter().map(|tool| tool.images.len()).sum();
    let title = format!("已查看 {count} 张图像");
    let fade = ui.animate_curve(("images", key), f32::from(open), 1.0, motion::ease);
    ui.column().w_fill().gap(0.0).children(|ui| {
        let toggle = tool_row::render(
            ui,
            state,
            Activity {
                key,
                icon: Some(IMAGE_ICON),
                title: &title,
                arg: "",
                error_icon: false,
                running: false,
                open,
            },
        );
        ui.reveal_height(key, open, motion::ease, |ui| {
            render_list(ui, run, fade);
        });
        if toggle && !state.expanded_images.remove(key) {
            state.expanded_images.insert(key.to_owned());
        }
    });
}

fn render_list(ui: &mut Ui<'_>, run: &[&ToolExec], fade: f32) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.row()
        .w_fill()
        .opacity(fade)
        .pt(layout.small)
        .pl(7.0)
        .gap(0.0)
        .children(|ui| {
            ui.canvas(1.0, Sizing::FILL).passive().paint(move |p| {
                p.rect(Rect::new(0.0, 0.0, 1.0, p.size().1), colors.border);
            });
            ui.row()
                .flex_wrap()
                .w_fill()
                .pl(layout.gutter)
                .pb(layout.tiny)
                .gap(layout.small)
                .children(|ui| {
                    let images = run.iter().flat_map(|t| &t.images);
                    for (i, image) in images.clone().enumerate() {
                        if ui.key(i, |ui| tool_thumbnail::render(ui, image, i)) {
                            tool_thumbnail::open_gallery(ui, images.clone(), i);
                        }
                    }
                });
        });
}

pub(super) fn icon(ui: &mut Ui<'_>, size: f32, color: Color) {
    use std::f32::consts::{FRAC_PI_2 as Q, PI};
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let r = 1.75 * s;
        let line = |x: f32, y: f32, a: f32, b: f32| Stroke::Line(x * s, y * s, a * s, b * s);
        p.strokes(
            &[
                line(4.8, 4.9, 4.8, 3.6),
                Stroke::Arc(6.55 * s, 3.6 * s, r, -PI, -Q),
                line(6.55, 1.85, 12.5, 1.85),
                Stroke::Arc(12.5 * s, 3.6 * s, r, -Q, 0.0),
                line(14.25, 3.6, 14.25, 8.2),
                Stroke::Arc(12.5 * s, 8.2 * s, r, 0.0, Q),
                line(12.5, 9.95, 11.6, 9.95),
                line(3.5, 5.0, 9.7, 5.0),
                Stroke::Arc(9.7 * s, 6.75 * s, r, -Q, 0.0),
                line(11.45, 6.75, 11.45, 12.15),
                Stroke::Arc(9.7 * s, 12.15 * s, r, 0.0, Q),
                line(9.7, 13.9, 3.5, 13.9),
                Stroke::Arc(3.5 * s, 12.15 * s, r, Q, PI),
                line(1.75, 12.15, 1.75, 6.75),
                Stroke::Arc(3.5 * s, 6.75 * s, r, -PI, -Q),
                line(2.0, 11.9, 5.0, 9.0),
                line(5.0, 9.0, 9.65, 13.7),
            ],
            1.05 * s,
            color,
        );
        p.circle((8.55 * s, 7.8 * s), 0.45 * s, 0.9 * s, color);
    });
}
