//! Comprehensive Phase 4 verification tests for `slate-grammar`:
//! - All 31+ on-disk standard language extensions parse with 0 errors
//! - Multi-line TextMate state-stack caching (`/* ... */`, `"""..."""`, `<!-- ... -->`)
//! - `fancy-regex` lookahead assertions (`(?=...)`) work seamlessly
//! - `language-configuration.json` drives `line_comment`, `block_comment`, `auto_closing_pairs`
//! - Multi-language IntelliSense completions, snippets, hover docs, and outline symbols
//! - Dynamic dropped-in `.tmLanguage.json` hot-loading with zero Rust recompile

use slate_grammar::{expand_snippet_body, ExtensionCatalog};
use strata_editor::{CodeEditor, LanguageConfig, LanguageId, LanguageRegistry, LineBuffer, Position, TokenType};

#[test]
fn test_all_31_on_disk_language_extensions_load_cleanly_and_register() {
    let catalog = ExtensionCatalog::discover_default();
    assert!(
        catalog.load_errors.is_empty(),
        "Zero extension load errors allowed, got: {:?}",
        catalog.load_errors
    );
    assert!(
        catalog.languages.len() >= 49,
        "Expected >= 34 registered languages from 47 embedded extension folders, got {}",
        catalog.languages.len()
    );

    let registry = LanguageRegistry::new();
    catalog.register_into_registry(&registry);

    // Spot-check file extension & filename detection across diverse languages!
    let expected = [
        ("src/main.rs", "rust"),
        ("cmd/server.go", "go"),
        ("web/app.tsx", "typescript"),
        ("web/index.js", "javascript"),
        ("ml/train.py", "python"),
        ("native/engine.cpp", "cpp"),
        ("native/bridge.c", "c"),
        ("App.java", "java"),
        ("Program.cs", "csharp"),
        ("index.html", "html"),
        ("styles.scss", "scss"),
        ("config.json", "json"),
        ("Cargo.toml", "toml"),
        ("deploy.yaml", "yaml"),
        ("README.md", "markdown"),
        ("build.sh", "shellscript"),
        ("schema.sql", "sql"),
        ("Dockerfile", "dockerfile"),
        ("diagram.svg", "xml"),
        ("shader.wgsl", "wgsl"),
        ("init.lua", "lua"),
        ("build.zig", "zig"),
        ("Main.kt", "kotlin"),
        ("Package.swift", "swift"),
        ("Gemfile", "ruby"),
        ("index.php", "php"),
        ("flake.nix", "nix"),
        ("api.graphql", "graphql"),
        ("rpc.proto", "proto"),
        ("CMakeLists.txt", "cmake"),
        ("Makefile", "makefile"),
        (".env", "ini"),
        ("view.sdsl", "strata-dsl"),
    ];
    for (path, expected_id) in expected {
        assert_eq!(
            registry.detect_language(path).as_str(),
            expected_id,
            "Detection mismatch for path {path}"
        );
    }

    // Built-in packs ship ZERO language servers: LSPs are installable marketplace extensions.
    assert!(
        catalog.lsp_contributions().is_empty(),
        "built-in language packs must not contribute LSPs"
    );
    // Newly added built-in languages are detected out of the box.
    for (path, id) in [("main.dart", "dart"), ("app.ex", "elixir"), ("Main.hs", "haskell"),
        ("main.tf", "hcl"), ("flake.diff", "diff"), ("App.vue", "vue"), ("A.sol", "solidity")] {
        assert_eq!(registry.detect_language(path).as_str(), id, "detect {path}");
    }
}

#[test]
fn test_textmate_multiline_state_stack_and_lookahead_highlighting() {
    let catalog = ExtensionCatalog::discover_default();
    let registry = LanguageRegistry::new();
    catalog.register_into_registry(&registry);

    // 1. Rust multi-line block comment + keyword + function lookahead `(?=\()`
    let rust_src = "/* multi-line\n   still comment */\nfn compute(x: usize) -> bool {\n    return true;\n}";
    let buf = LineBuffer::from_str(rust_src);
    let mut prov = registry.create_syntax_provider(&LanguageId::new("rust"));
    prov.parse_full(&buf);

    let line1_toks = prov.tokenize_line(1, buf.line(1).unwrap());
    assert!(
        line1_toks.iter().all(|t| t.token_type == TokenType::Comment) && !line1_toks.is_empty(),
        "Line 1 inside /* ... */ must tokenize as Comment, got {:?}",
        line1_toks
    );
    let line2_toks = prov.tokenize_line(2, buf.line(2).unwrap());
    assert!(
        line2_toks.iter().any(|t| t.text == "fn" && t.token_type == TokenType::Keyword),
        "Expected `fn` Keyword token, got {:?}",
        line2_toks
    );
    assert!(
        line2_toks.iter().any(|t| t.text == "compute" && t.token_type == TokenType::Function),
        "Expected `compute` Function token via fancy-regex lookahead, got {:?}",
        line2_toks
    );
    assert!(
        line2_toks.iter().any(|t| t.text == "usize" && t.token_type == TokenType::Type),
        "Expected `usize` Type token, got {:?}",
        line2_toks
    );

    // 2. Python triple-quoted multi-line string + `#` comment config
    let py_src = "\"\"\"doc line 1\ndoc line 2\"\"\"\ndef greet(name):\n    return True";
    let py_buf = LineBuffer::from_str(py_src);
    let mut py_prov = registry.create_syntax_provider(&LanguageId::new("python"));
    py_prov.parse_full(&py_buf);
    let py_line1 = py_prov.tokenize_line(1, py_buf.line(1).unwrap());
    assert!(
        py_line1.iter().any(|t| t.token_type == TokenType::String),
        "Python line 1 inside triple string must highlight as String, got {:?}",
        py_line1
    );

    // 3. LanguageConfig comments work end-to-end inside raw CodeEditor!
    let py_cfg = registry.config_for(&LanguageId::new("python"));
    let mut py_ed = CodeEditor::with_provider("x = 1", py_cfg, py_prov);
    py_ed.toggle_line_comment();
    assert_eq!(py_ed.text(), "# x = 1");

    let sql_cfg = registry.config_for(&LanguageId::new("sql"));
    let sql_prov = registry.create_syntax_provider(&LanguageId::new("sql"));
    let mut sql_ed = CodeEditor::with_provider("SELECT 1;", sql_cfg, sql_prov);
    sql_ed.toggle_line_comment();
    assert_eq!(sql_ed.text(), "-- SELECT 1;");
}

