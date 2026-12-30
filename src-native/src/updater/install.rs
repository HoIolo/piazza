use std::path::{Path, PathBuf};

pub(super) fn staging_dir(version: &str) -> PathBuf {
    let clean: String = version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    std::env::temp_dir().join(format!("piazza-update-{clean}"))
}

/// Prepares the downloaded archive for one-click install & restart.
pub(super) fn prepare_staged(downloaded: &Path, version: &str) -> Result<PathBuf, String> {
    if !downloaded.is_file() {
        return Err("未找到已下载的安装包文件".into());
    }
    #[cfg(windows)]
    {
        prepare_windows(downloaded, version)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = version;
        Ok(downloaded.to_path_buf())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = version;
        Ok(downloaded.to_path_buf())
    }
}

#[cfg(windows)]
fn prepare_windows(downloaded: &Path, version: &str) -> Result<PathBuf, String> {
    let ext = downloaded
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if ext != "zip" {
        return Ok(downloaded.to_path_buf());
    }
    let unpacked = staging_dir(version).join("unpacked");
    let _ = std::fs::remove_dir_all(&unpacked);
    std::fs::create_dir_all(&unpacked).map_err(|e| format!("无法创建解压目录：{e}"))?;

    // Try built-in Windows 10/11 bsdtar first (fast, reliable), then fall back to Expand-Archive.
    let mut tar_cmd = std::process::Command::new("tar");
    crate::win_console::hide_console_std(&mut tar_cmd);
    let tar_ok = tar_cmd
        .args(["-xf"])
        .arg(downloaded)
        .args(["-C"])
        .arg(&unpacked)
        .status()
        .is_ok_and(|s| s.success());

    if !tar_ok {
        let mut ps_cmd = std::process::Command::new("powershell.exe");
        crate::win_console::hide_console_std(&mut ps_cmd);
        let script = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            ps_escape(&downloaded.to_string_lossy()),
            ps_escape(&unpacked.to_string_lossy()),
        );
        let ps_ok = ps_cmd
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
            .status()
            .is_ok_and(|s| s.success());
        if !ps_ok {
            return Err("解压 Windows 更新包失败，请重试或前往 GitHub 手动下载".into());
        }
    }

    find_windows_payload_root(&unpacked)
        .ok_or_else(|| "更新包内缺少 piazza.exe，安装包可能已损坏".to_owned())
}

#[cfg(windows)]
fn find_windows_payload_root(dir: &Path) -> Option<PathBuf> {
    if dir.join("piazza.exe").is_file() {
        return Some(dir.to_path_buf());
    }
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() && path.join("piazza.exe").is_file() {
            return Some(path);
        }
    }
    None
}

/// Launches the detached updater helper. Returns `Ok(true)` if the current app should quit so the
/// helper can replace the binary and relaunch, or `Ok(false)` if an external installer was opened.
pub(super) fn launch_install_and_quit(staged: &Path) -> Result<bool, String> {
    #[cfg(windows)]
    {
        launch_windows_install(staged)
    }
    #[cfg(target_os = "macos")]
    {
        launch_macos_install(staged)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = open::that_detached(staged);
        Ok(false)
    }
}

#[cfg(windows)]
fn launch_windows_install(staged: &Path) -> Result<bool, String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;

    let current_exe = std::env::current_exe().map_err(|e| format!("无法定位当前程序：{e}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or("无法定位安装目录")?
        .to_path_buf();
    let lower = install_dir.to_string_lossy().to_ascii_lowercase();
    let is_dev_target = lower.contains("\\target\\debug") || lower.contains("\\target\\release");

    if !staged.is_dir() || !staged.join("piazza.exe").is_file() || is_dev_target {
        let _ = open::that_detached(staged);
        return Ok(false);
    }

    let pid = std::process::id();
    let script_path = std::env::temp_dir().join(format!("piazza-apply-{pid}.ps1"));
    let exe_name = current_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("piazza.exe");
    let script = build_windows_apply_script(
        pid,
        &staged.to_string_lossy(),
        &install_dir.to_string_lossy(),
        exe_name,
    );
    std::fs::write(&script_path, script.as_bytes())
        .map_err(|e| format!("无法写入更新脚本：{e}"))?;

    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ])
        .arg(&script_path)
        .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .map_err(|e| format!("无法启动更新安装程序：{e}"))?;
    Ok(true)
}

#[cfg(any(windows, test))]
fn ps_escape(raw: &str) -> String {
    raw.replace('\'', "''")
}

