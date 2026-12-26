use crate::{background::Job, pi_runtime_command::Runtime, worker_process};
use serde::Deserialize;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// A sanitized report. The worker returns neither credentials nor response bodies.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Route {
    source: String,
    address: Option<String>,
    status: Option<u16>,
    ms: Option<u64>,
    failure: Option<String>,
}

impl Route {
    pub(super) fn label(&self) -> String {
        let address = self.address.as_deref().unwrap_or_default();
        match self.source.as_str() {
            "system" => format!("系统代理 · {address}"),
            "environment" => format!("环境变量 · {address}"),
            "custom" => format!("自定义代理 · {address}"),
            "direct" => "当前直连 · 未匹配到 HTTPS 代理".into(),
            _ => "代理地址无效，请检查配置".into(),
        }
    }

    pub(super) fn outcome(&self) -> (bool, String) {
        match self.status {
            // The unauthenticated /models probe should receive a 401.
            Some(200 | 401) => (
                true,
                format!("已连接到 OpenAI · {} ms", self.ms.unwrap_or_default()),
            ),
            Some(407) => (false, "代理要求身份验证，请检查代理账号和密码。".into()),
            Some(status) => (
                false,
                format!("服务已响应，HTTP {status}。请检查服务可用性或代理规则。"),
            ),
            None => (
                false,
                match self.failure.as_deref() {
                    Some("timeout") => "连接超时，请检查网络和代理规则。",
                    Some("refused") => "连接被拒绝，请确认代理已启动且端口正确。",
                    _ if self.source == "invalid" => "代理地址无效，请检查配置。",
                    _ => "无法连接到 OpenAI，请检查网络和代理设置。",
                }
                .into(),
            ),
        }
    }
}

pub(super) fn launch(waker: cpui::Waker, address: String, test: bool) -> Job<Route> {
    Job::run(waker, move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "无法启动连接检查")?
            .block_on(check(&address, test))
    })
}

async fn check(address: &str, test: bool) -> Result<Route, String> {
    let directory = worker_process::runtime_path()?;
    let runtime = Runtime::from_directory(directory)?;
    let mut command = runtime.command("proxy-check.mjs", "")?;
    // No proxy credentials in arguments. The check never starts an agent.
    command
        .env_remove("OPENAI_API_KEY")
        .env_remove("OPENAI_ADMIN_KEY");
    let payload = serde_json::json!({"address":address,"test":test}).to_string();
    let mut child = command.spawn().map_err(|_| "无法启动代理检测")?;
    let mut input = child.stdin.take().ok_or("无法打开检测通道")?;
    let output = tokio::time::timeout(Duration::from_secs(12), async move {
        input.write_all(payload.as_bytes()).await?;
        drop(input);
        child.wait_with_output().await
    })
    .await
    .map_err(|_| "代理检测超时")?
    .map_err(|_| "无法读取检测结果")?;
    if !output.status.success() {
        return Err("无法读取代理配置，请检查代理地址。".into());
    }
    serde_json::from_slice(&output.stdout).map_err(|_| "无法读取代理检测结果".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_auth_challenge_from_proxy_failure() {
        for (status, reached) in [(200, true), (401, true), (407, false), (503, false)] {
            let report: Route = serde_json::from_value(serde_json::json!({
                "source":"system", "address":"http://localhost:7890", "status":status,"ms":35
            }))
            .unwrap();
            assert_eq!(report.outcome().0, reached);
            assert!(report.label().contains("localhost:7890"));
        }
    }

    #[tokio::test]
    #[ignore = "requires the staged Pi runtime and a configured Windows system proxy"]
    async fn system_probe_is_local_until_requested_and_redacts_proxy_credentials() {
        let user = check("http://test-user:test-pass@127.0.0.1:7890", false)
            .await
            .unwrap();
        assert_eq!(user.label(), "自定义代理 · http://127.0.0.1:7890");
        assert!(user.status.is_none());
        let system = check("", false).await.unwrap();
        assert_eq!(system.source, "system");
        assert!(system.status.is_none());
        let response = check("", true).await.unwrap();
        assert_eq!(system.label(), response.label());
        assert!(response.outcome().0, "{}", response.outcome().1);
    }
}
