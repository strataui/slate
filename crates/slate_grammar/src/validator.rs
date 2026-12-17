//! Built-in, LSP-free syntax validation for Slate.
//!
//! Provides fast, deterministic syntax error detection that works out of the box for every
//! built-in language, without any language server:
//! - comment/string-aware delimiter balancing (`()`, `[]`, `{}`),
//! - unterminated strings and block comments,
//! - strict parsers for JSON, TOML, YAML (structure) and XML/HTML (tag matching),
//! - Python indentation and block-header (`:`) checks,
//! - invalid numeric literals and string escapes for C-family languages.

use strata_editor::{Position, SyntaxDiagnostic};

/// Lexical profile describing how a language writes comments and strings.
#[derive(Debug, Clone, Copy)]
struct Lex {
    line_comments: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    /// Quote characters that open a string literal.
    quotes: &'static [char],
    /// Whether a plain `"` string may legally span lines.
    multiline_strings: bool,
    /// Rust style lifetimes/chars: a lone `'` is never reported as unterminated.
    lenient_single_quote: bool,
    triple_quotes: bool,
    check_brackets: bool,
    check_numbers: bool,
}

const C_LIKE: Lex = Lex {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: &['"', '\''],
    multiline_strings: false,
    lenient_single_quote: false,
    triple_quotes: false,
    check_brackets: true,
    check_numbers: true,
};

fn profile(language_id: &str) -> Option<Lex> {
    let id = language_id.to_ascii_lowercase();
    Some(match id.as_str() {
        "rust" => Lex {
            multiline_strings: true,
            lenient_single_quote: true,
            ..C_LIKE
        },
        "c" | "cpp" | "java" | "csharp" | "kotlin" | "swift" | "zig" | "go" | "dart" | "scala" => {
            let mut l = C_LIKE;
            if id == "go" {
                l.quotes = &['"', '`', '\''];
                l.multiline_strings = false;
            }
            if matches!(id.as_str(), "kotlin" | "swift" | "scala" | "csharp" | "dart") {
                l.triple_quotes = true;
                l.multiline_strings = true;
            }
            if id == "zig" {
                l.quotes = &['"', '\''];
            }
            l
        }
        "typescript" | "javascript" | "typescriptreact" | "javascriptreact" => Lex {
            quotes: &['"', '\'', '`'],
            ..C_LIKE
        },
        "css" | "scss" | "less" => Lex {
            line_comments: if id == "css" { &[] } else { &["//"] },
            check_numbers: false,
            ..C_LIKE
        },
        "php" => Lex {
            line_comments: &["//", "#"],
            multiline_strings: true,
            check_numbers: false,
            ..C_LIKE
        },
        "python" => Lex {
            line_comments: &["#"],
            block_comment: None,
            quotes: &['"', '\''],
            multiline_strings: false,
            lenient_single_quote: false,
            triple_quotes: true,
            check_brackets: true,
            check_numbers: false,
        },
        "ruby" | "shellscript" | "shell" | "makefile" | "dockerfile" | "nix" | "r" | "julia"
        | "powershell" | "elixir" | "hcl" | "terraform" | "cmake" => return None,
        "lua" => Lex {
            line_comments: &["--"],
            block_comment: Some(("--[[", "]]")),
            check_numbers: false,
            ..C_LIKE
        },
        "sql" => Lex {
            line_comments: &["--"],
            block_comment: Some(("/*", "*/")),
            quotes: &['\'', '"'],
            multiline_strings: true,
            check_numbers: false,
            ..C_LIKE
        },
        "proto" | "graphql" | "wgsl" | "glsl" | "solidity" | "strata-dsl" | "prisma" => Lex {
            multiline_strings: false,
            check_numbers: false,
            ..C_LIKE
        },
        _ => return None,
    })
}

