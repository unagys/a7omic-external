use super::*;

#[test]
fn pages_root_children_and_search_results() {

    let snapshot = WorkspaceSnapshot {
        summary: WorkspaceScanDto { generation: 42, total_nodes: 3, ..Default::default() },
        nodes: vec![
            WorkspaceNodeDto {
                id: "root".to_string(),
                path: "Workspace".to_string(),
                ..Default::default()
            },
            WorkspaceNodeDto {
                id: "balls".to_string(),
                parent_id: Some("root".to_string()),
                name: "Balls".to_string(),
                class_name: "Folder".to_string(),
                path: "Workspace/Balls".to_string(),
                depth: 1,
                ..Default::default()
            },
            WorkspaceNodeDto {
                id: "ball".to_string(),
                parent_id: Some("balls".to_string()),
                name: "27".to_string(),
                class_name: "Part".to_string(),
                path: "Workspace/Balls/27".to_string(),
                depth: 2,
                real_ball: true,
                ..Default::default()
            },
        ],
    };

    let root = snapshot.page(None, None, 0, 25).unwrap();
    assert_eq!(root.nodes.len(), 1);
    assert_eq!(root.nodes[0].name, "Balls");

    let search = snapshot.page(None, Some("realBall"), 0, 25).unwrap();
    assert!(search.nodes.is_empty());

    let children = snapshot.page(Some("balls"), None, 0, 25).unwrap();
    assert_eq!(children.nodes[0].id, "ball");

}
