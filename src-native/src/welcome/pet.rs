mod motion;
#[cfg(test)]
mod tests;

use cpui::{CursorIcon, Place, Rect, Response, Ui};
use motion::Player;

use super::{
    mascot::timing,
    sprites::{Clip, Frames},
};
use crate::{chat::Chat, skin_tokens::px};

const LABEL: &str = "摸摸栗栗";

// Read the top edge before the attachment tray so toolbar popovers paint above the pet.
pub(crate) fn anchor(ui: &mut Ui<'_>) -> Rect {
    ui.key("pet-anchor", |ui| {
        let (_, rim) = ui.row().w_fill().h(0.0).children_with_response(|_| ());
        rim.rect()
    })
}

pub(crate) fn show(ui: &mut Ui<'_>, chat: &Chat, rim: Rect, draft: &Response, visible: bool) {
    let h = px("pet-height");
    let inset = px("pet-inset");
    let clear = visible
        && chat.preview.view.is_none()
        && chat.requests.is_empty()
        && chat.ui.follow_up_queue.is_empty()
        && chat.ui.pending_edit_prompt.is_none()
        && rim.w >= (inset + h * 2.0) * 2.0 + 48.0
        && rim.y > h;
    let opacity = ui.animate_from("pet-visible", 0.0, f32::from(clear), 1.0);
    if opacity <= 0.0 || rim.w <= 0.0 {
        return;
    }
    let now = ui.elapsed();
    let moving = clear && ui.theme().motion > 0.0;
    let busy = chat.busy() || chat.ui.compacting;
    let mut player = Player::new(now, busy, chat.draft.len());
    let key = ("pet-playback", chat.session_path());
    let (clip, index, delay) = if moving {
        player = ui.local(key, || player);
        let success = !chat.ui.paused && chat.error.is_none();
        player.update(now, busy, chat.draft.len(), success);
        player.sample(now)
    } else {
        (Clip::Perch, 0, timing().1)
    };
    let pixels = (h * ui.scale()).round().clamp(1.0, 96.0) as usize;
    let image = ui.local_mut("pet-frames", Frames::default, |f| {
        f.get(clip, index, pixels)
    });
    let Some(image) = image else { return };
    let x = rim.x + rim.w - inset - h * 2.0;
    let y = rim.y - h + px("pet-overhang") + (1.0 - opacity) * px("pet-overhang");
    let place = Place::Exact(x, y);
    if !moving {
        ui.passive_overlay(place).opacity(opacity).children(|ui| {
            ui.image(&image)
                .size(h * 2.0, h)
                .alt("小熊猫栗栗")
                .passive();
        });
        return;
    }
    let (_, hit) = ui.overlay(place).opacity(opacity).children(|ui| {
        ui.row()
            .size(h * 2.0, h)
            .rounded(px("r-pill"))
            .as_button(LABEL, None)
            .children_with_response(|ui| {
                ui.image(&image).size(h * 2.0, h).passive();
            })
    });
    if hit.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if hit.clicked() {
        ui.focus(draft);
    }
    let started = player.interact(now, hit.hovered(), hit.clicked());
    ui.local_mut(key, || player, |p| *p = player);
    ui.request_repaint_after(if started { timing().0 } else { delay });
}
