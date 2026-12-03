use cpui::{IconName, Ui};
use serde_json::{Value, json};

use super::{accounts_rpc::Provider, list_primitives};
use crate::{skin, skin_tokens::px};

pub(super) fn provider_row(
    ui: &mut Ui<'_>,
    provider: &Provider,
    access: &str,
    busy: bool,
) -> Option<Value> {
    let colors = skin::palette(ui.theme().is_dark());
    let option = provider.methods.iter().find(|m| m.kind == access);
    let stored = provider.stored.as_deref() == Some(access);
    let desc = if stored {
        "已保存授权，可随时重新授权或移除"
    } else {
        option.map_or("", |m| m.label.as_str())
    };
    let badge = if access == "oauth" {
        "已连接"
    } else {
        "已配置"
    };
    let btn = if stored {
        "重新授权"
    } else if access == "oauth" {
        "连接账号"
    } else {
        "配置 Key"
    };
    let icon = if access == "oauth" {
        IconName::User
    } else {
        IconName::Key
    };
    let mut cmd = None;
    ui.key(&provider.id, |ui| {
        list_primitives::list_row(
            ui,
            |ui| {
                ui.row()
                    .gap(skin::layout().small)
                    .items_center()
                    .children(|ui| {
                        ui.text(&provider.name)
                            .text_size(px("fs-body"))
                            .font_medium()
                            .text_color(colors.primary);
                        if stored {
                            list_primitives::connected_badge(ui, badge);
                        }
                    });
                ui.text(desc)
                    .text_size(px("fs-desc"))
                    .text_color(colors.secondary)
                    .w_fill();
            },
            |ui| {
                if stored
                    && ui
                        .button("移除授权")
                        .ghost()
                        .small()
                        .disabled(busy)
                        .clicked()
                {
                    cmd = Some(json!({ "type": "account_logout", "provider": provider.id }));
                }
                if list_primitives::pill_button(ui, Some(icon), btn, busy) {
                    cmd = Some(json!({
                        "type": "account_login",
                        "provider": provider.id,
                        "method": access,
                    }));
                }
            },
        );
    });
    cmd
}