fn diag(line: usize, col: usize, end_col: usize, msg: impl Into<String>) -> SyntaxDiagnostic {
    SyntaxDiagnostic {
        start: Position::new(line, col),
        end: Position::new(line, end_col.max(col + 1)),
        message: msg.into(),
        is_warning: false,
    }
}

/// Validates `text` for `language_id`. Returns an empty list for unsupported languages or
/// valid input. Never panics on arbitrary input.
pub fn validate(language_id: &str, text: &str) -> Vec<SyntaxDiagnostic> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let id = language_id.to_ascii_lowercase();
    match id.as_str() {
        "json" => return validate_json(text),
        "jsonc" => return Vec::new(),
        "toml" => return validate_toml(text),
        "yaml" | "yml" => return validate_yaml(text),
        "xml" | "html" | "svg" => return validate_markup(text, id == "html"),
        _ => {}
    }
    let Some(lex) = profile(&id) else {
        return Vec::new();
    };
    let mut out = validate_lexical(&lex, text);
    if id == "python" {
        out.extend(validate_python(text));
    }
    out.sort_by_key(|d| (d.start.line, d.start.col));
    out.truncate(100);
    out
}

fn validate_json(text: &str) -> Vec<SyntaxDiagnostic> {
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(_) => Vec::new(),
        Err(err) => {
            let line = err.line().saturating_sub(1);
            let col = err.column().saturating_sub(1);
            vec![diag(line, col, col + 1, format!("JSON syntax error: {err}"))]
        }
    }
}

fn validate_toml(text: &str) -> Vec<SyntaxDiagnostic> {
    match text.parse::<toml::Table>() {
        Ok(_) => Vec::new(),
        Err(err) => {
            let (line, col, end) = match err.span() {
                Some(span) => {
                    let before = &text[..span.start.min(text.len())];
                    let line = before.matches('\n').count();
                    let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count());
                    (line, col, col + text[span.start.min(text.len())..span.end.min(text.len())].chars().count().max(1))
                }
                None => (0, 0, 1),
            };
            vec![diag(line, col, end, format!("TOML syntax error: {}", err.message()))]
        }
    }
}

