//! Desktop launchers do not reliably export the OS proxy to Node. Pass it
//! only to model workers and refresh it before the next network operation.
#[cfg(windows)]
use std::os::windows::ffi::OsStringExt;
use tokio::process::Command;
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::GlobalFree,
    Networking::WinHttp::{
        WINHTTP_CURRENT_USER_IE_PROXY_CONFIG, WinHttpGetIEProxyConfigForCurrentUser,
    },
};

const KEY: &str = "PIAZZA_SYSTEM_PROXY";

pub(super) fn attach(command: &mut Command) {
    command.env_remove(KEY).env_remove("PIAZZA_WINDOWS_PROXY");
    if let Some(config) = read_proxy() {
        command.env(KEY, config.to_string());
    }
}

// This frame and the triggering command share one write to the private worker
// pipe. The worker consumes it synchronously before forwarding the command.
pub(crate) fn before_command(command: &serde_json::Value) -> Option<serde_json::Value> {
    match command["type"].as_str()? {
        "prompt"
        | "steer"
        | "follow_up"
        | "compact"
        | "swarm_action"
        | "consolidate_memories"
        | "refresh_models"
        | "refresh_catalog"
        | "discover_models"
        | "account_login"
        | "account_logout" => {
            Some(serde_json::json!({"type":"piazza_refresh_proxy","system":read_proxy()}))
        }
        _ => None,
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn read_proxy() -> Option<serde_json::Value> {
    None
}

#[cfg(target_os = "macos")]
fn read_proxy() -> Option<serde_json::Value> {
    let output = std::process::Command::new("/usr/sbin/scutil")
        .arg("--proxy")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_macos_proxy(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(any(target_os = "macos", test))]
fn parse_macos_proxy(text: &str) -> Option<serde_json::Value> {
    let mut fields = std::collections::HashMap::new();
    let mut bypass = Vec::new();
    let mut exceptions = false;
    for line in text.lines().map(str::trim) {
        if line == "}" {
            exceptions = false;
        } else if let Some((key, value)) = line.split_once(" : ") {
            if key == "ExceptionsList" {
                exceptions = true;
            } else if exceptions {
                bypass.push(value);
            } else {
                fields.insert(key, value);
            }
        }
    }
    if fields.get("ExcludeSimpleHostnames") == Some(&"1") {
        bypass.push("<local>");
    }
    let mut proxies = Vec::new();
    for kind in ["HTTP", "HTTPS"] {
        let get = |suffix: &str| fields.get(format!("{kind}{suffix}").as_str()).copied();
        if get("Enable") == Some("1")
            && let (Some(host), Some(port)) = (get("Proxy"), get("Port"))
        {
            let host = if host.contains(':') && !host.starts_with('[') {
                format!("[{host}]")
            } else {
                host.to_owned()
            };
            proxies.push(format!("{}={host}:{port}", kind.to_lowercase()));
        }
    }
    (!proxies.is_empty()).then(|| {
        serde_json::json!({
            "proxy":proxies.join(";"), "bypass":bypass.join(";")
        })
    })
}

#[cfg(windows)]
fn read_proxy() -> Option<serde_json::Value> {
    let mut config = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG::default();
    // SAFETY: WinHTTP fills this structure synchronously. Each non-null output
    // is a distinct GlobalAlloc string owned by the caller after success.
    if unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut config) } == 0 {
        return None;
    }
    let (proxy, bypass) = unsafe {
        let proxy = take_string(config.lpszProxy);
        let bypass = take_string(config.lpszProxyBypass);
        if !config.lpszAutoConfigUrl.is_null() {
            GlobalFree(config.lpszAutoConfigUrl.cast());
        }
        (proxy, bypass)
    };
    (!proxy.trim().is_empty()).then(|| serde_json::json!({"proxy":proxy, "bypass":bypass}))
}

/// The caller must pass an owned nullable, NUL-terminated WinHTTP string.
#[cfg(windows)]
unsafe fn take_string(ptr: *mut u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let value = std::ffi::OsString::from_wide(std::slice::from_raw_parts(ptr, len));
        GlobalFree(ptr.cast());
        value.to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn macos_respects_disabled_protocol_and_local_exceptions() {
        let input = "HTTPEnable : 0\nHTTPProxy : ignored\nHTTPPort : 80\nHTTPSProxy : ::1\nHTTPSPort : 7890\nHTTPSEnable : 1\nExceptionsList : <array> {\n0 : *.local\n1 : 10.0.0.0/8\n}\nExcludeSimpleHostnames : 1";
        let config = super::parse_macos_proxy(input).unwrap();
        assert_eq!(config["proxy"], "https=[::1]:7890");
        assert_eq!(config["bypass"], "*.local;10.0.0.0/8;<local>");
        assert!(super::parse_macos_proxy("HTTPEnable : 0").is_none());
    }

    #[test]
    fn refreshes_network_commands_but_not_history_or_control_frames() {
        for kind in [
            "prompt",
            "discover_models",
            "refresh_catalog",
            "account_login",
            "compact",
        ] {
            let frame =
                super::before_command(&serde_json::json!({"type":kind,"apiKey":"never copy"}))
                    .unwrap();
            assert_eq!(frame["type"], "piazza_refresh_proxy");
            assert!(frame.get("apiKey").is_none());
            assert!(frame.get("system").is_some());
        }
        for kind in ["abort", "get_native_history", "get_state", "account_answer"] {
            assert!(super::before_command(&serde_json::json!({"type":kind})).is_none());
        }
    }

    #[test]
    fn system_proxy_is_scoped_to_the_worker() {
        let mut command = tokio::process::Command::new("node");
        super::attach(&mut command);
        let value = command
            .as_std()
            .get_envs()
            .find(|(k, _)| *k == super::KEY)
            .unwrap()
            .1;
        if let Some(value) = value {
            let value: serde_json::Value = serde_json::from_str(value.to_str().unwrap()).unwrap();
            assert!(value["proxy"].as_str().is_some_and(|s| !s.is_empty()));
            assert!(value["bypass"].is_string());
        }
    }

    /// Run only on a workstation with a working Windows HTTP proxy. This only
    /// checks that the host replies. It never reads account files or sends a key.
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "requires the staged worker, Windows system proxy and OpenAI network access"]
    async fn worker_reaches_openai_without_inherited_environment_or_credentials() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let tmp = tempfile::tempdir().unwrap();
        let runtime = super::super::Runtime {
            directory: crate::worker_process::runtime_path().unwrap(),
            agent_dir: tmp.path().join("agent"),
        };
        std::fs::create_dir(&runtime.agent_dir).unwrap();
        assert!(super::read_proxy().is_some());
        let mut cmd = runtime
            .command("worker.mjs", tmp.path().to_str().unwrap())
            .unwrap();
        for key in [
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "NO_PROXY",
            "OPENAI_API_KEY",
            "NODE_USE_ENV_PROXY",
        ] {
            cmd.env_remove(key);
        }
        let mut worker = cmd.arg("--accounts").spawn().unwrap();
        let mut input = worker.stdin.take().unwrap();
        let query = serde_json::json!({
            "type":"discover_models","id":"check","api":"openai-responses",
            "baseUrl":"https://api.openai.com/v1","apiKey":""
        });
        input
            .write_all(format!("{query}\n").as_bytes())
            .await
            .unwrap();
        let mut lines = BufReader::new(worker.stdout.take().unwrap()).lines();
        let line = tokio::time::timeout(std::time::Duration::from_secs(20), lines.next_line())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        drop(input);
        let response: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], "check");
        assert_eq!(
            response["error"],
            "无权访问模型列表，请检查 API Key 和账号权限。"
        );
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), worker.wait()).await;
    }
}
