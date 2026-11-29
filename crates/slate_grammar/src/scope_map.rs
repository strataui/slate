//! Maps standard TextMate scope hierarchies (e.g. `comment.block.documentation.rust`,
//! `keyword.control.flow.ts`, `entity.name.function.py`) onto [`strata_editor::TokenType`].

use strata_editor::TokenType;

/// Maps a TextMate scope string (or space-separated scope list) to the most specific
/// [`TokenType`] supported by `strata-editor`.
pub fn scope_to_token_type(scope: &str) -> Option<TokenType> {
    let primary = scope.split_whitespace().last().unwrap_or(scope).trim();
    if primary.is_empty() {
        return None;
    }

    if primary.starts_with("comment.block.documentation")
        || primary.starts_with("comment.line.documentation")
        || primary.starts_with("comment.documentation")
    {
        return Some(TokenType::DocComment);
    }
    if primary.starts_with("comment") {
        return Some(TokenType::Comment);
    }

    if primary.starts_with("constant.character.escape") {
        return Some(TokenType::StringEscape);
    }
    if primary.starts_with("string") {
        return Some(TokenType::String);
    }
    if primary.starts_with("constant.numeric") {
        return Some(TokenType::Number);
    }
    if primary.starts_with("constant.language.boolean")
        || primary.starts_with("constant.language.null")
        || primary.starts_with("constant.language")
    {
        return Some(TokenType::Boolean);
    }
    if primary.starts_with("constant") {
        return Some(TokenType::Number);
    }

    if primary.starts_with("keyword.control") {
        return Some(TokenType::ControlFlow);
    }
    if primary.starts_with("keyword.operator") {
        return Some(TokenType::Operator);
    }
    if primary.starts_with("keyword") || primary.starts_with("storage") {
        return Some(TokenType::Keyword);
    }

    if primary.starts_with("meta.macro")
        || primary.starts_with("entity.name.function.macro")
        || primary.starts_with("support.function.macro")
    {
        return Some(TokenType::Macro);
    }
    if primary.starts_with("entity.name.tag") || primary.starts_with("support.class.component") {
        return Some(TokenType::Tag);
    }
    if primary.starts_with("entity.other.attribute-name")
        || primary.starts_with("meta.attribute")
        || primary.starts_with("meta.decorator")
    {
        return Some(TokenType::Attribute);
    }
    if primary.starts_with("entity.name.namespace")
        || primary.starts_with("entity.name.module")
        || primary.starts_with("entity.name.section")
        || primary.starts_with("storage.modifier.lifetime")
        || primary.starts_with("entity.name.lifetime")
    {
        return Some(TokenType::Namespace);
    }
    if primary.starts_with("entity.name.type")
        || primary.starts_with("entity.name.class")
        || primary.starts_with("entity.name.struct")
        || primary.starts_with("entity.name.enum")
        || primary.starts_with("entity.name.interface")
        || primary.starts_with("entity.name.trait")
        || primary.starts_with("entity.other.inherited-class")
        || primary.starts_with("support.type")
        || primary.starts_with("support.class")
    {
        return Some(TokenType::Type);
    }
    if primary.starts_with("entity.name.function")
        || primary.starts_with("support.function")
        || primary.starts_with("meta.function-call")
    {
        return Some(TokenType::Function);
    }

    if primary.starts_with("variable.parameter") {
        return Some(TokenType::Parameter);
    }
    if primary.starts_with("variable.other.property")
        || primary.starts_with("variable.other.member")
        || primary.starts_with("support.type.property-name")
        || primary.starts_with("meta.object-literal.key")
    {
        return Some(TokenType::Property);
    }
    if primary.starts_with("variable") {
        return Some(TokenType::Variable);
    }

    if primary.starts_with("markup.heading") {
        return Some(TokenType::Heading);
    }
    if primary.starts_with("markup.underline.link") || primary.starts_with("markup.link") {
        return Some(TokenType::Link);
    }
    if primary.starts_with("markup.inline.raw") || primary.starts_with("markup.fenced_code") {
        return Some(TokenType::String);
    }
    if primary.starts_with("markup.bold") || primary.starts_with("markup.italic") {
        return Some(TokenType::Keyword);
    }

    if primary.starts_with("punctuation") {
        return Some(TokenType::Punctuation);
    }
    if primary.starts_with("operator") {
        return Some(TokenType::Operator);
    }

    None
}
