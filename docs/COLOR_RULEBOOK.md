# Slate Syntax Color Rulebook

Every built-in and installable language maps its TextMate scopes onto the same 22 semantic
token roles (`strata_editor::TokenType`) via `crates/slate_grammar/src/scope_map.rs`. Themes
assign **one color per role**, never per language, so Rust, Python, TypeScript, SQL, YAML and
every other language read identically.

## 1. Role palette (hue families)

| Role (`TokenType`) | Scopes (prefix match) | Hue family | Modern Dark+ |
| --- | --- | --- | --- |
| `ControlFlow` | `keyword.control` | soft violet | `#d2a8ff` |
| `Keyword` | `keyword`, `storage` | coral red | `#f47067` |
| `Type` | `entity.name.type/class/struct/enum/interface/trait`, `support.type/class` | cyan / teal | `#56d4dd` |
| `Function` | `entity.name.function`, `support.function`, `meta.function-call` | warm sand / gold | `#dcdcaa` |
| `Macro` | `meta.macro`, `entity.name.function.macro`, `support.function.macro` | blue / lavender | `#569cd6` |
| `Variable` / `Identifier` / `Parameter` / `Property` | `variable.*`, `support.type.property-name` | pale sky blue | `#9cdcfe` |
| `String` | `string`, `markup.inline.raw` | terracotta / sage | `#ce9178` |
| `StringEscape` | `constant.character.escape` | bright gold / aqua | `#d7ba7d` |
| `Number` | `constant.numeric`, other `constant` | soft mint / apricot | `#b5cea8` |
| `Boolean` | `constant.language` | sky blue | `#79c0ff` |
| `Comment` / `DocComment` | `comment` | muted slate gray | `#768390` |
| `Operator` / `Punctuation` | `keyword.operator`, `punctuation` | neutral, low noise | `#adbac7` / `#8b949e` |
| `Tag` | `entity.name.tag` | cobalt blue | `#569cd6` |
| `Attribute` | `entity.other.attribute-name`, `meta.decorator` | pale sky blue | `#9cdcfe` |
| `Namespace` | `entity.name.namespace/module/section` | sage green | `#7ee787` |
| `Heading` / `Link` | `markup.heading`, `markup.link` | blue | `#569cd6` / `#3794ff` |

## 2. Rules

1. **One role, one color, every language.** A language grammar may only choose *which scope* a
   token receives. It must never introduce language-specific colors.
2. **Distinct core roles.** `keyword`, `control`, `type`, `function`, `string`, `number` and
   `comment` must be pairwise different in every theme.
3. **Readable.** Core roles keep a WCAG contrast ratio of at least 4.5:1 against the editor
   background; comments at least 3:1 and never louder than identifiers.
4. **Quiet structure.** Operators and punctuation never share a color with keywords, types or
   functions.
5. **Scope naming for new grammars.** Use `keyword.control.*` for flow control (`if`, `match`,
   `return`, `await`), `keyword.other.*` / `storage.*` for declarations, `support.type.*` for
   built-in types, `entity.name.function.*` for calls and definitions, `constant.numeric.*`,
   `constant.language.*`, `comment.line.*` / `comment.block.*`, `string.quoted.*`.
6. **Themes override roles, not scopes.** Installable themes set the `tok_*` roles of
   `strata_editor::EditorTheme`; they must pass the same checks.

## 3. Enforcement

`crates/slate_workbench/tests/color_rulebook_tests.rs` verifies rules 2-4 for every built-in
theme (Modern Dark+, Obsidian Dark, Daylight Light, Nordic Slate, High Contrast Dark, Midnight
Amber). `crates/slate_grammar/tests/grammar_catalog_tests.rs` verifies that all 47 built-in
language packs load and tokenize through the shared scope map.
