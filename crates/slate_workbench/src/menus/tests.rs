use super::*;

fn count_submenus(entries: &[MenuEntry]) -> usize {
    entries
        .iter()
        .map(|e| match e {
            MenuEntry::Submenu { items, .. } => 1 + count_submenus(items),
            _ => 0,
        })
        .sum()
}

#[test]
fn test_all_8_top_menus_16_submenus_and_4_context_menus() {
    let kb = KeybindingService::with_default_bindings();
    let ctx = MenuEvalContext {
        has_active_editor: true,
        can_undo: true,
        can_redo: false,
        dirty_file_count: 0,
        auto_save: true,
        word_wrap: true,
        minimap: true,
        multi_cursor_ctrl_click: false,
        ..MenuEvalContext::default()
    };

    let mut total_submenus = 0usize;
    for &name in MenuRegistry::top_bar_menus() {
        let items = MenuRegistry::build_top_menu(name, &ctx, &kb);
        assert!(!items.is_empty(), "Menu {name} should not be empty");
        total_submenus += count_submenus(&items);
    }
    // File: New Window with Profile, Open Recent, Share, Preferences, Themes (5)
    // View: Appearance + 6 nested (Activity Bar, Panel Pos, Align Panel, Tab Bar, Editor Actions, Render WS) + Editor Layout (8)
    // Go: Switch Editor, Switch Group (2)
    // Run: New Breakpoint (1)
    // Total = 16 cascading 2nd-/3rd-level submenus!
    assert_eq!(total_submenus, 16, "Expected all 16 cascading top-bar submenus");

    // Verify File dynamic states: Save All disabled when dirty_file_count == 0, Auto Save checked!
    let file = MenuRegistry::build_top_menu("File", &ctx, &kb);
    assert!(file.iter().any(|e| matches!(
        e,
        MenuEntry::Action { label, disabled: true, .. } if label == "Save All"
    )));
    assert!(file.iter().any(|e| matches!(
        e,
        MenuEntry::Action { label, checked: true, .. } if label == "Auto Save"
    )));

    // Verify Edit dynamic states: Undo enabled, Redo disabled!
    let edit = MenuRegistry::build_top_menu("Edit", &ctx, &kb);
    assert!(edit.iter().any(|e| matches!(
        e,
        MenuEntry::Action { label, disabled: false, .. } if label == "Undo"
    )));
    assert!(edit.iter().any(|e| matches!(
        e,
        MenuEntry::Action { label, disabled: true, .. } if label == "Redo"
    )));

    // Verify Selection dynamic multi-cursor toggle label!
    let sel = MenuRegistry::build_top_menu("Selection", &ctx, &kb);
    assert!(sel.iter().any(|e| matches!(
        e,
        MenuEntry::Action { label, .. } if label == "Switch to Ctrl+Click for Multi-Cursor"
    )));

    // Verify all 4 context/gear menus!
    let gear = MenuRegistry::build_gear_menu(&ctx, &kb);
    assert!(count_submenus(&gear) >= 1);
    let ed_ctx = MenuRegistry::build_editor_context_menu(&ctx, &kb);
    assert!(ed_ctx.len() >= 10);
    let tab_ctx = MenuRegistry::build_tab_context_menu(0, 0, &kb);
    assert!(count_submenus(&tab_ctx) >= 1);
    let exp_ctx = MenuRegistry::build_explorer_context_menu("src/main.rs", false, &kb);
    assert!(exp_ctx.len() >= 8);
}
