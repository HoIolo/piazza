use super::*;

fn group(cwd: &str, sessions: &[(&str, u64)]) -> ProjectGroup {
    ProjectGroup {
        cwd: cwd.into(),
        name: cwd.into(),
        latest_ms: 0,
        sessions: sessions
            .iter()
            .map(|&(path, created_ms)| SessionMeta {
                path: path.into(),
                id: path.into(),
                title: "同名会话".into(),
                timestamp: String::new(),
                created_ms,
                modified_ms: 100 - created_ms,
            })
            .collect(),
    }
}

fn paths(order: &Order, group: &ProjectGroup) -> Vec<String> {
    order
        .sessions(group)
        .iter()
        .map(|s| s.path.clone())
        .collect()
}

#[test]
fn order_and_pins_survive_restart_and_rescan() {
    let mut order = Order::default();
    let a = group("a", &[("one", 1), ("two", 2), ("three", 3)]);
    assert_eq!(paths(&order, &a), ["three", "two", "one"]);
    let project_paths = ["a", "b", "c"].map(String::from).to_vec();
    assert!(order.reorder(None, project_paths, "a", "c"));
    assert!(order.reorder(Some("a"), paths(&order, &a), "two", "three"));
    order.pinned_projects.insert("b".into());
    order.pinned_sessions.insert("one".into());

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sidebar-order.json");
    order.save_to(file.clone()).unwrap();
    let restored = Order::load_from(file);
    let groups = [
        group("a", &[("three", 3), ("one", 1), ("four", 4), ("two", 2)]),
        group("new", &[]),
        group("b", &[]),
        group("c", &[]),
    ];
    assert_eq!(restored.projects(&groups, &HashSet::new()), [2, 3, 0, 1]);
    let hidden = HashSet::from(["c".into()]);
    assert_eq!(restored.projects(&groups, &hidden), [2, 0, 1]);
    assert_eq!(
        paths(&restored, &groups[0]),
        ["one", "four", "two", "three"]
    );
}

#[test]
fn preserves_tail_other_projects_and_order_after_invalid_drops() {
    let mut order = Order::default();
    let a = group(
        "a",
        &[("a", 6), ("b", 5), ("c", 4), ("d", 3), ("e", 2), ("f", 1)],
    );
    let b = group("b", &[("x", 3), ("y", 1)]);
    assert!(order.reorder(Some("a"), paths(&order, &a), "a", "c"));
    assert!(order.reorder(Some("b"), paths(&order, &b), "y", "x"));
    assert!(!order.reorder(Some("a"), paths(&order, &a), "a", "x"));
    assert!(!order.reorder(Some("a"), paths(&order, &a), "a", "a"));
    assert_eq!(paths(&order, &a), ["b", "c", "a", "d", "e", "f"]);
    assert_eq!(paths(&order, &b), ["y", "x"]);
}

#[test]
fn malformed_order_uses_backup_then_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sidebar-order.json");
    let mut order = Order::default();
    order.pinned_projects.insert("a".into());
    order.save_to(file.clone()).unwrap();
    order.save_to(file.clone()).unwrap();
    std::fs::write(&file, "{").unwrap();
    assert!(Order::load_from(file.clone()).pinned_projects.contains("a"));
    std::fs::write(file.with_extension("json.bak"), "{}").unwrap();
    assert!(Order::load_from(file).pinned_projects.is_empty());
}

#[test]
fn visible_rows_follow_rescan_rename_pin_and_reorder() {
    let mut state = crate::sidebar_state::SidebarState::default();
    let mut a = group("a", &[("a", 3), ("b", 2), ("c", 1)]);
    assert_eq!(state.order.visible(&a, 1)[0].path, "a");
    state.toggle_pin_session("c");
    assert_eq!(state.order.visible(&a, 1)[0].path, "c");
    state.toggle_pin_session("c");
    assert_eq!(state.order.visible(&a, 1)[0].path, "a");
    assert!(
        state
            .order
            .reorder(Some("a"), paths(&state.order, &a), "b", "a")
    );
    assert_eq!(state.order.visible(&a, 1)[0].path, "b");
    a.sessions[1].title = "新标题".into();
    assert_eq!(state.order.visible(&a, 1)[0].title, "新标题");
    a = group("a", &[("c", 1), ("a", 3), ("d", 4)]);
    state.order.invalidate_sessions();
    let visible = state.order.visible(&a, 2);
    assert_eq!(
        [visible[0].path.as_str(), visible[1].path.as_str()],
        ["d", "a"]
    );
}

#[test]
fn sending_messages_does_not_move_projects() {
    let mut order = Order::default();
    let mut groups = [group("a", &[]), group("b", &[])];
    assert!(order.remember_projects(&groups));
    groups.reverse();
    assert!(!order.remember_projects(&groups));
    assert_eq!(order.projects(&groups, &HashSet::new()), [1, 0]);
    assert!(order.reorder(None, vec!["a".into(), "b".into()], "b", "a"));
    assert_eq!(order.projects(&groups, &HashSet::new()), [0, 1]);
}