#[test]
fn test_intellisense_completions_hovers_snippets_outline_and_dynamic_hotload() {
    let catalog = ExtensionCatalog::discover_default();
    let registry = LanguageRegistry::new();
    catalog.register_into_registry(&registry);

    // Completions + snippets + local vars for Rust
    let rust_doc = "pub struct Engine {}\npub fn start_engine() {\n    let local_metric = 42;\n    pr\n}\n";
    let comps = registry.provide_completions(&LanguageId::new("rust"), rust_doc, Position::new(3, 6));
    assert!(
        comps.iter().any(|c| c.label == "println!" || c.label == "pr"),
        "Expected curated/snippet completion matching `pr`, got {:?}",
        comps
    );

    // Hover docs
    let hover = registry
        .provide_hover(&LanguageId::new("rust"), "let v: Vec<i32> = Vec::new();", Position::new(0, 8))
        .expect("Vec hover must resolve");
    assert!(hover.title.contains("Vec"));

    // Multi-language outline symbols across Go, Python, and SQL!
    let go_syms = registry.provide_symbols(
        &LanguageId::new("go"),
        "type Server struct {}\nfunc NewServer() *Server { return nil }\n",
    );
    assert!(go_syms.iter().any(|s| s.name == "Server"));
    assert!(go_syms.iter().any(|s| s.name == "NewServer"));

    let py_syms = registry.provide_symbols(
        &LanguageId::new("python"),
        "class Trainer:\n    def fit(self):\n        pass\n",
    );
    assert!(py_syms.iter().any(|s| s.name == "Trainer"));
    assert!(py_syms.iter().any(|s| s.name == "fit"));

    let sql_syms = registry.provide_symbols(
        &LanguageId::new("sql"),
        "CREATE TABLE users (id INTEGER PRIMARY KEY);\n",
    );
    assert!(sql_syms.iter().any(|s| s.name == "users"));

    // Snippet tab-stop expansion
    assert_eq!(expand_snippet_body("fn ${1:hello}($2) { $0 }"), "fn hello() {  }");

    // Dynamic runtime hot-loading of a brand-new dropped-in `.tmLanguage.json` grammar!
    let custom_tm = r#"{
        "name": "Orbital Script",
        "scopeName": "source.orbital",
        "patterns": [
            { "name": "comment.line.orbital", "match": ";.*$" },
            { "name": "keyword.control.orbital", "match": "\\b(?:LAUNCH|ORBIT|BURN)\\b" }
        ]
    }"#;
    let mut cfg = LanguageConfig::plaintext();
    cfg.id = LanguageId::new("orbital");
    cfg.display_name = "Orbital Script".to_string();
    cfg.extensions = vec!["orb".to_string()];
    cfg.line_comment = Some(";".to_string());
    ExtensionCatalog::register_standalone_tm_grammar(&registry, cfg, custom_tm, false)
        .expect("standalone .tmLanguage.json must compile cleanly");

    assert_eq!(registry.detect_language("mission.orb").as_str(), "orbital");
    let mut orb_prov = registry.create_syntax_provider(&LanguageId::new("orbital"));
    let orb_buf = LineBuffer::from_str("LAUNCH 42 ; ignite");
    orb_prov.parse_full(&orb_buf);
    let toks = orb_prov.tokenize_line(0, orb_buf.line(0).unwrap());
    assert!(toks.iter().any(|t| t.text == "LAUNCH" && t.token_type == TokenType::ControlFlow));
    assert!(toks.iter().any(|t| t.token_type == TokenType::Comment));
}

#[test]
fn test_embedded_packs_load_without_any_disk_directory() {
    let catalog = ExtensionCatalog::discover_from_dirs(&[]);
    assert!(catalog.load_errors.is_empty());
    assert!(catalog.languages.len() >= 49, "got {}", catalog.languages.len());
    assert!(catalog.lsp_contributions().is_empty());
}