fn validate_lexical(lex: &Lex, text: &str) -> Vec<SyntaxDiagnostic> {
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let (mut line, mut col) = (0usize, 0usize);
    let mut stack: Vec<(char, usize, usize)> = Vec::new();
    let mut i = 0usize;

    let starts = |chars: &[char], i: usize, pat: &str| -> bool {
        let p: Vec<char> = pat.chars().collect();
        chars.len() >= i + p.len() && chars[i..i + p.len()] == p[..]
    };

    while i < n {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            col = 0;
            i += 1;
            continue;
        }
        // Block comments
        if let Some((open, close)) = lex.block_comment {
            if starts(&chars, i, open) {
                let (sl, sc) = (line, col);
                let olen = open.chars().count();
                i += olen;
                col += olen;
                let mut closed = false;
                while i < n {
                    if starts(&chars, i, close) {
                        let clen = close.chars().count();
                        i += clen;
                        col += clen;
                        closed = true;
                        break;
                    }
                    if chars[i] == '\n' {
                        line += 1;
                        col = 0;
                    } else {
                        col += 1;
                    }
                    i += 1;
                }
                if !closed {
                    out.push(diag(sl, sc, sc + olen, "Unterminated block comment"));
                }
                continue;
            }
        }
        // Line comments
        if lex.line_comments.iter().any(|lc| starts(&chars, i, lc)) {
            while i < n && chars[i] != '\n' {
                i += 1;
                col += 1;
            }
            continue;
        }
        // Strings
        if lex.quotes.contains(&c) {
            let (sl, sc) = (line, col);
            let triple = lex.triple_quotes
                && c != '`'
                && i + 2 < n
                && chars[i + 1] == c
                && chars[i + 2] == c;
            if triple {
                i += 3;
                col += 3;
                let mut closed = false;
                while i < n {
                    if chars[i] == '\\' && i + 1 < n {
                        i += 2;
                        col += 2;
                        continue;
                    }
                    if chars[i] == c && i + 2 < n && chars[i + 1] == c && chars[i + 2] == c {
                        i += 3;
                        col += 3;
                        closed = true;
                        break;
                    }
                    if chars[i] == '\n' {
                        line += 1;
                        col = 0;
                    } else {
                        col += 1;
                    }
                    i += 1;
                }
                if !closed {
                    out.push(diag(sl, sc, sc + 3, "Unterminated triple-quoted string"));
                }
                continue;
            }
            // Rust lifetimes / char literals: leniently skip a lone quote.
            if c == '\'' && lex.lenient_single_quote {
                // char literal: 'x' or '\n' or '\u{..}'; otherwise a lifetime.
                let mut j = i + 1;
                if j < n && chars[j] == '\\' {
                    j += 2;
                    while j < n && chars[j] != '\'' && chars[j] != '\n' && j - i < 12 {
                        j += 1;
                    }
                } else if j < n {
                    j += 1;
                }
                if j < n && chars[j] == '\'' {
                    col += j + 1 - i;
                    i = j + 1;
                } else {
                    i += 1;
                    col += 1;
                }
                continue;
            }
            let multiline = lex.multiline_strings || c == '`';
            i += 1;
            col += 1;
            let mut closed = false;
            while i < n {
                let ch = chars[i];
                if ch == '\\' {
                    if i + 1 < n {
                        let esc = chars[i + 1];
                        if esc == '\n' {
                            line += 1;
                            col = 0;
                        } else {
                            col += 2;
                            if lex.check_numbers
                                && c == '"'
                                && !matches!(
                                    esc,
                                    'n' | 'r' | 't' | '0' | '\\' | '"' | '\'' | 'x' | 'u' | 'U'
                                        | 'a' | 'b' | 'f' | 'v' | '`' | '$' | '{' | '}' | '%' | '#'
                                        | '1'..='7' | 'e' | '/' | '?'
                                )
                            {
                                out.push(diag(
                                    line,
                                    col - 2,
                                    col,
                                    format!("Invalid escape sequence '\\{esc}'"),
                                ));
                            }
                        }
                        i += 2;
                        continue;
                    }
                    i += 1;
                    col += 1;
                    continue;
                }
                if ch == c {
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                }
                if ch == '\n' {
                    if multiline {
                        line += 1;
                        col = 0;
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
                col += 1;
            }
            if !closed {
                out.push(diag(sl, sc, col.max(sc + 1), "Unterminated string literal"));
            }
            continue;
        }
        // Numbers
        if lex.check_numbers && c.is_ascii_digit() && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) {
            let start = i;
            let sc = col;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '.') {
                i += 1;
                col += 1;
            }
            let tok: String = chars[start..i].iter().collect();
            if let Some(msg) = bad_number(&tok) {
                out.push(diag(line, sc, col, msg));
            }
            continue;
        }
        // Brackets
        if lex.check_brackets {
            match c {
                '(' | '[' | '{' => stack.push((c, line, col)),
                ')' | ']' | '}' => {
                    let want = match c {
                        ')' => '(',
                        ']' => '[',
                        _ => '{',
                    };
                    match stack.last() {
                        Some(&(open, _, _)) if open == want => {
                            stack.pop();
                        }
                        Some(&(open, ol, oc)) => {
                            out.push(diag(
                                line,
                                col,
                                col + 1,
                                format!("Mismatched '{c}': expected closing for '{open}' opened at {}:{}", ol + 1, oc + 1),
                            ));
                            stack.pop();
                        }
                        None => out.push(diag(line, col, col + 1, format!("Unmatched closing '{c}'"))),
                    }
                }
                _ => {}
            }
        }
        i += 1;
        col += 1;
    }
    for (open, l, c) in stack {
        out.push(diag(l, c, c + 1, format!("Unclosed '{open}'")));
    }
    out
}

