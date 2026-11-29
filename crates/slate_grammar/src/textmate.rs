//! Pure-Rust VS Code TextMate (`.tmLanguage.json`) State-Stack Tokenizer.
//!
//! Features:
//! - Compiles standard VS Code `.tmLanguage.json` (`patterns`, `repository`, `#include`, `$self`,
//!   `match`, `captures`, `begin`/`end`, `beginCaptures`, `endCaptures`, `name`, `contentName`).
//! - Hybrid regex engine: uses linear-time `regex::Regex` first for microsecond throughput,
//!   automatically falling back to `fancy_regex::Regex` whenever a third-party grammar uses
//!   lookahead/lookbehind/backreference assertions (`(?=...)`, `(?<=...)`, `\1`).
//! - Multi-line rule-stack caching per line (`entry_stacks: Vec<Vec<usize>>`) so multi-line
//!   `/* ... */` block comments, `"""..."""` triple strings, `<!-- ... -->` XML comments,
//!   Rust `r#"..."#` raw strings, and fenced blocks tokenize accurately in $O(\Delta)$ time!

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use strata_editor::{
    default_enclosing_scopes, default_matching_bracket, FoldRange, LanguageId, LineBuffer,
    Position, StickyScope, SyntaxDiagnostic, SyntaxProvider, SyntaxToken, TokenType,
};

use crate::scope_map::scope_to_token_type;

/// Raw deserialized VS Code `.tmLanguage.json` root grammar.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TmGrammar {
    #[serde(default)]
    pub name: String,
    pub scope_name: String,
    #[serde(default)]
    pub patterns: Vec<TmRule>,
    #[serde(default)]
    pub repository: HashMap<String, TmRule>,
}

/// Raw capture scope mapping entry (`{ "1": { "name": "keyword.other" } }`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TmCapture {
    #[serde(default)]
    pub name: Option<String>,
}

/// Single TextMate pattern rule supporting `include`, `match`, or `begin`/`end`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TmRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub content_name: Option<String>,
    #[serde(rename = "match", default)]
    pub match_regex: Option<String>,
    #[serde(default)]
    pub begin: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
    #[serde(default)]
    pub include: Option<String>,
    #[serde(default)]
    pub captures: HashMap<String, TmCapture>,
    #[serde(default)]
    pub begin_captures: HashMap<String, TmCapture>,
    #[serde(default)]
    pub end_captures: HashMap<String, TmCapture>,
    #[serde(default)]
    pub patterns: Vec<TmRule>,
}

/// Hybrid compiled regex supporting both fast linear-time `regex` and `fancy_regex` lookarounds.
enum CompiledPattern {
    Fast(regex::Regex),
    Fancy(Box<fancy_regex::Regex>),
}

type PatternMatch = (usize, usize, Vec<(usize, usize, usize)>);

impl CompiledPattern {
    fn compile(pattern: &str) -> Option<Self> {
        if let Ok(re) = regex::Regex::new(pattern) {
            return Some(Self::Fast(re));
        }
        if let Ok(fre) = fancy_regex::Regex::new(pattern) {
            return Some(Self::Fancy(Box::new(fre)));
        }
        None
    }

    /// Finds the leftmost match at or after `start_byte`, returning `(match_start, match_end, capture_groups)`.
    fn find_at(&self, line: &str, start_byte: usize) -> Option<PatternMatch> {
        if start_byte > line.len() || !line.is_char_boundary(start_byte) {
            return None;
        }
        match self {
            Self::Fast(re) => {
                let caps = re.captures_at(line, start_byte)?;
                let whole = caps.get(0)?;
                let mut groups = Vec::new();
                for idx in 1..caps.len() {
                    if let Some(m) = caps.get(idx) {
                        groups.push((idx, m.start(), m.end()));
                    }
                }
                Some((whole.start(), whole.end(), groups))
            }
            Self::Fancy(fre) => {
                let caps = fre.captures_from_pos(line, start_byte).ok()??;
                let whole = caps.get(0)?;
                let mut groups = Vec::new();
                for idx in 1..caps.len() {
                    if let Some(m) = caps.get(idx) {
                        groups.push((idx, m.start(), m.end()));
                    }
                }
                Some((whole.start(), whole.end(), groups))
            }
        }
    }
}

enum CompiledRuleKind {
    Include(String),
    Match {
        regex: CompiledPattern,
        token: Option<TokenType>,
        captures: Vec<(usize, TokenType)>,
    },
    BeginEnd {
        begin: CompiledPattern,
        end: CompiledPattern,
        span_token: Option<TokenType>,
        content_token: Option<TokenType>,
        begin_captures: Vec<(usize, TokenType)>,
        end_captures: Vec<(usize, TokenType)>,
        child_rules: Vec<usize>,
    },
    Group {
        child_rules: Vec<usize>,
    },
}

