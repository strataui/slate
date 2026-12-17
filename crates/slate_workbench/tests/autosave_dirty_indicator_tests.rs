use slate_workbench::{render_workbench, WorkbenchHandle, WorkbenchState};
use strata_dom::{Attribute, NodeBlueprint};

fn contains_prop(node: &NodeBlueprint, key: &str) -> bool {
    match node {
        NodeBlueprint::Element { attributes, children, .. } => {
            attributes.iter().any(|a| matches!(a, Attribute::Property { key: k, .. } if k == key))
                || children.iter().any(|c| contains_prop(c, key))
        }
        NodeBlueprint::Fragment(children) => children.iter().any(|c| contains_prop(c, key)),
        _ => false,
    }
}

fn dirty_workbench(auto_save: bool) -> WorkbenchHandle {
    let dir = std::env::temp_dir().join(format!("slate-autosave-test-{auto_save}"));
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(dir.join("a.txt"), "hello\n").unwrap();
    let mut st = WorkbenchState::new(&dir);
    st.open_file("a.txt").unwrap();
    st.auto_save = auto_save;
    st.active_code_handle()
        .unwrap()
        .with_editor_mut(|ed| ed.insert_text("x"));
    WorkbenchHandle::new(st)
}

#[test]
fn dirty_dot_hidden_when_auto_save_enabled() {
    let h = dirty_workbench(true);
    assert!(!contains_prop(&render_workbench(&h), "data-tab-dirty"));
}

#[test]
fn dirty_dot_shown_when_auto_save_disabled() {
    let h = dirty_workbench(false);
    assert!(contains_prop(&render_workbench(&h), "data-tab-dirty"));
}

#[test]
fn root_never_leaks_pointer_cursor() {
    let h = dirty_workbench(false);
    assert!(contains_prop(&render_workbench(&h), "data-dismiss-backdrop"));
}
