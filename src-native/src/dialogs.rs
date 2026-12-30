use cpui::Ui;

use crate::app::Piazza;

pub const MODELS: &str = "model-config";

pub fn ui(app: &mut Piazza, ui: &mut Ui<'_>) {
    let mut saved = false;
    ui.dialog(MODELS)
        .title("配置 OpenAI 兼容模型")
        .children(|ui| {
            saved = app.model_form.ui(ui);
        });
    if saved {
        ui.close_dialog(MODELS);
        app.settings.refresh_models();
        if app.chat.connected {
            app.chat.refresh_models();
        } else {
            app.reconnect(&ui.waker());
        }
    }
}

pub fn covered(ui: &Ui<'_>) -> bool {
    crate::image_lightbox::is_active()
        || crate::updater::is_modal_active()
        || [
            MODELS,
            "sessions-search",
            "preferences",
            "task-patch",
            "close-side-chat",
            "file-pane-modal",
            "rename-session",
            "settings-provider",
            "settings-model",
            "settings-remove",
            "settings-account",
            "settings-logout",
            "settings-memory",
            "settings-skill",
            "settings-mcp",
        ]
        .iter()
        .any(|key| ui.is_dialog_open(*key))
}
