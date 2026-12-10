//! The sidebar tree: a session's windows listed beneath it, grouped by the `+<tag> · `
//! project-tag convention their names carry.
use super::super::sidebar::{project_tag, tree_order, without_project_tag};
use super::*;

#[test]
fn project_tags_follow_the_name_convention() {
    assert_eq!(
        project_tag("+nix/config · Fix tab names"),
        Some("+nix/config")
    );
    assert_eq!(
        project_tag("π - +nix/config · Fix tab names - nix-config"),
        Some("+nix/config"),
        "decoration around the name is tolerated"
    );
    assert_eq!(project_tag("#global · notes"), Some("#global"));
    assert_eq!(project_tag("+nix/config"), Some("+nix/config"));
    assert_eq!(project_tag("Untitled"), None);
    assert_eq!(
        project_tag("Fix +nix/config later"),
        None,
        "no tag, no group"
    );
    assert_eq!(project_tag("a · b · c"), None);
    assert_eq!(project_tag(""), None);
}

#[test]
fn tree_rows_hide_the_tag_prefix_while_the_plain_list_keeps_it() {
    assert_eq!(
        without_project_tag("π - +nix/config · Fix tab names - nix-config"),
        "π - Fix tab names - nix-config",
        "only the tag prefix goes, the name's decoration stays"
    );
    assert_eq!(without_project_tag("+zj-tree · second"), "second");
    assert_eq!(without_project_tag("#global · notes"), "notes");
    assert_eq!(without_project_tag("plain"), "plain", "nothing to hide");
    assert_eq!(without_project_tag(""), "");
}

#[test]
fn the_tree_groups_windows_by_tag_and_keeps_the_untagged_last() {
    let labels: Vec<String> = [
        "plain",
        "+zj-tree · second",
        "+nix/config · third",
        "+zj-tree · fourth",
        "notes",
    ]
    .iter()
    .map(|label| (*label).to_owned())
    .collect();
    assert_eq!(
        tree_order(&labels),
        vec![
            (Some("+nix/config".to_owned()), 2),
            (Some("+zj-tree".to_owned()), 1),
            (Some("+zj-tree".to_owned()), 3),
            (None, 0),
            (None, 4),
        ]
    );
}

/// A one-session workspace whose two windows carry project tags.
fn tagged_workspace() -> (Workspace, flume::Receiver<HostCommand>) {
    let (mut ws, rx) = tabbed_workspace("single");
    let view = ws.hosts[0].model.views.get_mut("s").unwrap();
    view.windows[0].label = Some("+zj-tree · second".into());
    view.windows[1].label = Some("+nix/config · third".into());
    ws.settings.sidebar_tree = true;
    ws.toggle_sidebar();
    (ws, rx)
}

#[test]
fn the_sidebar_tree_lists_each_sessions_windows_under_their_tag() {
    let (ws, _rx) = tagged_workspace();
    let mut rt = runtime(ws);
    for _ in 0..6 {
        rt.frame(1. / 60.);
    }
    assert!(
        has(&rt, "sidebar-tab:0:s:single"),
        "the session's windows are listed beneath it"
    );
    assert!(has(&rt, "sidebar-tab:0:s:split"));
    assert!(
        has(&rt, "sidebar-tag:0:s:+nix/config"),
        "each tag heads its group"
    );
    assert!(has(&rt, "sidebar-tag:0:s:+zj-tree"));
    let rows = [
        "sidebar-tag:0:s:+nix/config",
        "sidebar-tab:0:s:split",
        "sidebar-tag:0:s:+zj-tree",
        "sidebar-tab:0:s:single",
    ];
    let tops: Vec<f32> = rows
        .iter()
        .map(|key| {
            rt.elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref() == Some(*key))
                .unwrap_or_else(|| panic!("missing {key}"))
                .rect[1]
        })
        .collect();
    assert!(
        tops.windows(2).all(|pair| pair[0] <= pair[1]),
        "tag groups list in order: {tops:?}"
    );
    let shown = element_text(&rt, "sidebar-tab:0:s:split").join(" ");
    assert!(
        shown.contains("third") && !shown.contains("+nix/config"),
        "the row under its tag heading drops the redundant prefix: {shown:?}"
    );
    std::fs::remove_file(&rt.state.settings_path).ok();
}

#[test]
fn the_plain_sidebar_list_keeps_full_names_and_the_sessions_order() {
    let (mut ws, _rx) = tabbed_workspace("single");
    let view = ws.hosts[0].model.views.get_mut("s").unwrap();
    view.windows[0].label = Some("+zj-tree · second".into());
    view.windows[1].label = Some("+nix/config · third".into());
    ws.settings.vertical_tabs = true;
    ws.toggle_sidebar();
    let mut rt = runtime(ws);
    for _ in 0..6 {
        rt.frame(1. / 60.);
    }
    assert!(
        !has(&rt, "sidebar-tag:0:s:+nix/config"),
        "no headings without the tree"
    );
    let shown = element_text(&rt, "sidebar-tab:0:s:single").join(" ");
    assert!(
        shown.contains("+zj-tree · second"),
        "the plain list keeps the name as it is: {shown:?}"
    );
    let top = |key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
            .rect[1]
    };
    assert!(
        top("sidebar-tab:0:s:single") < top("sidebar-tab:0:s:split"),
        "the plain list keeps the session's own order"
    );
    std::fs::remove_file(&rt.state.settings_path).ok();
}

#[test]
fn without_the_tree_the_sidebar_still_lists_sessions_only() {
    let (mut ws, _rx) = tabbed_workspace("single");
    ws.toggle_sidebar();
    let mut rt = runtime(ws);
    for _ in 0..6 {
        rt.frame(1. / 60.);
    }
    assert!(!has(&rt, "sidebar-tab:0:s:single"), "sessions only");
    std::fs::remove_file(&rt.state.settings_path).ok();
}

#[test]
fn the_sidebar_tree_loads_the_views_it_lists() {
    fn latest(rx: &flume::Receiver<HostCommand>) -> Option<Vec<String>> {
        rx.try_iter()
            .filter_map(|c| match c {
                HostCommand::PrefetchViews(ids) => {
                    let mut ids: Vec<_> = ids.into_iter().collect();
                    ids.sort();
                    Some(ids)
                }
                _ => None,
            })
            .last()
    }
    let (mut ws, rx) = tabbed_workspace("single");
    ws.settings.sidebar_tree = true;
    ws.toggle_sidebar();
    let mut rt = runtime(ws);
    for _ in 0..6 {
        rt.frame(1. / 60.);
    }
    assert_eq!(
        latest(&rx),
        Some(vec!["s".to_owned()]),
        "the tree's sessions are read even without Sidebar tab position"
    );
    std::fs::remove_file(&rt.state.settings_path).ok();
}