fn bad_number(tok: &str) -> Option<String> {
    let t = tok.replace('_', "");
    let lower = t.to_ascii_lowercase();
    let (radix, digits) = if let Some(r) = lower.strip_prefix("0x") {
        (16, r)
    } else if let Some(r) = lower.strip_prefix("0b") {
        (2, r)
    } else if let Some(r) = lower.strip_prefix("0o") {
        (8, r)
    } else {
        return None;
    };
    // Strip common type suffixes (u8, i32, usize, l, ul, f32 ...).
    let core: String = digits
        .chars()
        .take_while(|c| c.is_digit(radix) && !(radix == 16 && false))
        .collect();
    if core.is_empty() {
        return Some(format!("Invalid numeric literal '{tok}': missing digits"));
    }
    let rest = &digits[core.len()..];
    let suffix_ok = rest.is_empty()
        || rest.starts_with(['u', 'i', 'l', 'f', 'z', 'n'])
        || (radix != 16 && rest.starts_with('e'));
    if !suffix_ok {
        return Some(format!("Invalid digit in base-{radix} numeric literal '{tok}'"));
    }
    None
}

fn validate_python(text: &str) -> Vec<SyntaxDiagnostic> {
    let mut out = Vec::new();
    let mut saw_tab = false;
    let mut saw_space = false;
    let mut in_triple: Option<&str> = None;
    let mut paren_depth: i32 = 0;
    for (ln, raw) in text.lines().enumerate() {
        // Track triple-quoted docstrings so their content is ignored.
        let mut scan = raw;
        if let Some(q) = in_triple {
            match scan.find(q) {
                Some(idx) => {
                    in_triple = None;
                    scan = &scan[idx + 3..];
                }
                None => continue,
            }
        }
        for q in ["\"\"\"", "'''"] {
            let cnt = scan.matches(q).count();
            if cnt % 2 == 1 {
                in_triple = Some(q);
            }
        }
        let indent: String = raw.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if paren_depth == 0 {
            if indent.contains(' ') && indent.contains('\t') {
                out.push(diag(ln, 0, indent.len(), "Inconsistent use of tabs and spaces in indentation"));
            }
            saw_tab |= indent.contains('\t');
            saw_space |= indent.contains(' ');
            let first = trimmed.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
            let code = strip_py_comment(trimmed);
            let is_header = matches!(
                first,
                "def" | "class" | "if" | "elif" | "else" | "for" | "while" | "try" | "except"
                    | "finally" | "with"
            ) || (first == "async" && (code.starts_with("async def") || code.starts_with("async for") || code.starts_with("async with")));
            let opens: i32 = code.chars().filter(|c| "([{".contains(*c)).count() as i32;
            let closes: i32 = code.chars().filter(|c| ")]}".contains(*c)).count() as i32;
            if is_header && opens == closes && !code.ends_with('\\') {
                let c = code.trim_end();
                let is_one_liner = c.contains(':') && !c.ends_with(':');
                if !c.ends_with(':') && !is_one_liner {
                    let w = raw.trim_end().chars().count();
                    out.push(diag(ln, w.saturating_sub(1), w, format!("Expected ':' after '{first}' statement")));
                }
            }
        }
        let code = strip_py_comment(trimmed);
        paren_depth += code.chars().filter(|c| "([{".contains(*c)).count() as i32;
        paren_depth -= code.chars().filter(|c| ")]}".contains(*c)).count() as i32;
        paren_depth = paren_depth.max(0);
    }
    let _ = (saw_tab, saw_space);
    out
}

fn strip_py_comment(s: &str) -> &str {
    let mut quote: Option<char> = None;
    for (i, c) in s.char_indices() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                } else if c == '#' {
                    return s[..i].trim_end();
                }
            }
        }
    }
    s
}

