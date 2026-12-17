//! Enforces docs/COLOR_RULEBOOK.md on every built-in theme so all languages share one
//! unified, readable color grammar.

use slate_workbench::WorkbenchTheme;

/// Extracts the effective hex color from `#rrggbb`, `#rgb` or `var(--x, #rrggbb)`.
fn rgb(value: &str) -> (f64, f64, f64) {
    let start = value.rfind('#').unwrap_or_else(|| panic!("no hex color in {value}"));
    let hex: String = value[start + 1..].chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    let h = if hex.len() == 3 {
        hex.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        hex
    };
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64 / 255.0;
    (p(0), p(2), p(4))
}

fn lum(hex: &str) -> f64 {
    let (r, g, b) = rgb(hex);
    let f = |c: f64| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
}

fn contrast(a: &str, b: &str) -> f64 {
    let (la, lb) = (lum(a), lum(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn themes() -> Vec<WorkbenchTheme> {
    vec![
        WorkbenchTheme::modern_dark_plus(),
        WorkbenchTheme::obsidian_dark(),
        WorkbenchTheme::daylight_light(),
        WorkbenchTheme::nordic_slate(),
        WorkbenchTheme::high_contrast_dark(),
        WorkbenchTheme::midnight_amber(),
    ]
}

#[test]
fn core_roles_are_pairwise_distinct() {
    for t in themes() {
        let e = &t.editor;
        let roles = [
            ("keyword", &e.tok_keyword),
            ("control", &e.tok_control),
            ("type", &e.tok_type),
            ("function", &e.tok_function),
            ("string", &e.tok_string),
            ("number", &e.tok_number),
            ("comment", &e.tok_comment),
        ];
        for (i, (na, ca)) in roles.iter().enumerate() {
            for (nb, cb) in roles.iter().skip(i + 1) {
                assert!(
                    !ca.eq_ignore_ascii_case(cb),
                    "theme {}: '{na}' and '{nb}' share color {ca}",
                    t.id
                );
            }
        }
    }
}

#[test]
fn roles_are_readable_against_editor_background() {
    for t in themes() {
        let e = &t.editor;
        let bg = e.bg.as_str();
        let strong = [
            ("keyword", &e.tok_keyword),
            ("control", &e.tok_control),
            ("type", &e.tok_type),
            ("function", &e.tok_function),
            ("string", &e.tok_string),
            ("number", &e.tok_number),
            ("identifier", &e.tok_identifier),
        ];
        for (name, c) in strong {
            let r = contrast(c, bg);
            assert!(r >= 4.5, "theme {}: {name} {c} contrast {r:.2} < 4.5 on {bg}", t.id);
        }
        let r = contrast(&e.tok_comment, bg);
        assert!(r >= 3.0, "theme {}: comment contrast {r:.2} < 3.0", t.id);
    }
}

#[test]
fn comments_are_quieter_than_code_and_punctuation_does_not_compete() {
    for t in themes() {
        let e = &t.editor;
        let bg = e.bg.as_str();
        assert!(
            contrast(&e.tok_comment, bg) <= contrast(&e.tok_identifier, bg) + 0.01,
            "theme {}: comments must not out-contrast identifiers",
            t.id
        );
        for (n, c) in [("operator", &e.tok_operator), ("punctuation", &e.tok_punctuation)] {
            for (rn, rc) in [("keyword", &e.tok_keyword), ("type", &e.tok_type), ("function", &e.tok_function)] {
                assert!(!c.eq_ignore_ascii_case(rc), "theme {}: {n} equals {rn}", t.id);
            }
        }
    }
}
