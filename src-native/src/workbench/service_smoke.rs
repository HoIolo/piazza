use std::{
    env,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::json;

use super::{Action, Service};
use crate::{
    config,
    orchestration::{self, model::TaskStatus},
};

#[test]
#[ignore = "requires the isolated localhost Pi RPC smoke fixture"]
fn finds_and_approves_a_persisted_plan() {
    let cwd = env::var("PIAZZA_NATIVE_SMOKE_CWD").expect("isolated fixture workspace");
    let config = config::read_json(&config::models_path().unwrap()).unwrap();
    assert!(
        config["providers"]["native-fixture"]["baseUrl"]
            .as_str()
            .unwrap()
            .starts_with("http://127.0.0.1:")
    );
    let waker = cpui::Waker::new(|| {});
    let service = Service::start(waker.clone()).unwrap();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let draft = serde_json::from_value(json!({
        "requestId": format!("local-cpui-workbench-smoke-{stamp}"),
        "origin": { "kind": "workspace", "path": cwd },
        "workspace": cwd,
        "goal": "CPUI workbench integration",
        "model": { "provider": "native-fixture", "id": "native-smoke" },
        "tasks": [{ "title": "Fixture task", "instruction": "Respond with test fixture text.", "access": "readOnly" }]
    })).unwrap();
    let runtime = service.runtime.as_ref().unwrap();
    let run = runtime
        .block_on(orchestration::orchestration_create(
            service.host.clone(),
            draft,
        ))
        .unwrap();
    let request = |action| {
        service
            .request(action, cwd.clone(), String::new(), waker.clone())
            .recv_timeout(Duration::from_secs(8))
            .unwrap()
            .unwrap()
    };
    let initial = request(Action::Refresh);
    assert!(
        initial
            .runs
            .iter()
            .any(|row| row.id == run.id && row.tasks[0].status == TaskStatus::Draft)
    );
    let approved = request(Action::Approve(run.id));
    assert!(
        approved
            .runs
            .iter()
            .any(|row| row.id == run.id && row.tasks[0].status != TaskStatus::Draft)
    );
}