fn validate_yaml(text: &str) -> Vec<SyntaxDiagnostic> {
    let mut out = Vec::new();
    let mut in_block_scalar: Option<usize> = None;
    let mut flow_depth: i32 = 0;
    let mut flow_start = (0usize, 0usize);
    for (ln, raw) in text.lines().enumerate() {
        let indent = raw.chars().take_while(|c| *c == ' ').count();
        if let Some(base) = in_block_scalar {
            if raw.trim().is_empty() || indent > base {
                continue;
            }
            in_block_scalar = None;
        }
        let trimmed = raw.trim_start_matches([' ', '\t']);
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if raw.trim_start_matches(' ').starts_with('\t') && flow_depth == 0 {
            out.push(diag(ln, indent, indent + 1, "Tabs are not allowed for YAML indentation"));
        }
        if trimmed.starts_with("---") || trimmed.starts_with("...") {
            continue;
        }
        // Scan characters tracking quotes and flow collections.
        let mut quote: Option<char> = None;
        let mut prev = ' ';
        let mut chars = trimmed.char_indices().peekable();
        let base_col = raw.chars().count() - trimmed.chars().count();
        let mut col_idx = 0usize;
        while let Some((_, c)) = chars.next() {
            let col = base_col + col_idx;
            col_idx += 1;
            match quote {
                Some(q) => {
                    if c == '\\' && q == '"' {
                        chars.next();
                        col_idx += 1;
                    } else if c == q {
                        quote = None;
                    }
                }
                None => match c {
                    '#' if prev == ' ' => break,
                    '"' | '\'' if prev == ' ' || "[{,:-".contains(prev) => quote = Some(c),
                    '[' | '{' => {
                        if flow_depth == 0 {
                            flow_start = (ln, col);
                        }
                        flow_depth += 1;
                    }
                    ']' | '}' => {
                        flow_depth -= 1;
                        if flow_depth < 0 {
                            out.push(diag(ln, col, col + 1, format!("Unmatched closing '{c}'")));
                            flow_depth = 0;
                        }
                    }
                    _ => {}
                },
            }
            prev = c;
        }
        if quote.is_some() {
            let w = raw.chars().count();
            out.push(diag(ln, base_col, w, "Unterminated quoted string"));
        }
        let t = trimmed.trim_end();
        if flow_depth == 0 && (t.ends_with('|') || t.ends_with('>') || t.ends_with("|-") || t.ends_with(">-") || t.ends_with("|+") || t.ends_with(">+")) {
            in_block_scalar = Some(indent);
        }
    }
    if flow_depth > 0 {
        out.push(diag(flow_start.0, flow_start.1, flow_start.1 + 1, "Unclosed flow collection"));
    }
    out
}

const HTML_VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr", "!doctype",
];

