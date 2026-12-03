use std::{path::Path, sync::mpsc};

use cpui::{IconName, Sizing, Ui};
use wry::{
    WebContext, WebView,
    dpi::{LogicalPosition, LogicalSize},
};

use super::{
    browser_address::Address,
    browser_host::{self, Navigation, err},
};
use crate::{data_dir, form_controls, skin};

#[derive(Default)]
pub struct Browser {
    view: Option<WebView>,
    context: Option<WebContext>,
    address: Address,
    navigation: Option<mpsc::Receiver<Navigation>>,
    addr: String,
    pending: Option<String>,
    error: Option<String>,
    rect: Option<wry::Rect>,
    visible: bool,
}

impl Browser {
    pub fn navigate(&mut self, address: String) {
        self.addr = address.clone();
        self.pending = Some(address);
    }

    pub fn hide(&mut self) {
        if self.visible {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            self.visible = false;
        }
    }

    pub fn view(&mut self, ui: &mut Ui<'_>, cwd: &str, covered: bool) {
        self.poll();
        ui.row().w_fill().gap(skin::layout().small).children(|ui| {
            for (title, icon, script) in [
                ("后退", IconName::ArrowLeft, "history.back()"),
                ("前进", IconName::ArrowRight, "history.forward()"),
                ("刷新", IconName::Refresh, "location.reload()"),
            ] {
                if ui
                    .button(title)
                    .icon(icon)
                    .icon_only()
                    .small()
                    .ghost()
                    .disabled(self.view.is_none())
                    .clicked()
                {
                    if let Some(view) = &self.view {
                        let _ = view.evaluate_script(script);
                    }
                }
            }
            if form_controls::text_input(ui, &mut self.addr)
                .placeholder("输入网址或 HTML 路径")
                .compact()
                .show()
                .submitted()
            {
                self.pending = Some(self.addr.clone());
            }
        });
        let danger = ui.theme().danger;
        if let Some(error) = &self.error {
            ui.text(error).text_color(danger).w_fill();
        }
        let bounds = ui.canvas(Sizing::FILL, Sizing::FILL).paint(|_| {}).rect();
        if covered || bounds.w < 2.0 || bounds.h < 2.0 {
            self.hide();
            return;
        }
        let rect = wry::Rect {
            position: LogicalPosition::new(bounds.x as f64, bounds.y as f64).into(),
            size: LogicalSize::new(bounds.w as f64, bounds.h as f64).into(),
        };
        if let Err(error) = self.sync(ui, cwd, rect) {
            self.error = Some(error);
        }
    }

    fn sync(&mut self, ui: &Ui<'_>, cwd: &str, rect: wry::Rect) -> Result<(), String> {
        if let Some(raw) = self.pending.take() {
            let target = self.address.resolve(cwd, &raw)?;
            if let Some(view) = &self.view {
                view.load_url(&target).map_err(err)?;
            } else {
                let parent = browser_host::active_parent()?;
                let profile = data_dir::data_root()?.join("browser");
                self.attach(&parent, &profile, ui.waker(), &target, rect)?;
            }
            self.error = None;
        }
        if let Some(view) = &self.view {
            if self.rect != Some(rect) {
                view.set_bounds(rect).map_err(err)?;
                self.rect = Some(rect);
            }
            if !self.visible {
                view.set_visible(true).map_err(err)?;
                self.visible = true;
            }
        }
        Ok(())
    }

    fn attach(
        &mut self,
        parent: &browser_host::Parent,
        dir: &Path,
        wake: cpui::Waker,
        url: &str,
        bounds: wry::Rect,
    ) -> Result<(), String> {
        let (view, receiver) =
            browser_host::attach_webview(&mut self.context, parent, dir, wake, url, bounds)?;
        self.navigation = Some(receiver);
        self.view = Some(view);
        Ok(())
    }

    fn poll(&mut self) {
        while let Some(event) = self.navigation.as_ref().and_then(|rx| rx.try_recv().ok()) {
            match event {
                Navigation::Current(url) if self.address.preview_url() != Some(&url) => {
                    self.addr = url
                }
                Navigation::Current(_) => {}
                Navigation::Popup(url) => self.pending = Some(url),
            }
        }
    }
}

#[cfg(all(test, windows))]
#[path = "browser_smoke.rs"]
mod smoke;
