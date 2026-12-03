use tauri::{path::BaseDirectory, AppHandle, Manager};
pub(crate) use crate::pi_runtime_command::Runtime;
#[cfg(test)]
pub(crate) use crate::pi_runtime_command::spawn_cwd;

impl Runtime {
    pub(crate) fn from_app(app: &AppHandle) -> Result<Self, String> {
        let directory = app
            .path()
            .resolve("resources/pi-runtime", BaseDirectory::Resource)
            .map_err(|error| format!("无法定位内置 Pi 运行时：{error}"))?;
        Self::from_directory(directory)
    }
}
