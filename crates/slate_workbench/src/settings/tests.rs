use serde_json::json;

use super::*;

#[test]
fn test_50_plus_schemas_and_standard_filter_tokens() {
    let svc = SettingsService::with_core_schemas();
    let all = svc.search_schemas("");
    assert!(all.len() >= 50, "Expected 50+ authentic schemas, got {}", all.len());

    // Initially 0 modified
    assert!(svc.search_schemas("@modified").is_empty());

    // Modify editor.fontSize and filter via @modified & @id: & @feature:
    svc.set(SettingScope::User, "editor.fontSize", json!(16));
    assert!(svc.is_modified(&SettingScope::User, "editor.fontSize"));
    let modded = svc.search_schemas("@modified");
    assert_eq!(modded.len(), 1);
    assert_eq!(modded[0].key, "editor.fontSize");

    let by_feat = svc.search_schemas("@feature:terminal");
    assert!(by_feat.iter().any(|s| s.key == "terminal.integrated.fontSize"));

    let by_id = svc.search_schemas("@id:editor.renderWhitespace");
    assert_eq!(by_id.len(), 1);

    let by_lang = svc.search_schemas("@lang:rust");
    assert!(by_lang.iter().all(|s| s.key.starts_with("editor.") || s.key.starts_with("files.")));

    svc.reset_setting(SettingScope::User, "editor.fontSize");
    assert!(!svc.is_modified(&SettingScope::User, "editor.fontSize"));
    assert_eq!(svc.get_i64("editor.fontSize", None, 0), 13);
}
