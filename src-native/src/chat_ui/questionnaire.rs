use cpui::Ui;

use super::{
    questionnaire_custom::render_custom_row,
    questionnaire_keys::{
        build_answer, handle_keys, is_answered, render_multi_footer, toggle_draft,
    },
    questionnaire_parse::Question,
    questionnaire_rows::{render_head, render_option},
    state::{QuestionDraft, UiState},
};
use crate::{protocol::Answer, skin};

/// Exact React `QuestionnairePanel.tsx`: Codex `request_input` card above Composer.
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    request_id: &str,
    questions: &[Question],
) -> Option<Answer> {
    if state.questionnaire.request_id != request_id
        || state.questionnaire.drafts.len() != questions.len()
    {
        state.questionnaire.request_id = request_id.to_owned();
        state.questionnaire.index = 0;
        state.questionnaire.cursor = None;
        state.questionnaire.drafts = (0..questions.len())
            .map(|_| QuestionDraft::default())
            .collect();
    }
    let total = questions.len();
    let idx = state.questionnaire.index.min(total.saturating_sub(1));
    let q = &questions[idx];
    let last = idx + 1 == total;
    let multi = q.multi_select;
    let submit_label = if last { "提交" } else { "继续" };
    if let Some(ans) = handle_keys(ui, state, questions, idx) {
        return Some(ans);
    }
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut picked: Option<String> = None;
    let (mut go_to, mut dismiss, mut advance_now) = (None, false, false);
    let custom_idx = q.options.len();
    ui.column().w_fill().pb(layout.medium).children(|ui| {
        ui.column()
            .w_fill()
            .py(layout.tiny)
            .gap(layout.medium)
            .rounded(layout.card)
            .border(1, colors.border)
            .bg(colors.surface)
            .children(|ui| {
                render_head(ui, &q.question, idx, total, &mut go_to, &mut dismiss);
                ui.column()
                    .w_fill()
                    .px(layout.small)
                    .gap(layout.tiny)
                    .children(|ui| {
                        for (oi, opt) in q.options.iter().enumerate() {
                            let checked = state.questionnaire.drafts[idx]
                                .selected
                                .iter()
                                .any(|s| s == &opt.label);
                            let active = state.questionnaire.cursor == Some(oi);
                            if render_option(ui, state, request_id, oi, opt, multi, checked, active)
                            {
                                picked = Some(opt.label.clone());
                            }
                        }
                        let custom_active = state.questionnaire.cursor == Some(custom_idx);
                        if render_custom_row(
                            ui,
                            &mut state.questionnaire.drafts[idx],
                            custom_active,
                            submit_label,
                            &mut advance_now,
                            &mut dismiss,
                        ) {
                            state.questionnaire.cursor = Some(custom_idx);
                        }
                    });
                if multi {
                    let answered = is_answered(&state.questionnaire.drafts[idx]);
                    advance_now |= render_multi_footer(ui, submit_label, answered);
                }
            });
    });
    if dismiss {
        return Some(Answer::Cancel);
    }
    if let Some(next) = go_to {
        state.questionnaire.index = next.min(total.saturating_sub(1));
        state.questionnaire.cursor = None;
        return None;
    }
    if let Some(label) = picked {
        toggle_draft(&mut state.questionnaire.drafts[idx], label, multi);
        if !multi {
            advance_now = true;
        }
    }
    if advance_now {
        if last {
            return Some(build_answer(&state.questionnaire.drafts));
        }
        state.questionnaire.index = (idx + 1).min(total.saturating_sub(1));
        state.questionnaire.cursor = None;
    }
    None
}