struct CompiledRule {
    kind: CompiledRuleKind,
}

/// Immutable compiled TextMate grammar shared cheaply (`Arc`) across all open editor buffers.
pub struct CompiledTmGrammar {
    pub scope_name: String,
    pub display_name: String,
    rules: Vec<CompiledRule>,
    root_rules: Vec<usize>,
    repository: HashMap<String, Vec<usize>>,
}

impl CompiledTmGrammar {
    /// Parses and compiles a `.tmLanguage.json` string into a reusable [`CompiledTmGrammar`].
    pub fn from_json(raw_json: &str) -> Result<Self, String> {
        let grammar: TmGrammar = serde_json::from_str(raw_json)
            .map_err(|e| format!("Invalid .tmLanguage.json grammar: {e}"))?;
        Ok(Self::compile(grammar))
    }

    pub fn compile(grammar: TmGrammar) -> Self {
        let mut rules = Vec::new();
        let mut repository = HashMap::new();

        for (key, rule) in &grammar.repository {
            let ids = compile_rule_list(std::slice::from_ref(rule), &mut rules);
            repository.insert(key.clone(), ids);
        }
        let root_rules = compile_rule_list(&grammar.patterns, &mut rules);

        Self {
            scope_name: grammar.scope_name,
            display_name: grammar.name,
            rules,
            root_rules,
            repository,
        }
    }

    /// Resolves the active rule list for the top of the current state stack.
    fn collect_active_rules(&self, stack: &[usize], out: &mut Vec<usize>) {
        out.clear();
        let seed: &[usize] = if let Some(&top_id) = stack.last() {
            match &self.rules[top_id].kind {
                CompiledRuleKind::BeginEnd { child_rules, .. } => child_rules.as_slice(),
                _ => self.root_rules.as_slice(),
            }
        } else {
            self.root_rules.as_slice()
        };
        let mut visited_repos = Vec::new();
        self.expand_rule_ids(seed, out, &mut visited_repos, 0);
    }

    fn expand_rule_ids(
        &self,
        ids: &[usize],
        out: &mut Vec<usize>,
        visited_repos: &mut Vec<String>,
        depth: usize,
    ) {
        if depth > 12 {
            return;
        }
        for &id in ids {
            match &self.rules[id].kind {
                CompiledRuleKind::Include(target) => {
                    if let Some(repo_key) = target.strip_prefix('#') {
                        if !visited_repos.iter().any(|k| k == repo_key) {
                            visited_repos.push(repo_key.to_string());
                            if let Some(repo_ids) = self.repository.get(repo_key) {
                                self.expand_rule_ids(repo_ids, out, visited_repos, depth + 1);
                            }
                        }
                    } else if (target == "$self" || target == "$base")
                        && !visited_repos.iter().any(|k| k == "$self")
                    {
                        visited_repos.push("$self".to_string());
                        self.expand_rule_ids(&self.root_rules, out, visited_repos, depth + 1);
                    }
                }
                CompiledRuleKind::Group { child_rules } => {
                    self.expand_rule_ids(child_rules, out, visited_repos, depth + 1);
                }
                CompiledRuleKind::Match { .. } | CompiledRuleKind::BeginEnd { .. } => {
                    out.push(id);
                }
            }
        }
    }

    fn stack_default_token(&self, stack: &[usize]) -> Option<TokenType> {
        for &id in stack.iter().rev() {
            if let CompiledRuleKind::BeginEnd {
                content_token,
                span_token,
                ..
            } = &self.rules[id].kind
            {
                if let Some(tok) = content_token.or(*span_token) {
                    return Some(tok);
                }
            }
        }
        None
    }