fn validate_markup(text: &str, html: bool) -> Vec<SyntaxDiagnostic> {
    let mut out = Vec::new();
    let mut stack: Vec<(String, usize, usize)> = Vec::new();
    let bytes: Vec<char> = text.chars().collect();
    let n = bytes.len();
    let (mut line, mut col) = (0usize, 0usize);
    let mut i = 0usize;
    let adv = |c: char, line: &mut usize, col: &mut usize| {
        if c == '\n' {
            *line += 1;
            *col = 0;
        } else {
            *col += 1;
        }
    };
    let starts = |i: usize, pat: &str| -> bool {
        let p: Vec<char> = pat.chars().collect();
        n >= i + p.len() && bytes[i..i + p.len()] == p[..]
    };
    while i < n {
        if bytes[i] != '<' {
            adv(bytes[i], &mut line, &mut col);
            i += 1;
            continue;
        }
        // comments / CDATA / PI
        for (open, close, name) in [("<!--", "-->", "comment"), ("<![CDATA[", "]]>", "CDATA section"), ("<?", "?>", "processing instruction")] {
            if starts(i, open) {
                let (sl, sc) = (line, col);
                let mut found = false;
                while i < n {
                    if starts(i, close) {
                        for _ in 0..close.chars().count() {
                            adv(bytes[i], &mut line, &mut col);
                            i += 1;
                        }
                        found = true;
                        break;
                    }
                    adv(bytes[i], &mut line, &mut col);
                    i += 1;
                }
                if !found {
                    out.push(diag(sl, sc, sc + open.len(), format!("Unterminated {name}")));
                }
                break;
            }
        }
        if i >= n || bytes[i] != '<' {
            continue;
        }
        if starts(i, "<!--") || starts(i, "<![CDATA[") || starts(i, "<?") {
            continue;
        }
        let (tl, tc) = (line, col);
        // Read the tag until '>' honouring quoted attribute values.
        let mut j = i + 1;
        let mut quote: Option<char> = None;
        let mut closed = false;
        while j < n {
            let c = bytes[j];
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None => {
                    if c == '"' || c == '\'' {
                        quote = Some(c);
                    } else if c == '>' {
                        closed = true;
                        break;
                    } else if c == '<' {
                        break;
                    }
                }
            }
            j += 1;
        }
        if !closed {
            out.push(diag(tl, tc, tc + 1, "Unterminated tag: missing '>'"));
            adv('<', &mut line, &mut col);
            i += 1;
            continue;
        }
        let inner: String = bytes[i + 1..j].iter().collect();
        for k in i..=j {
            adv(bytes[k], &mut line, &mut col);
        }
        i = j + 1;
        let inner_t = inner.trim();
        if inner_t.is_empty() {
            out.push(diag(tl, tc, tc + 2, "Empty tag"));
            continue;
        }
        if let Some(name) = inner_t.strip_prefix('/') {
            let name = name.trim().to_string();
            let key = if html { name.to_ascii_lowercase() } else { name.clone() };
            match stack.iter().rposition(|(n, _, _)| *n == key) {
                Some(pos) => {
                    for (unclosed, ul, uc) in stack.drain(pos + 1..) {
                        if !(html && matches!(unclosed.as_str(), "p" | "li" | "td" | "th" | "tr" | "dt" | "dd" | "option" | "thead" | "tbody" | "tfoot")) {
                            out.push(diag(ul, uc, uc + unclosed.len() + 1, format!("Unclosed tag <{unclosed}> before </{name}>")));
                        }
                    }
                    stack.pop();
                }
                None => out.push(diag(tl, tc, tc + name.len() + 3, format!("Unexpected closing tag </{name}>"))),
            }
            continue;
        }
        if inner_t.starts_with('!') && !html {
            continue;
        }
        let self_closing = inner_t.ends_with('/');
        let name: String = inner_t
            .trim_start_matches('!')
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != '/')
            .collect();
        let key = if html { name.to_ascii_lowercase() } else { name.clone() };
        let full = if inner_t.starts_with('!') { format!("!{key}") } else { key.clone() };
        if self_closing || (html && HTML_VOID.contains(&full.as_str())) {
            continue;
        }
        if html && (key == "script" || key == "style") {
            // Skip raw text content up to the matching closing tag.
            let close = format!("</{key}");
            let mut k = i;
            let low: Vec<char> = text.to_ascii_lowercase().chars().collect();
            let pat: Vec<char> = close.chars().collect();
            while k + pat.len() <= low.len() && low[k..k + pat.len()] != pat[..] {
                k += 1;
            }
            while i < k.min(n) {
                adv(bytes[i], &mut line, &mut col);
                i += 1;
            }
        }
        stack.push((key, tl, tc));
    }
    for (name, l, c) in stack {
        if html && matches!(name.as_str(), "p" | "li" | "td" | "th" | "tr" | "dt" | "dd" | "option" | "html" | "head" | "body") {
            continue;
        }
        out.push(diag(l, c, c + name.len() + 1, format!("Unclosed tag <{name}>")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msgs(lang: &str, src: &str) -> Vec<String> {
        validate(lang, src).into_iter().map(|d| d.message).collect()
    }

    #[test]
    fn json_valid_and_invalid() {
        assert!(msgs("json", r#"{"a": [1, 2]}"#).is_empty());
        assert_eq!(msgs("json", "{\"a\": }").len(), 1);
    }

    #[test]
    fn toml_valid_and_invalid() {
        assert!(msgs("toml", "[package]\nname = \"x\"\n").is_empty());
        let d = validate("toml", "[package]\nname = \n");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].start.line, 1);
    }

    #[test]
    fn yaml_checks() {
        assert!(msgs("yaml", "a: 1\nb:\n  - x\n  - y\nc: [1, 2]\n").is_empty());
        assert!(!msgs("yaml", "a: [1, 2\nb: 3\n").is_empty());
        assert!(!msgs("yaml", "a:\n\t- x\n").is_empty());
        assert!(!msgs("yaml", "a: \"oops\n").is_empty());
        assert!(msgs("yaml", "s: |\n  [not flow\n  \"quote\nt: 1\n").is_empty());
    }

    #[test]
    fn html_and_xml_checks() {
        assert!(msgs("html", "<!DOCTYPE html><html><body><img src=\"a\"><br><p>hi</p></body></html>").is_empty());
        assert!(!msgs("html", "<div><span></div>").is_empty());
        assert!(msgs("xml", "<a><b x=\"1\"/></a>").is_empty());
        assert!(!msgs("xml", "<a><b></a>").is_empty());
        assert!(!msgs("xml", "<a></b>").is_empty());
    }

    #[test]
    fn python_checks() {
        assert!(msgs("python", "def f(x):\n    return x\n\nclass A:\n    pass\n").is_empty());
        let m = msgs("python", "def f(x)\n    return x\n");
        assert!(m.iter().any(|s| s.contains("Expected ':'")));
        assert!(!msgs("python", "if x:\n\t  y = 1\n").is_empty());
        assert!(msgs("python", "x = \"\"\"a\nb(\n\"\"\"\nprint('ok')\n").is_empty());
        assert!(!msgs("python", "x = (1, 2\n").is_empty());
    }

    #[test]
    fn rust_checks() {
        let ok = "fn main<'a>(x: &'a str) { let c = 'x'; let s = \"a\\n\"; /* c */ println!(\"{}\", s); }\n";
        assert!(msgs("rust", ok).is_empty());
        assert!(!msgs("rust", "fn main() {\n").is_empty());
        assert!(!msgs("rust", "fn main() { ) }\n").is_empty());
        assert!(!msgs("rust", "let x = 0b2;\n").is_empty());
        assert!(!msgs("rust", "/* never closed\n").is_empty());
    }

    #[test]
    fn typescript_and_cpp_checks() {
        assert!(msgs("typescript", "const a = `x\ny${1}`; const f = () => { return [1]; };\n").is_empty());
        assert!(!msgs("typescript", "const a = \"oops;\n").is_empty());
        assert!(msgs("cpp", "#include <a>\nint main() { return 0x1F; }\n").is_empty());
        assert!(!msgs("cpp", "int main() { return 0x; }\n").is_empty());
        assert!(!msgs("cpp", "int main( { }\n").is_empty());
    }

    #[test]
    fn go_zig_java_checks() {
        assert!(msgs("go", "package main\nfunc main() { s := `a\nb`; _ = s }\n").is_empty());
        assert!(!msgs("zig", "const x = \"abc;\n").is_empty());
        assert!(msgs("java", "class A { void f() { char c = '\\n'; } }\n").is_empty());
    }

    #[test]
    fn unknown_language_is_silent() {
        assert!(msgs("brainf", "[[[").is_empty());
        assert!(msgs("markdown", "(((").is_empty());
    }
}