#[cfg(any(windows, test))]
pub(super) fn build_windows_apply_script(
    pid: u32,
    staged_dir: &str,
    install_dir: &str,
    exe_name: &str,
) -> String {
    let staged = ps_escape(staged_dir);
    let install = ps_escape(install_dir);
    let exe = ps_escape(exe_name);
    format!(
        r#"$ErrorActionPreference = 'Stop'
$pidToWait = {pid}
for ($i = 0; $i -lt 150; $i++) {{
    if (-not (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue)) {{ break }}
    Start-Sleep -Milliseconds 100
}}
$staged = '{staged}'
$install = '{install}'
$targetExe = Join-Path $install '{exe}'
$backupExe = "$targetExe.update-bak"
try {{
    if (Test-Path -LiteralPath $backupExe) {{
        Remove-Item -LiteralPath $backupExe -Force -ErrorAction SilentlyContinue
    }}
    if (Test-Path -LiteralPath $targetExe) {{
        Move-Item -LiteralPath $targetExe -Destination $backupExe -Force
    }}
    Copy-Item -LiteralPath (Join-Path $staged 'piazza.exe') -Destination $targetExe -Force
    $srcRes = Join-Path $staged 'resources'
    $dstRes = Join-Path $install 'resources'
    if (Test-Path -LiteralPath $srcRes) {{
        New-Item -ItemType Directory -Force -Path $dstRes | Out-Null
        Copy-Item -Path (Join-Path $srcRes '*') -Destination $dstRes -Recurse -Force
    }}
    Remove-Item -LiteralPath $backupExe -Force -ErrorAction SilentlyContinue
}} catch {{
    if ((Test-Path -LiteralPath $backupExe) -and -not (Test-Path -LiteralPath $targetExe)) {{
        Move-Item -LiteralPath $backupExe -Destination $targetExe -Force -ErrorAction SilentlyContinue
    }}
    exit 1
}}
Start-Process -FilePath $targetExe -WorkingDirectory $install
Remove-Item -LiteralPath (Split-Path -Parent $staged) -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue
"#
    )
}

#[cfg(target_os = "macos")]
fn launch_macos_install(dmg: &Path) -> Result<bool, String> {
    let current_exe = std::env::current_exe().map_err(|e| format!("无法定位当前程序：{e}"))?;
    let app_bundle = current_exe
        .ancestors()
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
        .map(Path::to_path_buf);

    let writable = app_bundle
        .as_ref()
        .and_then(|b| b.parent())
        .is_some_and(|parent| {
            let probe = parent.join(format!(".piazza-update-probe-{}", std::process::id()));
            if std::fs::write(&probe, b"").is_ok() {
                let _ = std::fs::remove_file(&probe);
                true
            } else {
                false
            }
        });

    let Some(bundle) = app_bundle.filter(|_| writable) else {
        let _ = open::that_detached(dmg);
        return Ok(false);
    };

    let pid = std::process::id();
    let mount_point = std::env::temp_dir().join(format!("piazza-dmg-{pid}"));
    let script_path = std::env::temp_dir().join(format!("piazza-apply-{pid}.sh"));
    let sh_escape = |p: &Path| p.to_string_lossy().replace('\'', "'\\''");
    let script = format!(
        r#"#!/bin/sh
set -e
PID={pid}
i=0
while kill -0 "$PID" 2>/dev/null && [ $i -lt 150 ]; do
  sleep 0.1
  i=$((i + 1))
done
DMG='{dmg}'
MNT='{mnt}'
DEST='{dest}'
STAGE="${{DEST}}.update-new"
BAK="${{DEST}}.update-bak"
mkdir -p "$MNT"
hdiutil attach "$DMG" -nobrowse -readonly -mountpoint "$MNT" >/dev/null
SRC_APP="$(find "$MNT" -maxdepth 2 -name '*.app' -print -quit)"
if [ -z "$SRC_APP" ]; then
  hdiutil detach "$MNT" -force >/dev/null 2>&1 || true
  exit 1
fi
rm -rf "$STAGE" "$BAK"
ditto "$SRC_APP" "$STAGE"
xattr -dr com.apple.quarantine "$STAGE" >/dev/null 2>&1 || true
mv "$DEST" "$BAK"
if mv "$STAGE" "$DEST"; then
  rm -rf "$BAK"
else
  mv "$BAK" "$DEST" || true
  hdiutil detach "$MNT" -force >/dev/null 2>&1 || true
  exit 1
fi
hdiutil detach "$MNT" -force >/dev/null 2>&1 || true
rmdir "$MNT" >/dev/null 2>&1 || true
open -a "$DEST"
rm -f "$0"
"#,
        dmg = sh_escape(dmg),
        mnt = sh_escape(&mount_point),
        dest = sh_escape(&bundle),
    );
    std::fs::write(&script_path, script.as_bytes())
        .map_err(|e| format!("无法写入更新脚本：{e}"))?;

    std::process::Command::new("/bin/sh")
        .arg(&script_path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("无法启动更新脚本：{e}"))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_apply_script_quotes_paths_and_targets_pid() {
        let script = build_windows_apply_script(
            4242,
            r"C:\Users\o'neil\Temp\staged",
            r"D:\software\Piazza",
            "piazza.exe",
        );
        assert!(script.contains("$pidToWait = 4242"));
        assert!(script.contains(r"C:\Users\o''neil\Temp\staged"));
        assert!(script.contains(r"D:\software\Piazza"));
        assert!(script.contains("Start-Process -FilePath $targetExe"));
    }
}