    /// Tokenizes a single line starting with `entry_stack`, returning `(tokens, exit_stack)`.
    pub fn tokenize_line_with_state(
        &self,
        line: &str,
        entry_stack: &[usize],
    ) -> (Vec<SyntaxToken>, Vec<usize>) {
        let mut stack = entry_stack.to_vec();
        let mut tokens = Vec::new();
        let len = line.len();
        if len == 0 {
            return (tokens, stack);
        }

        // Guard against adversarial multi-megabyte minified lines stalling UI frame budgets.
        let scan_limit = len.min(4096);
        let mut pos = 0usize;
        let mut active_rules = Vec::with_capacity(32);
        let mut steps = 0usize;

        while pos < scan_limit && steps < 2048 {
            steps += 1;
            self.collect_active_rules(&stack, &mut active_rules);

            // Check end pattern of top BeginEnd span (if any) alongside child rules;
            // pick the earliest match position (ties broken by end-pattern or rule order).
            let mut best_start = usize::MAX;
            let mut best_end = 0usize;
            let mut best_is_end = false;
            let mut best_rule_id = usize::MAX;
            let mut best_groups: Vec<(usize, usize, usize)> = Vec::new();

            if let Some(&top_id) = stack.last() {
                if let CompiledRuleKind::BeginEnd { end, .. } = &self.rules[top_id].kind {
                    if let Some((ms, me, groups)) = end.find_at(line, pos) {
                        best_start = ms;
                        best_end = me;
                        best_is_end = true;
                        best_rule_id = top_id;
                        best_groups = groups;
                    }
                }
            }

            for &rule_id in &active_rules {
                let found = match &self.rules[rule_id].kind {
                    CompiledRuleKind::Match { regex, .. } => regex.find_at(line, pos),
                    CompiledRuleKind::BeginEnd { begin, .. } => begin.find_at(line, pos),
                    _ => None,
                };
                if let Some((ms, me, groups)) = found {
                    if ms < best_start {
                        best_start = ms;
                        best_end = me;
                        best_is_end = false;
                        best_rule_id = rule_id;
                        best_groups = groups;
                        if ms == pos {
                            break;
                        }
                    }
                }
            }

            if best_start == usize::MAX || best_start >= scan_limit {
                // Fill remainder of line with enclosing span's default token if inside a multi-line span.
                if let Some(tok_ty) = self.stack_default_token(&stack) {
                    push_token(&mut tokens, line, pos, scan_limit, tok_ty);
                }
                break;
            }

            // Fill gap before match with enclosing span's default token (e.g. inside string or block comment).
            if best_start > pos {
                if let Some(tok_ty) = self.stack_default_token(&stack) {
                    push_token(&mut tokens, line, pos, best_start, tok_ty);
                }
            }

            let clamped_end = best_end.min(scan_limit);

            if best_is_end {
                if let CompiledRuleKind::BeginEnd {
                    span_token,
                    end_captures,
                    ..
                } = &self.rules[best_rule_id].kind
                {
                    emit_match_tokens(
                        &mut tokens,
                        line,
                        best_start,
                        clamped_end,
                        *span_token,
                        end_captures,
                        &best_groups,
                    );
                }
                stack.pop();
            } else {
                match &self.rules[best_rule_id].kind {
                    CompiledRuleKind::Match {
                        token, captures, ..
                    } => {
                        let fallback_tok = token.or_else(|| self.stack_default_token(&stack));
                        emit_match_tokens(
                            &mut tokens,
                            line,
                            best_start,
                            clamped_end,
                            fallback_tok,
                            captures,
                            &best_groups,
                        );
                    }
                    CompiledRuleKind::BeginEnd {
                        span_token,
                        begin_captures,
                        ..
                    } => {
                        let fallback_tok = span_token.or_else(|| self.stack_default_token(&stack));
                        emit_match_tokens(
                            &mut tokens,
                            line,
                            best_start,
                            clamped_end,
                            fallback_tok,
                            begin_captures,
                            &best_groups,
                        );
                        if stack.len() < 16 {
                            stack.push(best_rule_id);
                        }
                    }
                    _ => {}
                }
            }

            if clamped_end > pos {
                pos = clamped_end;
            } else {
                // Zero-width match safety: advance by 1 UTF-8 char to guarantee termination.
                if let Some(ch) = line[pos..].chars().next() {
                    let next_pos = pos + ch.len_utf8();
                    if let Some(tok_ty) = self.stack_default_token(&stack) {
                        push_token(&mut tokens, line, pos, next_pos, tok_ty);
                    }
                    pos = next_pos;
                } else {
                    break;
                }
            }
        }

        (tokens, stack)
    }
}

fn compile_captures(map: &HashMap<String, TmCapture>) -> Vec<(usize, TokenType)> {
    let mut out = Vec::new();
    for (k, cap) in map {
        if let Ok(idx) = k.parse::<usize>() {
            if let Some(name) = &cap.name {
                if let Some(tt) = scope_to_token_type(name) {
                    out.push((idx, tt));
                }
            }
        }
    }
    out.sort_by_key(|&(idx, _)| idx);
    out
}

