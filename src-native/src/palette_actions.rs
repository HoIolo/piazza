use cpui::{Appearance, CursorIcon, IconName, Ui};

use crate::{app::Piazza, skin};

pub enum PaletteAction {
    NewChat,
    OpenProject,
    ToggleTheme,
    ToggleTerminal,
    ToggleRightPanel,
    ToggleWorkbench,
    OpenSettings,
    Jump(String, String, String),
}

pub fn palette_row(
    ui: &mut Ui<'_>,
    icon: IconName,
    label: &str,
    hint: &str,
    disabled: bool,
) -> bool {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let (_, row) = ui
        .row()
        .w_fill()
        .h(32.0)
        .px(layout.small)
        .gap(layout.small)
        .rounded(layout.item_radius)
        .hover(|s| s.bg(colors.hover))
        .disabled(disabled)
        .children_with_response(|ui| {
            ui.icon(icon).size(14).text_color(colors.secondary);
            ui.text(label).truncate().w_fill();
            if !hint.is_empty() {
                ui.text(hint).text_size(11.5).text_color(colors.tertiary);
            }
        });
    if !disabled && row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    !disabled && row.clicked()
}

pub fn apply(app: &mut Piazza, ui: &mut Ui<'_>, action: PaletteAction, dark: bool) {
    match action {
        PaletteAction::NewChat => {
            app.workbench.open = false;
            app.fresh_session(ui);
        }
        PaletteAction::OpenProject => app.choose_project(ui),
        PaletteAction::ToggleTheme => {
            ui.set_appearance(if dark {
                Appearance::Light
            } else {
                Appearance::Dark
            });
        }
        PaletteAction::ToggleTerminal => app.terminal_open = !app.terminal_open,
        PaletteAction::ToggleRightPanel => app.panel.open = !app.panel.open,
        PaletteAction::ToggleWorkbench => app.workbench.open = !app.workbench.open,
        PaletteAction::OpenSettings => app.settings.open_default(),
        PaletteAction::Jump(cwd, session, title) => {
            app.agent_mode = false;
            app.workbench.open = false;
            app.switch_to(cwd, Some(session), title, &ui.waker());
        }
    }
}
