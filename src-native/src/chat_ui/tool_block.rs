use cpui::Ui;

use super::{
    state::UiState,
    tool_details::render_details,
    tool_format::{integration_source, tool_verb},
    tool_row::{self, Activity},
    types::ToolExec,
};

pub fn render(ui: &mut Ui<'_>, state: &mut UiState, exec: &ToolExec) {
    let expanded = state.expanded_tools.contains(&exec.id);
    let key = format!("tool:{}", exec.id);
    let (title, arg) = if let Some(source) = integration_source(&exec.name) {
        let verb = if exec.running {
            "正在使用"
        } else {
            "已使用"
        };
        (format!("{verb} {source} 集成"), "")
    } else {
        (tool_verb(&exec.name, exec.running), exec.summary.as_str())
    };
    let mut toggle = false;
    ui.column().w_fill().children(|ui| {
        toggle = tool_row::render(
            ui,
            state,
            Activity {
                key: &key,
                icon: Some(&exec.name),
                title: &title,
                arg,
                failed: 0,
                error_icon: exec.is_error,
                running: exec.running,
                open: expanded,
            },
        );
        ui.reveal_height(
            ("tool-detail", &exec.id),
            expanded,
            super::motion::ease,
            |ui| {
                render_details(ui, state, exec);
            },
        );
    });
    if toggle && !state.expanded_tools.remove(&exec.id) {
        state.expanded_tools.insert(exec.id.clone());
    }
}