fn compile_rule_list(raw_rules: &[TmRule], out: &mut Vec<CompiledRule>) -> Vec<usize> {
    let mut ids = Vec::new();
    for r in raw_rules {
        if let Some(inc) = &r.include {
            let id = out.len();
            out.push(CompiledRule {
                kind: CompiledRuleKind::Include(inc.clone()),
            });
            ids.push(id);
            continue;
        }
        if let (Some(begin_pat), Some(end_pat)) = (&r.begin, &r.end) {
            if let (Some(begin), Some(end)) = (
                CompiledPattern::compile(begin_pat),
                CompiledPattern::compile(end_pat),
            ) {
                let child_rules = compile_rule_list(&r.patterns, out);
                let span_token = r.name.as_deref().and_then(scope_to_token_type);
                let content_token = r.content_name.as_deref().and_then(scope_to_token_type);
                let begin_captures = compile_captures(&r.begin_captures);
                let end_captures = compile_captures(&r.end_captures);
                let id = out.len();
                out.push(CompiledRule {
                    kind: CompiledRuleKind::BeginEnd {
                        begin,
                        end,
                        span_token,
                        content_token,
                        begin_captures,
                        end_captures,
                        child_rules,
                    },
                });
                ids.push(id);
            }
            continue;
        }
        if let Some(match_pat) = &r.match_regex {
            if let Some(regex) = CompiledPattern::compile(match_pat) {
                let token = r.name.as_deref().and_then(scope_to_token_type);
                let captures = compile_captures(&r.captures);
                let id = out.len();
                out.push(CompiledRule {
                    kind: CompiledRuleKind::Match {
                        regex,
                        token,
                        captures,
                    },
                });
                ids.push(id);
            }
            continue;
        }
        if !r.patterns.is_empty() {
            let child_rules = compile_rule_list(&r.patterns, out);
            let id = out.len();
            out.push(CompiledRule {
                kind: CompiledRuleKind::Group { child_rules },
            });
            ids.push(id);
        }
    }
    ids
}

fn push_token(out: &mut Vec<SyntaxToken>, line: &str, start: usize, end: usize, tt: TokenType) {
    if start >= end || end > line.len() || !line.is_char_boundary(start) || !line.is_char_boundary(end)
    {
        return;
    }
    out.push(SyntaxToken {
        token_type: tt,
        start_col: start,
        end_col: end,
        text: line[start..end].to_string(),
    });
}

fn emit_match_tokens(
    out: &mut Vec<SyntaxToken>,
    line: &str,
    whole_start: usize,
    whole_end: usize,
    fallback_tok: Option<TokenType>,
    capture_specs: &[(usize, TokenType)],
    matched_groups: &[(usize, usize, usize)],
) {
    if whole_start >= whole_end {
        return;
    }
    let mut sub_spans: Vec<(usize, usize, TokenType)> = Vec::new();
    for &(cap_idx, tt) in capture_specs {
        if cap_idx == 0 {
            continue;
        }
        if let Some(&(_, gs, ge)) = matched_groups.iter().find(|&&(i, _, _)| i == cap_idx) {
            if gs >= whole_start && ge <= whole_end && gs < ge {
                sub_spans.push((gs, ge, tt));
            }
        }
    }
    if sub_spans.is_empty() {
        let whole_tok = capture_specs
            .iter()
            .find(|&&(i, _)| i == 0)
            .map(|&(_, tt)| tt)
            .or(fallback_tok);
        if let Some(tt) = whole_tok {
            push_token(out, line, whole_start, whole_end, tt);
        }
        return;
    }

    sub_spans.sort_by_key(|&(s, e, _)| (s, e));
    let mut cursor = whole_start;
    for (gs, ge, tt) in sub_spans {
        if gs < cursor {
            continue;
        }
        if gs > cursor {
            if let Some(ft) = fallback_tok {
                push_token(out, line, cursor, gs, ft);
            }
        }
        push_token(out, line, gs, ge, tt);
        cursor = ge;
    }
    if cursor < whole_end {
        if let Some(ft) = fallback_tok {
            push_token(out, line, cursor, whole_end, ft);
        }
    }
}

/// Stateful per-buffer [`SyntaxProvider`] powered by a compiled VS Code `.tmLanguage.json`.
///
/// Caches the TextMate entry rule stack at the start of every line so editing line `N`
/// incrementally converges in $O(\Delta)$ lines and scrolling/rendering is $O(\text{visible lines})$.
#[derive(Clone)]
pub struct TmSyntaxProvider {
    language_id: LanguageId,
    grammar: Arc<CompiledTmGrammar>,
    indent_folding: bool,
    validate_json: bool,
    entry_stacks: Vec<Vec<usize>>,
}

impl TmSyntaxProvider {
    pub fn new(
        language_id: LanguageId,
        grammar: Arc<CompiledTmGrammar>,
        indent_folding: bool,
    ) -> Self {
        let validate_json = language_id.as_str() == "json";
        Self {
            language_id,
            grammar,
            indent_folding,
            validate_json,
            entry_stacks: Vec::new(),
        }
    }

