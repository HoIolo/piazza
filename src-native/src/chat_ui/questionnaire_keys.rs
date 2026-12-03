use cpui::{CursorIcon, Key, Ui};

use super::{
    questionnaire_parse::{Question, QuestionAnswer, encode_answers},
    state::{QuestionDraft, UiState},
};
use crate::{protocol::Answer, skin};

pub fn render_multi_footer(ui: &mut Ui<'_>, submit_label: &str, answered: bool) -> bool {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut clicked = false;
    ui.row()
        .w_fill()
        .justify_end()
        .px(layout.medium)
        .pb(layout.small)
        .children(|ui| {
            let bg = if answered {
                colors.send_btn
            } else {
                colors.send_btn_disabled
            };
            let (_, btn) = ui
                .row()
                .h(30.0)
                .px(layout.medium)
                .gap(layout.small)
                .items_center()
                .rounded(999.0)
                .bg(bg)
                .children_with_response(|ui| {
                    ui.text(submit_label)
                        .text_size(13.0)
                        .font_medium()
                        .text_color(colors.text_on_dark);
                    ui.row()
                        .px(4.0)
                        .py(1.0)
                        .rounded(4.0)
                        .bg(colors.text_on_dark.alpha(0.18))
                        .children(|ui| {
                            ui.text("⏎")
                                .mono()
                                .text_size(10.0)
                                .text_color(colors.text_on_dark);
                        });
                });
            if answered && btn.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            clicked = answered && btn.clicked();
        });
    clicked
}

pub fn handle_keys(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    questions: &[Question],
    idx: usize,
) -> Option<Answer> {
    if ui.take_key(Key::Escape) {
        return Some(Answer::Cancel);
    }
    if ui.local("qcustom-focused", || false) {
        return None;
    }
    let total = questions.len();
    if total > 1 {
        if ui.take_key(Key::Left) && idx > 0 {
            (state.questionnaire.index, state.questionnaire.cursor) = (idx - 1, None);
            return None;
        }
        if ui.take_key(Key::Right) && idx + 1 < total {
            (state.questionnaire.index, state.questionnaire.cursor) = (idx + 1, None);
            return None;
        }
    }
    let opts_len = questions[idx].options.len();
    if opts_len == 0 {
        return None;
    }
    let rows = opts_len + 1;
    if ui.take_key(Key::Down) {
        state.questionnaire.cursor = Some(state.questionnaire.cursor.map_or(0, |c| (c + 1) % rows));
    } else if ui.take_key(Key::Up) {
        state.questionnaire.cursor = Some(
            state
                .questionnaire
                .cursor
                .map_or(rows - 1, |c| if c == 0 { rows - 1 } else { c - 1 }),
        );
    } else if ui.take_key(Key::Enter)
        && let Some(c) = state.questionnaire.cursor
        && let Some(opt) = questions[idx].options.get(c)
    {
        return pick_option(state, questions, idx, opt.label.clone());
    }
    None
}

fn pick_option(
    state: &mut UiState,
    questions: &[Question],
    idx: usize,
    label: String,
) -> Option<Answer> {
    let multi = questions[idx].multi_select;
    toggle_draft(&mut state.questionnaire.drafts[idx], label, multi);
    if !multi {
        if idx + 1 == questions.len() {
            return Some(build_answer(&state.questionnaire.drafts));
        }
        (state.questionnaire.index, state.questionnaire.cursor) = (idx + 1, None);
    }
    None
}

pub fn is_answered(draft: &QuestionDraft) -> bool {
    !draft.custom.trim().is_empty() || !draft.selected.is_empty()
}

pub fn toggle_draft(draft: &mut QuestionDraft, label: String, multi: bool) {
    draft.custom.clear();
    if !multi {
        draft.selected = vec![label];
    } else if let Some(pos) = draft.selected.iter().position(|s| s == &label) {
        draft.selected.remove(pos);
    } else {
        draft.selected.push(label);
    }
}

pub fn build_answer(drafts: &[QuestionDraft]) -> Answer {
    let answers = drafts
        .iter()
        .enumerate()
        .map(|(index, d)| {
            let custom = d.custom.trim();
            if custom.is_empty() {
                QuestionAnswer {
                    index,
                    selected: d.selected.clone(),
                    custom: None,
                }
            } else {
                QuestionAnswer {
                    index,
                    selected: Vec::new(),
                    custom: Some(custom.to_owned()),
                }
            }
        })
        .collect::<Vec<_>>();
    Answer::Value(encode_answers(&answers))
}