    fn recompute_from(&mut self, buffer: &LineBuffer, start_line: usize) {
        let total = buffer.line_count();
        if total == 0 {
            self.entry_stacks.clear();
            return;
        }
        let start = start_line.min(total);
        if self.entry_stacks.len() < total {
            self.entry_stacks.resize_with(total, Vec::new);
        } else if self.entry_stacks.len() > total {
            self.entry_stacks.truncate(total);
        }
        if start == 0 {
            self.entry_stacks[0].clear();
        }
        let mut stack = self.entry_stacks[start].clone();
        for line_idx in start..total {
            self.entry_stacks[line_idx] = stack.clone();
            let line = buffer.line(line_idx).unwrap_or("");
            let (_, next_stack) = self.grammar.tokenize_line_with_state(line, &stack);
            if line_idx + 1 < total {
                // Early convergence: once next line's cached entry stack matches, stop propagating!
                if line_idx > start + 2 && self.entry_stacks[line_idx + 1] == next_stack {
                    break;
                }
            }
            stack = next_stack;
        }
    }
}

impl SyntaxProvider for TmSyntaxProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn clone_box(&self) -> Box<dyn SyntaxProvider> {
        Box::new(self.clone())
    }

    fn parse_full(&mut self, buffer: &LineBuffer) {
        self.entry_stacks.clear();
        self.recompute_from(buffer, 0);
    }

    fn reparse_range(&mut self, buffer: &LineBuffer, dirty_start: usize, _dirty_end: usize) {
        self.recompute_from(buffer, dirty_start);
    }

    fn tokenize_line(&self, line_idx: usize, line_text: &str) -> Vec<SyntaxToken> {
        let entry = self
            .entry_stacks
            .get(line_idx)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        self.grammar.tokenize_line_with_state(line_text, entry).0
    }

    fn fold_ranges(&self, buffer: &LineBuffer) -> Vec<FoldRange> {
        let mut ranges = Vec::new();
        let total = buffer.line_count();
        if self.indent_folding {
            for start in 0..total {
                let Some(line) = buffer.line(start) else {
                    continue;
                };
                if line.trim().is_empty() {
                    continue;
                }
                let base_indent = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();
                let mut end = start;
                for next in (start + 1)..total {
                    let Some(nl) = buffer.line(next) else {
                        break;
                    };
                    if nl.trim().is_empty() {
                        continue;
                    }
                    let ind = nl.chars().take_while(|c| *c == ' ' || *c == '\t').count();
                    if ind > base_indent {
                        end = next;
                    } else {
                        break;
                    }
                }
                if end > start {
                    ranges.push(FoldRange {
                        start_line: start,
                        end_line: end,
                        collapsed: false,
                    });
                }
            }
            return ranges;
        }

        let mut stack: Vec<usize> = Vec::new();
        for row in 0..total {
            let Some(line) = buffer.line(row) else {
                continue;
            };
            for ch in line.chars() {
                if ch == '{' || ch == '[' {
                    stack.push(row);
                } else if (ch == '}' || ch == ']') && !stack.is_empty() {
                    let start = stack.pop().unwrap();
                    if row > start {
                        ranges.push(FoldRange {
                            start_line: start,
                            end_line: row,
                            collapsed: false,
                        });
                    }
                }
            }
        }
        ranges.sort_by_key(|r| (r.start_line, std::cmp::Reverse(r.end_line)));
        ranges.dedup_by_key(|r| r.start_line);
        ranges
    }

    fn matching_bracket(&self, buffer: &LineBuffer, pos: Position) -> Option<(Position, Position)> {
        default_matching_bracket(buffer, pos)
    }

    fn enclosing_scopes(&self, buffer: &LineBuffer, top_line: usize) -> Vec<StickyScope> {
        default_enclosing_scopes(buffer, top_line)
    }

    fn syntax_diagnostics(&self, buffer: &LineBuffer) -> Vec<SyntaxDiagnostic> {
        if self.validate_json {
            let full = buffer.to_string();
            if full.trim().is_empty() {
                return Vec::new();
            }
            if let Err(err) = serde_json::from_str::<serde_json::Value>(&full) {
                let line = err.line().saturating_sub(1);
                let col = err.column().saturating_sub(1);
                return vec![SyntaxDiagnostic {
                    start: Position::new(line, col),
                    end: Position::new(line, col + 1),
                    message: format!("JSON syntax error: {err}"),
                    is_warning: false,
                }];
            }
        }
        Vec::new()
    }
}
